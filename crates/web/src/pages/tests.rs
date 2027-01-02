use super::*;
use crate::activity::tests::load_examples;
use crate::app::Effect;
use crate::app::tests::{check, online, with};
use crate::store::tests::{BASE, BTC, EVM, Memory, SOL, add, balance, reading};
use crate::store::{Change, Reading};

const NASTY: &str = r#"<img src=x onerror='"'>"#;
const FILE: &str = r#"{"version":1,"chain":"ethereum","observed_at":1600000000,"balances":[{"symbol":"ETH","amount":"44.125"},{"symbol":"USDC","amount":"77.5"}]}"#;
const SHEETS: [&str; 17] = [
    "wallets",
    "wallet",
    "remove-wallet",
    "accounts",
    "networks",
    "receive",
    "code/1",
    "check/1",
    "check-all",
    "file",
    "file/1",
    "rename",
    "remove",
    "activity",
    "forget",
    "from",
    "coin",
];

/// One account in every state, on every network that has its own words. Savings has shown its transactions.
pub(crate) fn example(first: &str) -> App<Memory> {
    let mut app = with(&[
        (first, Chain::Ethereum, EVM),
        ("Spending", Chain::Base, BASE),
        ("Savings", Chain::Bitcoin, BTC),
        ("Trading", Chain::Solana, SOL),
        ("Travel", Chain::Near, "sample.near"),
    ]);
    let mut commit = |change| app.vault.commit(change).unwrap();
    for (id, address, chain, then, amounts) in [
        (
            1,
            EVM,
            Chain::Ethereum,
            1_699_999_000,
            &["1.245", "98761.23"][..],
        ),
        (2, BASE, Chain::Base, 1_699_990_000, &["0.31337", "356.4"]),
        (3, BTC, Chain::Bitcoin, 1_699_000_000, &["0.0842"]),
        (
            5,
            "sample.near",
            Chain::Near,
            1_699_999_000,
            &["48.5", "7.25"],
        ),
    ] {
        let read = reading(chain, then, amounts);
        commit(balance(id, Some(address.into()), read));
    }
    commit(Change::Fail(3, Some(BTC.into())));
    commit(Change::Add {
        wallet: 1,
        name: "Cold".into(),
        chain: Chain::Monero,
        address: None,
        reading: Some(Reading {
            source: Source::File,
            ..reading(Chain::Monero, 1_600_000_000, &["2.62", "2.57"])
        }),
    });
    load_examples(&mut app, 3, true);
    app.visit(Route::Home);
    app
}

/// The first account holds an amount that needs smaller type.
fn lengthen(app: &mut App<Memory>) {
    let long = "123456789012.123456789012345678";
    let held = reading(Chain::Ethereum, 1_699_999_000, &[long, "98761.23"]);
    let change = balance(1, Some(EVM.into()), held);
    app.vault.commit(change).unwrap();
}

/// Everything the app can show about these accounts: pages, sheets and the texts around fields.
fn everything(app: &mut App<Memory>) -> Vec<String> {
    let mut routes = vec![
        Route::Home,
        Route::Add,
        Route::NewWallet,
        Route::Sample,
        Route::Send,
    ];
    routes.extend((1..=7).flat_map(|id| [Route::Account(id), Route::SampleAccount(id)]));
    // Send shows its amounts, so visiting it turns them on again.
    let hidden = app.sample_hidden;
    let mut all = Vec::new();
    let mut hints = |app: &App<Memory>| all.extend(app.hints().into_iter().map(|(_, html)| html));
    app.visit(Route::Add);
    for address in [EVM, BTC, "hello"] {
        app.input("address", address, true);
        hints(app);
    }
    app.visit(Route::Send);
    app.act("fill", "fake");
    hints(app);
    app.act("fill", "payee");
    app.input("amount", "0.5", false);
    routes.push(Route::Review);
    for route in routes {
        app.visit(route);
        app.sample_hidden = hidden;
        app.unfolded.insert("ETH".into());
        for list in ["coins", "accounts"] {
            app.act("list", list);
            all.push(app.page());
        }
        all.extend(app.hints().into_iter().map(|(_, html)| html));
        for sheet in SHEETS {
            app.act("sheet", sheet);
            all.extend(app.panel().map(|panel| panel.html));
            if sheet.starts_with("file") {
                app.file(Some(FILE));
                all.extend(app.panel().map(|panel| panel.html));
                if !app.route.sample() {
                    // The first account has a newer balance.
                    app.act("attach", "1");
                    assert_eq!(app.sheet, Some(Sheet::Older(1)));
                    all.extend(app.panel().map(|panel| panel.html));
                }
            }
            all.extend(app.hints().into_iter().map(|(_, html)| html));
        }
        app.act("close", "");
        for number in 0..4 {
            app.act("transaction", &format!("{number:064x}"));
            all.extend(app.panel().map(|panel| panel.html));
        }
        app.act("close", "");
    }
    all
}

/// The tags of some HTML. Panics if they don't match each other or an attribute isn't closed.
fn tags(html: &str) -> Vec<String> {
    let (mut open, mut found) = (Vec::new(), Vec::new());
    let mut rest = html;
    while let Some(start) = rest.find('<') {
        assert!(!rest[..start].contains('>'), "stray > in {html}");
        let mut quoted = false;
        let end = rest[start..].find(|c| {
            quoted ^= c == '"';
            c == '>' && !quoted
        });
        let tag = &rest[start + 1..start + end.unwrap()];
        assert!(!tag.contains('<'), "{tag} in {html}");
        let name = tag.split([' ', '/']).find(|part| !part.is_empty()).unwrap();
        if tag.starts_with('/') {
            assert_eq!(open.pop(), Some(name.to_owned()), "{html}");
        } else if !tag.ends_with('/') && !["input", "br"].contains(&name) {
            open.push(name.to_owned());
        }
        found.push(tag.to_owned());
        rest = &rest[start + end.unwrap() + 1..];
    }
    assert_eq!((open.len(), rest.contains('>')), (0, false), "{html}");
    found
}

/// The part of a page after this text.
fn after<'a>(html: &'a str, start: &str) -> &'a str {
    html.split_once(start).unwrap().1
}

#[test]
fn pol_is_in_the_coin_list_under_its_own_name() {
    let mut app = with(&[("Main", Chain::Polygon, EVM)]);
    let read = reading(Chain::Polygon, 1_699_999_000, &["82.5", "0"]);
    let change = balance(1, Some(EVM.into()), read);
    app.vault.commit(change).unwrap();
    app.act("list", "coins");
    let (page, name) = (app.page(), "<b>POL</b><small>1 account</small>");
    assert!(after(&page, r#"data-key="POL""#).contains(name));
    assert!(after(&page, name).contains("82.5 POL"));
}

#[test]
fn everything_is_well_formed_and_every_control_does_something() {
    let mut app = example("Main");
    // Nobody asked for the transactions of this one yet.
    let new = add("New", Chain::Bitcoin, "1BvBMSEYstWetqTFn5Au4m4GFg7xJaNVN2");
    app.vault.commit(new).unwrap();
    // A second wallet, so that the first one can be removed.
    let second = Change::NewWallet {
        name: "Second".into(),
        online: false,
    };
    app.vault.commit(second).unwrap();
    let mut html = everything(&mut app);
    html.push(shell().into());
    let first_visit = App::new(Memory::default(), 1);
    html.push(first_visit.page());
    let known = [
        "back",
        "go",
        "sheet",
        "close",
        "hide",
        "list",
        "network",
        "coin",
        "pick",
        "check",
        "check-all",
        "remove",
        "activity",
        "latest",
        "older",
        "transaction",
        "copy-id",
        "forget",
        "save",
        "reload",
        "copy",
        "pick-file",
        "attach",
        "replace",
        "preview",
        "send",
        "from",
        "symbol",
        "fill",
        "max",
        "done",
        "wallet",
        "remove-wallet",
    ];
    let mut used = std::collections::BTreeSet::new();
    for tag in html.iter().flat_map(|html| tags(html)) {
        let value = |name: &str| {
            let (_, rest) = tag.split_once(&format!(r#" {name}=""#))?;
            rest.split('"').next()
        };
        if let Some(act) = value("data-act") {
            let act = known.iter().find(|known| **known == act).expect(&tag);
            assert!(tag.starts_with("button") || tag.contains(r#"class="scrim""#));
            used.insert(*act);
            let id = value("data-id");
            match *act {
                "go" => assert!(Route::parse(id.unwrap()).is_some(), "{tag}"),
                "sheet" => assert!(Sheet::parse(id.unwrap()).is_some(), "{tag}"),
                _ => {}
            }
        }
        // One link leaves the page, in a new tab that doesn't know where it came from.
        let out = r#"a class="btn alt" target="_blank" rel="noopener noreferrer" href="https://blockstream.info/tx/"#;
        if tag.starts_with(out) {
            continue;
        }
        // The page's policy blocks inline handlers and styles.
        let names: String = tag.split('"').step_by(2).collect();
        for bad in [" on", " style", " href"] {
            assert!(!names.contains(bad), "{tag}");
        }
    }
    // "save" and "reload" need trouble with the storage. A test below has it.
    assert_eq!(used.len(), known.len() - 2, "{used:?}");
}

/// The third line is there if the first two lines are the same, whatever the letter case. The names have it always.
#[test]
fn rows_say_which_account_they_are_if_two_look_the_same() {
    let mut app = with(&[
        ("Main", Chain::Ethereum, EVM),
        ("main", Chain::Ethereum, BASE),
        ("Main", Chain::Base, EVM),
        ("Savings", Chain::Bitcoin, BTC),
    ]);
    for id in [1, 2] {
        let address = app.account(id).unwrap().address.clone();
        let read = reading(Chain::Ethereum, 1, &["1", "0"]);
        app.vault.commit(balance(id, address, read)).unwrap();
    }
    app.visit(Route::Home);
    let marks = |html: &str| html.matches(r#"class="mark""#).count();
    let page = app.page();
    assert_eq!((marks(&page), page.matches("row twin").count()), (2, 2));
    assert!(page.contains(r#"<small>Ethereum</small><span class="mark">0x5290…9EE7</span>"#));
    for name in [
        "Open Main, Ethereum, 0x5290…9EE7",
        "Open main, Ethereum, 0xde70…fb77",
        "Check balance for Main, Base, 0x5290…9EE7",
        "Open Savings, Bitcoin, bc1qw508…f3t4",
    ] {
        let name = format!(r#" aria-label="{name}""#);
        assert_eq!(page.matches(&name).count(), 1, "{name}");
    }
    app.act("list", "coins");
    assert!(
        app.page()
            .contains(r#"Main · Ethereum<span class="mark">0x5290…9EE7</span></span>"#)
    );
    app.act("sheet", "check-all");
    let question = app.panel().unwrap().html;
    assert_eq!(marks(&question), 2);
    assert!(question.contains(r#"<span class="sr">Main, Base, 0x5290…9EE7</span>"#));
    // Their questions say which one they are about, too.
    app.act("sheet", "check/1");
    assert_eq!(marks(&app.panel().unwrap().html), 1);
    app.visit(Route::Account(4));
    app.act("sheet", "remove");
    let question = app.panel().unwrap().html;
    assert!(
        question
            .contains(r#"aria-label="Remove Savings, Bitcoin, bc1qw508…f3t4?">Remove Savings?"#)
    );
    assert_eq!(marks(&question), 1);
}

/// Several accounts may be called the same. A coin list may lead to one account twice, but nothing else.
#[test]
fn buttons_with_the_same_name_do_the_same() {
    let mut app = example("Savings");
    let cold = app.account(6).unwrap();
    let cold = Change::Add {
        wallet: 1,
        name: cold.name.clone(),
        chain: cold.chain,
        address: None,
        reading: cold.reading.clone(),
    };
    let savings = add(
        "Savings",
        Chain::Bitcoin,
        "1BvBMSEYstWetqTFn5Au4m4GFg7xJaNVN2",
    );
    for twin in [cold, savings] {
        app.vault.commit(twin).unwrap();
    }
    for html in everything(&mut app) {
        let mut known = std::collections::BTreeMap::new();
        for button in html.split("<button").skip(1) {
            let (tag, rest) = button.split_once('>').unwrap();
            let name = match tag.split_once(r#"aria-label=""#) {
                Some((_, label)) => label.split('"').next().unwrap().to_owned(),
                None => {
                    let text = rest.split("</button>").next().unwrap().split('<');
                    text.map(|part| part.rsplit('>').next().unwrap()).collect()
                }
            };
            let does = tag
                .split_once("data-act")
                .map(|(_, does)| does.split(" aria").next());
            let before = known.insert(name.clone(), does);
            assert!(
                before.is_none_or(|before| before == does),
                "two buttons are called {name}"
            );
        }
    }
}

#[test]
fn a_page_is_a_band_a_text_on_it_and_content() {
    let mut app = example("Main");
    for route in [Route::Home, Route::Account(1), Route::Add, Route::Sample] {
        app.visit(route);
        let page = app.page();
        assert_eq!(page.matches("<h1").count(), 1, "{route:?}");
        assert_eq!(page.contains(r#"class="sky""#), route.top());
        let (band, rest) = page.split_once(r#"<div class="lead"#).unwrap();
        assert!(band.starts_with(r#"<header><div class="bg">"#) && band.contains("cuts"));
        assert!(rest.contains("</header><section><div class=\"in"));
    }
    // What moves later can be found by its key.
    app.visit(Route::Home);
    for id in 1..=6 {
        assert!(app.page().contains(&format!(r#"data-key="{id}""#)));
    }
}

#[test]
fn names_from_people_stay_text_everywhere() {
    let mut app = example(NASTY);
    let mut all = everything(&mut app);
    app.visit(Route::Account(1));
    app.act("sheet", "rename");
    app.input("rename", NASTY, false);
    all.extend(app.panel().map(|panel| panel.html));
    app.act("sheet", "file/1");
    app.file(Some(&FILE.replace("ethereum", "base")));
    all.extend(app.panel().map(|panel| panel.html));
    app.visit(Route::Add);
    app.input("name", NASTY, false);
    app.input("address", NASTY, true);
    all.push(app.page());
    app.visit(Route::Send);
    app.input("to", NASTY, true);
    app.input("amount", NASTY, true);
    all.push(app.page());
    all.extend(app.hints().into_iter().map(|(_, html)| html));
    all.push(explain(&Refused::Duplicate(
        NASTY.into(),
        Some(NASTY.into()),
    )));
    let mut shown = 0;
    for html in all {
        assert!(!html.contains("<img") && !html.contains('\''), "{html}");
        shown += html.matches("&#60;img").count();
        tags(&html);
    }
    assert!(shown > 20, "{shown}");
}

#[test]
fn hidden_amounts_are_nowhere() {
    let mut app = example("Main");
    lengthen(&mut app);
    let amounts = [
        "123,456,789,012.123456789012345678",
        "98,761.23",
        "0.31337",
        "356.4",
        "0.0842",
        "48.5",
        "7.25",
        "2.62",
        "2.57",
        "99,117.63",
        "44.125",
        "77.5",
        "1,234.56789012",
        "0.07431",
        "0.00000322",
    ];
    let shown = everything(&mut app).concat();
    for amount in amounts {
        assert!(shown.contains(amount), "{amount}");
    }
    assert!(shown.contains(r#"class="long""#));
    // The sample wallet is hidden on its own. Send always shows its amounts, after asking.
    for route in [Route::Home, Route::Sample] {
        app.visit(route);
        app.act("hide", "");
    }
    for html in everything(&mut app) {
        if html.contains("Send all") || html.contains("Sample fee") || html.contains("Nothing left")
        {
            continue;
        }
        if html.contains("Choose coin") {
            continue;
        }
        for amount in amounts {
            assert!(!html.contains(amount), "{amount} in {html}");
        }
        // Not even how long they are, or what they are worth.
        assert!(!html.contains(r#"class="long""#) && !html.contains("$15"));
    }
    // The part of a Monero balance that can be spent, in a file and on the question that follows an older one.
    let monero = r#"{"version":1,"chain":"monero","observed_at":1500000000,"balances":[{"symbol":"XMR total","amount":"44.125"},{"symbol":"XMR unlocked","amount":"33.25"}]}"#;
    app.visit(Route::Account(6));
    app.act("sheet", "file/6");
    app.file(Some(monero));
    for (words, dots) in [("Ready to spend", 2), ("ready to spend", 4)] {
        let sheet = app.panel().unwrap().html;
        assert!(sheet.contains(words) && !sheet.contains("33.25"), "{sheet}");
        assert_eq!(sheet.matches(HIDDEN).count(), dots);
        app.act("attach", "6");
    }
    app.visit(Route::Home);
    let page = app.page();
    // A screen reader hears a word where the dots are.
    let dots = page.matches(HIDDEN).count();
    assert_eq!(dots, page.matches("••••").count());
    assert!(dots > 5 && page.contains("Show amounts"));
}

#[test]
fn the_total_says_how_much_of_it_is_known() {
    let mut app = example("Main");
    app.visit(Route::Home);
    let page = app.page();
    let band = page.split("</header>").next().unwrap();
    for words in [
        "1.55837<i> ETH",
        "99,117.63<i> USDC",
        "0.0842<i> BTC",
        "7.25<i> NEAR locked",
        "2.62<i> XMR",
        "5 of 6 accounts included · Oldest",
        "Check all",
    ] {
        assert!(band.contains(words), "{words} in {band}");
    }
    assert!(!band.contains("SOL") && !page.contains('$'));
    assert!(page.contains("Check failed") && page.contains("No balance yet"));
    assert!(band.contains("</small><small><span>1 check failed</span>"));

    app.act("list", "coins");
    let page = app.page();
    let near = after(&page, r#"data-key="NEAR""#);
    assert!(near.contains("Travel · NEAR") && near.contains("<b>48.5 NEAR</b>"));

    app.act("network", "base");
    let page = app.page();
    let list = after(&page, r#"class="rows""#);
    assert!(list.contains("356.4 USDC") && !list.contains("Main"));
    // The total on the band stays whole.
    assert!(page.contains("99,117.63<i> USDC"));
    app.act("list", "accounts");
    let page = app.page();
    let list = after(&page, r#"class="rows""#);
    assert!(list.contains("Spending") && !list.contains("Savings"));
    app.act("network", "solana");
    app.act("list", "coins");
    assert!(app.page().contains("No balances checked yet."));
}

/// The failed check of Savings, which has a balance, and of an account that has none.
#[test]
fn a_failed_check_is_said_in_full_in_the_list_and_in_the_total() {
    let mut app = example("Main");
    let mut commit = |change| app.vault.commit(change).unwrap();
    let other = "1BvBMSEYstWetqTFn5Au4m4GFg7xJaNVN2".to_owned();
    commit(add("New", Chain::Bitcoin, &other));
    commit(Change::Fail(7, Some(other.clone())));
    app.visit(Route::Home);
    let page = app.page();
    let row = |page: &str, id: u32| {
        let row = after(page, &format!(r#" failed" data-key="{id}""#));
        row.split("</li>").next().unwrap().to_owned()
    };
    let line = |id| {
        format!(
            r#"<small>Bitcoin</small><small id="state{id}" class="fail">Check failed</small></div>"#
        )
    };
    // The old amount is called old, and it still counts.
    let savings = row(&page, 3);
    assert!(savings.contains(&line(3)));
    assert!(savings.contains(
        r#"<div class="amt" id="held3"><small>Last known</small><span>0.0842 BTC</span>"#
    ));
    let hit = r#"aria-label="Open Savings, Bitcoin, bc1qw508…f3t4" aria-describedby="state3 held3 more3">"#;
    assert!(savings.contains(hit), "{savings}");
    assert!(page.contains("0.0842<i> BTC") && page.contains("5 of 7 accounts included"));
    assert!(page.contains("<small><span>2 checks failed</span>"));
    let new = row(&page, 7);
    assert!(new.contains(&line(7)) && new.contains("Try again</button>"));
    assert!(!new.contains("Last known") && !new.contains("Checking"));
    assert_eq!(
        (
            page.matches(" failed\" data").count(),
            page.matches("Last known<").count()
        ),
        (2, 1)
    );

    // Asking once more takes the word failed away for now, and a good answer for good.
    for id in [3, 7] {
        let started = check(&mut app, id);
        app.waiting(&started);
        app.visit(Route::Home);
        let row = row(&app.page(), id);
        let line =
            format!(r#"<small>Bitcoin</small><small id="state{id}">Checking…</small></div>"#);
        assert!(row.contains(&line));
        assert_eq!(
            row.contains(r#" aria-disabled="true">Checking…</button>"#),
            id == 7
        );
        let reading = voyager_live::Reading {
            height: "Confirmed".into(),
            balances: reading(Chain::Bitcoin, 1, &["1"]).balances,
            observed_at: app.now,
        };
        app.answer(&started[0], Ok(reading));
    }
    let page = app.page();
    for words in ["failed", "Last known"] {
        assert!(!page.contains(words), "{words}");
    }
}

#[test]
fn a_button_that_waits_is_marked_as_disabled() {
    let mut app = with(&[("Main", Chain::Ethereum, EVM)]);
    for (route, class) in [(Route::Home, "txt"), (Route::Account(1), "btn")] {
        app.visit(route);
        let started = check(&mut app, 1);
        app.visit(route);
        let button = |label: &str| format!(r#" aria-disabled="true">{label}</button>"#);
        assert!(!app.page().contains("aria-disabled"));
        app.waiting(&started);
        let page = app.page();
        assert!(page.contains(&button("Checking…")), "{page}");
        assert!(
            after(&page, r#"data-id="check/1""#).starts_with(match class {
                "txt" => {
                    r#" aria-label="Checking Main, Ethereum, 0x5290…9EE7" aria-disabled="true">"#
                }
                _ => r#" aria-disabled="true">"#,
            })
        );
        app.answer(&started[0], Err(crate::reason::Reason::Unknown));
        assert!(!app.page().contains("aria-disabled"));
    }
}

#[test]
fn no_field_sends_its_text_to_a_spell_checker() {
    let mut fields = 0;
    for html in everything(&mut example("Main")) {
        for tag in tags(&html) {
            if tag.starts_with("input") && !tag.contains(" type=") {
                fields += 1;
                for name in [r#" autocomplete="off""#, r#" spellcheck="false""#] {
                    assert!(tag.contains(name), "{tag}");
                }
            }
        }
    }
    assert!(fields > 4);
}

#[test]
fn accounts_without_a_balance_are_never_shown_as_zero() {
    let mut app = with(&[("Main", Chain::Ethereum, EVM)]);
    app.visit(Route::Home);
    let page = app.page();
    assert!(page.contains("Not checked yet</h1><small><span>0 of 1 account included</span>"));
    assert!(!page.contains("0 ETH") && !page.contains("Oldest"));
    // One network leaves nothing to choose from, and one account is no "all".
    assert!(!page.contains("All networks") && !page.contains("Check all"));
    app.visit(Route::Account(1));
    let page = app.page();
    assert!(page.contains("Not included in totals until checked.") && !page.contains("0 ETH"));
}

#[test]
fn an_account_says_what_can_be_done_with_it() {
    let mut app = example("Main");
    for (id, words, first) in [
        (
            1,
            "with ethereum-rpc.publicnode.com · Block&nbsp;1",
            "Check balance",
        ),
        (3, "We couldn’t check this account.</p>", "Try again"),
        (
            4,
            "api.mainnet-beta.solana.com refuses requests from web pages. Run <b>voyager snapshot solana ADDRESS</b>",
            "Open a balance file",
        ),
        (
            6,
            "An address can’t show a Monero balance. Run <b>voyager snapshot monero</b>",
            "Open a balance file",
        ),
    ] {
        app.visit(Route::Account(id));
        let page = app.page();
        assert!(page.contains(words), "{page}");
        assert!(page.contains(&format!(r#">{first}</button>"#)), "{first}");
        assert!(page.contains("You’re only watching this account. Voyager can’t send from it."));
        // Without an address there is nothing to receive with.
        assert_eq!(page.contains("Receive</button>"), id != 6);
    }
    let page = app.page();
    assert!(page.contains("2.57 XMR ready to spend") && page.contains("This file isn’t verified."));
    app.visit(Route::Account(5));
    assert!(app.page().contains("7.25 NEAR locked for staking"));
    app.visit(Route::Add);
    assert!(app.page().contains(
        "Voyager never asks for a recovery phrase or private key. Accounts are saved in this browser only"
    ));
}

#[test]
fn nobody_is_asked_for_a_phrase_and_the_first_page_says_so() {
    let mut app = with(&[]);
    app.visit(Route::Home);
    for words in [
        "Add your first account",
        "Voyager never asks for a recovery phrase or private key.",
        "Open a balance file",
        "Try the sample wallet",
    ] {
        assert!(app.page().contains(words), "{words}");
    }
}

#[test]
fn trouble_with_the_storage_is_on_the_page() {
    let mut app = App::new(Memory::holding("{"), 1);
    for route in [Route::Home, Route::Add, Route::Account(1)] {
        app.visit(route);
        assert!(app.page().contains("We can’t read your saved accounts"));
    }
    assert_eq!(app.act("reload", ""), [Effect::Draw]);
    app.visit(Route::Sample);
    assert!(app.page().contains("Made-up money at sample prices"));

    let blocked = Memory::default();
    blocked.locked.set(true);
    let mut app = App::new(blocked, 1);
    app.visit(Route::Add);
    assert!(app.page().contains("doesn’t let Voyager save anything"));

    let full = Memory::default();
    full.full.set(true);
    let mut app = App::new(full.clone(), 1);
    app.act("hide", "");
    let page = app.page();
    assert!(page.contains("didn’t save your last change") && page.contains(r#"data-act="save""#));
    tags(&page);
    full.full.set(false);
    app.act("save", "");
    assert!(!app.page().contains("didn’t save"));
}

/// The policy in `index.html` and the providers in the shared code are two lists of the same thing.
#[test]
fn the_page_may_reach_exactly_the_providers_it_can_ask() {
    let page = include_str!("../../static/index.html");
    // It names no other site, and no site learns from which page somebody came.
    assert!(page.contains(r#"<meta name="referrer" content="no-referrer">"#));
    assert_eq!(page.to_lowercase().matches("<script").count(), 1);
    let policy = after(page, r#"Content-Security-Policy" content=""#);
    let policy = policy.split('"').next().unwrap();
    let rule = |name: &str| -> Vec<&str> {
        let rules = policy.split(';').map(str::trim);
        let mut found = rules.filter_map(|rule| rule.strip_prefix(name)?.strip_prefix(' '));
        let sources = found.next().unwrap().split(' ').collect();
        assert_eq!(found.next(), None, "{name}");
        sources
    };
    let asked = Chain::ALL.into_iter().filter(|chain| checkable(*chain));
    let asked: Vec<_> = asked
        .map(|chain| format!("https://{}", chain.provider()))
        .collect();
    assert_eq!(rule("connect-src")[0], "'self'");
    assert_eq!(rule("connect-src")[1..], asked);
    for (name, sources) in [
        ("default-src", &["'none'"][..]),
        ("style-src", &["'self'"]),
        ("font-src", &["'self'"]),
        ("img-src", &["'self'", "data:"]),
        ("base-uri", &["'none'"]),
        ("form-action", &["'none'"]),
    ] {
        assert_eq!(rule(name), sources, "{name}");
    }
    let scripts = rule("script-src");
    assert_eq!(scripts[..2], ["'self'", "'wasm-unsafe-eval'"]);
    assert!(scripts.len() == 3 && scripts[2].starts_with("'sha256-"));
}

/// Every class in the pages has a rule, and every rule has a use. Texts can't tell when one is missing.
#[test]
fn the_style_sheet_and_the_pages_know_the_same_classes() {
    let style = include_str!("../../static/style.css");
    let mut app = example("Main");
    lengthen(&mut app);
    let twin = add("Main", Chain::Ethereum, BASE);
    app.vault.commit(twin).unwrap();
    let mut html = everything(&mut app).concat() + shell();
    app.visit(Route::Home);
    let started = check(&mut app, 1);
    app.waiting(&started);
    app.visit(Route::Home);
    html += &app.page();
    app.vault.commit(online(1, false)).unwrap();
    html += &app.page();
    html += include_str!("../../static/index.html");
    let used: std::collections::BTreeSet<_> = html
        .split(r#"class=""#)
        .skip(1)
        .flat_map(|rest| rest.split('"').next().unwrap().split(' '))
        .filter(|class| !class.is_empty())
        .collect();
    let named = |class: &str| {
        style.split(&format!(".{class}")).skip(1).any(|rest| {
            !rest.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        })
    };
    // The browser part looks for these.
    let plain = ["hero", "list"];
    for class in &used {
        assert!(named(class) || plain.contains(class), "{class} has no rule");
    }
    for part in style.split('.').skip(1) {
        let end = part.find(|c: char| !c.is_ascii_alphanumeric() && c != '-');
        let class = &part[..end.unwrap_or(part.len())];
        if class.starts_with(|c: char| c.is_ascii_alphabetic()) && !class.starts_with("woff") {
            let from_browser = include_str!("../browser.rs").to_owned()
                + include_str!("../browser/frames.rs")
                + include_str!("../browser/parts.rs")
                + include_str!("../browser/planets.rs")
                + include_str!("../browser/sheet.rs")
                + include_str!("../browser/stage.rs");
            let from_browser = from_browser
                .split('"')
                .any(|text| text.split(' ').any(|word| word == class));
            assert!(used.contains(class) || from_browser, "{class} is not used");
        }
    }
}
