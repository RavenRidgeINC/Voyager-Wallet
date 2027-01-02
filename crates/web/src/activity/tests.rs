use super::*;
use crate::app::tests::{check, online, with};
use crate::route::Route;
use crate::store::tests::{BASE, BTC, EVM, Memory, SOL, add};
use crate::text::HIDDEN;

const NOW: u64 = 1_700_000_000;
const TIP: u64 = 816_000;
const OTHER: &str = "1BvBMSEYstWetqTFn5Au4m4GFg7xJaNVN2";

fn id(number: u64) -> String {
    format!("{number:064x}")
}

/// A received amount in a block. The number makes its ID.
fn one(number: u64, block: Option<(u64, u64)>) -> Transaction {
    Transaction {
        id: id(number),
        kind: Kind::Received,
        amount: "0.04125".into(),
        fee: "0.00000141".into(),
        paid: false,
        block,
    }
}

/// A page with these transactions, each an hour older than the one before it.
fn page(numbers: std::ops::Range<u64>, more: bool) -> History {
    let block = |number| Some((TIP - number, NOW - number * 3_600));
    History {
        transactions: numbers.map(|number| one(number, block(number))).collect(),
        tip: Some(TIP),
        more,
    }
}

fn loads(effects: &[Effect]) -> Vec<Load> {
    let loads = effects.iter().filter_map(|effect| match effect {
        Effect::Load(load) => Some(load.clone()),
        _ => None,
    });
    loads.collect()
}

/// Opens the page of this account and says yes to the question.
fn agree(app: &mut App<Memory>, account: u32) -> Load {
    app.visit(Route::Account(account));
    app.act("sheet", "activity");
    loads(&app.act("activity", "")).remove(0)
}

fn savings() -> App<Memory> {
    with(&[("Savings", Chain::Bitcoin, BTC), ("Main", Chain::Base, EVM)])
}

/// An account with a waiting transaction, one of every kind and, if there is `more`, a full page below them.
pub(crate) fn load_examples(app: &mut App<Memory>, account: u32, more: bool) {
    let load = agree(app, account);
    let mut all = page(0..4, more);
    for (one, (kind, amount, fee, paid)) in all.transactions.iter_mut().zip([
        (Kind::Received, "0.03217", "0.00000311", false),
        (Kind::Sent, "1234.56789012", "0.00000322", true),
        (Kind::Sent, "0.07431", "0.00000333", false),
        (Kind::Internal, "0.00000344", "0.00000344", true),
    ]) {
        (one.kind, one.amount, one.fee, one.paid) = (kind, amount.into(), fee.into(), paid);
    }
    all.transactions[0].block = None;
    app.loaded(&load, Ok(all));
}

/// How many transactions are on the page.
fn rows(app: &App<Memory>) -> usize {
    app.page().matches(r#"data-act="transaction""#).count()
}

fn sheet(app: &App<Memory>) -> String {
    app.panel().map(|panel| panel.html).unwrap_or_default()
}

#[test]
fn nobody_is_asked_before_the_question_is_answered() {
    let mut app = savings();
    // Neither opening the page nor a check of the balance asks for transactions.
    app.visit(Route::Account(1));
    assert!(app.page().contains("Show transactions</button>"));
    assert_eq!(check(&mut app, 1).len(), 1);
    app.visit(Route::Home);
    app.act("sheet", "check-all");
    assert!(loads(&app.act("check-all", "")).is_empty());
    app.visit(Route::Account(1));
    for act in ["activity", "latest", "older", "transaction", "copy-id"] {
        assert!(app.act(act, "").is_empty(), "{act}");
    }
    // Opening the question isn't an answer, and neither is closing it.
    assert!(loads(&app.act("sheet", "activity")).is_empty());
    let question = sheet(&app);
    for words in [
        "Show transactions of Savings?",
        "Voyager asks blockstream.info for the transactions of this address. They see the public address and your IP address, now and when you load older ones or refresh.",
    ] {
        assert!(question.contains(words), "{question}");
    }
    app.act("close", "");
    for act in ["activity", "latest", "older"] {
        assert!(app.act(act, "").is_empty(), "{act}");
    }
    app.act("sheet", "activity");
    let effects = app.act("activity", "");
    assert_eq!(effects[0], Effect::Draw);
    let started = loads(&effects);
    assert_eq!((started.len(), app.sheet), (1, None));
    let job = &started[0].job;
    assert_eq!((job.id, job.chain, &*job.address), (1, Chain::Bitcoin, BTC));
    assert_eq!(started[0].after, None);

    // It comes once for each account.
    app.loaded(&started[0], Ok(page(0..25, true)));
    assert!(app.act("sheet", "activity").is_empty() && app.sheet.is_none());
    assert_eq!(loads(&app.act("latest", "")).len(), 1);
    let twin = app.vault.commit(add("Two", Chain::Bitcoin, OTHER)).unwrap();
    app.visit(Route::Account(twin));
    assert!(app.act("latest", "").is_empty());
    assert_eq!(rows(&app), 0);
    assert!(app.page().contains("Show transactions</button>"));
}

#[test]
fn only_bitcoin_accounts_have_transactions() {
    let mut app = with(&[
        ("Main", Chain::Ethereum, EVM),
        ("Spending", Chain::Base, BASE),
        ("Trading", Chain::Solana, SOL),
        ("Travel", Chain::Near, "sample.near"),
    ]);
    let real = (1..=4).map(Route::Account);
    for route in real.chain((1..=6).map(Route::SampleAccount)) {
        app.visit(route);
        assert!(!app.page().contains("Activity"), "{route:?}");
        app.act("sheet", "activity");
        assert_eq!(app.sheet, None);
        assert!(app.act("activity", "").is_empty());
    }
}

#[test]
fn every_page_follows_the_last_transaction_of_the_one_before() {
    let mut app = savings();
    let first = agree(&mut app, 1);
    // One request at a time, whatever is pressed meanwhile.
    for act in ["latest", "older"] {
        assert!(app.act(act, "").is_empty(), "{act}");
    }
    app.loaded(&first, Ok(page(0..25, true)));
    let older = loads(&app.act("older", "")).remove(0);
    assert_eq!(older.after, Some(id(24)));
    assert_eq!(older.job.address, BTC);
    assert!(app.act("latest", "").is_empty());
    let more = History {
        tip: None,
        ..page(25..50, true)
    };
    app.now = NOW + 300;
    app.loaded(&older, Ok(more));
    assert_eq!(rows(&app), 50);
    // The time is the one of the newest page.
    let time = format!(r#"Loaded <span data-ago="{NOW}">5 min ago"#);
    assert!(app.page().contains(&time));
    let older = loads(&app.act("older", "")).remove(0);
    assert_eq!(older.after, Some(id(49)));
    app.loaded(&older, Ok(page(50..50, false)));
    // That was the last page.
    assert_eq!(rows(&app), 50);
    let all = app.page();
    assert!(all.contains("No older transactions.") && !all.contains("Load older"));
    assert!(app.act("older", "").is_empty());
    // A refresh asks for the newest page and starts the list anew.
    let latest = loads(&app.act("latest", "")).remove(0);
    assert_eq!(latest.after, None);
    assert_eq!(rows(&app), 50);
    app.now = NOW + 600;
    app.loaded(&latest, Ok(page(1_000..1_025, true)));
    assert_eq!(rows(&app), 25);
    assert!(app.page().contains(&id(1_000)) && !app.page().contains(&id(24)));
    let time = format!(r#"Loaded <span data-ago="{}">just now"#, NOW + 600);
    assert!(app.page().contains(&time));
}

#[test]
fn a_late_answer_shows_up_nowhere() {
    // The account was removed. Then the same address is another account, without transactions.
    let mut app = savings();
    let started = agree(&mut app, 1);
    app.act("sheet", "remove");
    app.act("remove", "");
    assert!(!app.wanted(&started.job));
    assert!(app.loaded(&started, Ok(page(0..3, false))).is_empty());
    assert!(app.activities.is_empty());
    let again = app.vault.commit(add("Again", Chain::Bitcoin, BTC)).unwrap();
    app.visit(Route::Account(again));
    assert!(app.loaded(&started, Ok(page(0..3, false))).is_empty());
    assert_eq!(rows(&app), 0);

    // Everything was forgotten, and the numbers start again.
    let mut app = savings();
    let started = agree(&mut app, 1);
    app.act("sheet", "forget");
    app.act("forget", "");
    app.vault.commit(online(1, true)).unwrap();
    app.vault.commit(add("New", Chain::Bitcoin, BTC)).unwrap();
    app.visit(Route::Account(1));
    assert!(app.loaded(&started, Ok(page(0..3, false))).is_empty());
    assert!(app.loading(&started).is_empty());
    assert_eq!(rows(&app), 0);
    assert!(app.page().contains("Show transactions</button>"));

    // The request was given up with the page, and a newer one took its place.
    let mut app = savings();
    let first = agree(&mut app, 1);
    app.stop(false);
    let second = agree(&mut app, 1);
    assert!(app.loaded(&first, Ok(page(0..3, false))).is_empty());
    assert!(app.wanted(&second.job) && !app.wanted(&first.job));
    app.loaded(&second, Ok(page(0..2, false)));
    assert!(app.loaded(&second, Ok(page(0..3, false))).is_empty());
    assert_eq!(rows(&app), 2);
}

#[test]
fn another_tab_takes_them_away_too() {
    let tabs = || {
        let disk = Memory::default();
        let mut one = App::new(disk.clone(), NOW);
        let savings = add("Savings", Chain::Bitcoin, BTC);
        one.vault.commit(online(1, true)).unwrap();
        one.vault.commit(savings).unwrap();
        load_examples(&mut one, 1, true);
        one.act("transaction", &id(1));
        assert!(sheet(&one).contains("1,234.56789012"));
        (one, App::new(disk, NOW))
    };
    // It removes the account.
    let (mut one, mut two) = tabs();
    let older = loads(&one.act("older", "")).remove(0);
    two.visit(Route::Account(1));
    two.act("sheet", "remove");
    two.act("remove", "");
    one.changed_elsewhere(false);
    assert!(one.activities.is_empty() && one.sheet.is_none());
    assert!(one.loaded(&older, Ok(page(25..50, true))).is_empty());
    // It forgets everything and adds the same address, which gets the same number, before this one hears of it.
    let (mut one, mut two) = tabs();
    two.act("sheet", "forget");
    two.act("forget", "");
    two.vault.commit(online(1, true)).unwrap();
    two.vault.commit(add("New", Chain::Bitcoin, BTC)).unwrap();
    one.changed_elsewhere(true);
    assert!(one.activities.is_empty() && one.sheet.is_none());
    assert!(one.page().contains("Show transactions</button>"));
    // Another address under this number, and a change here comes before the word about it.
    let (mut one, mut two) = tabs();
    two.act("sheet", "forget");
    two.act("forget", "");
    two.vault.commit(online(1, true)).unwrap();
    two.vault.commit(add("New", Chain::Bitcoin, OTHER)).unwrap();
    one.act("close", "");
    one.act("hide", "");
    one.act("hide", "");
    assert_eq!((rows(&one), one.accounts().len()), (0, 1));
    assert!(one.act("transaction", &id(1)).is_empty() && one.act("older", "").is_empty());
}

#[test]
fn transactions_are_never_saved() {
    let disk = Memory::default();
    let mut app = App::new(disk.clone(), NOW);
    let savings = add("Savings", Chain::Bitcoin, BTC);
    app.vault.commit(online(1, true)).unwrap();
    app.vault.commit(savings).unwrap();
    let before = disk.text();
    load_examples(&mut app, 1, true);
    let older = loads(&app.act("older", "")).remove(0);
    app.loaded(&older, Ok(page(25..50, true)));
    app.act("transaction", &id(30));
    assert_eq!(disk.text(), before);
    // Nor with something else that is.
    app.act("hide", "");
    app.act("sheet", "rename");
    app.input("rename", "Other", false);
    app.submit("rename");
    let saved = disk.text();
    assert!(saved.contains("Other"));
    for part in [&id(1), &id(30), "0.04125", "1234.56789012", "816000"] {
        assert!(!saved.contains(part), "{part} in {saved}");
    }
    // After a reload of the page they are gone, and the question comes again.
    let mut app = App::new(disk, NOW);
    app.visit(Route::Account(1));
    assert_eq!(rows(&app), 0);
    assert!(app.act("latest", "").is_empty());
    assert!(app.page().contains("Show transactions</button>"));
}

#[test]
fn a_failure_keeps_what_is_there() {
    let mut app = savings();
    let first = agree(&mut app, 1);
    let effects = app.loaded(&first, Err(Reason::Busy));
    let failed = Effect::Say("We couldn’t load transactions of Savings".into());
    assert_eq!(effects[1], failed);
    let html = app.page();
    assert!(html.contains(
        "We couldn’t load the transactions. blockstream.info gets too many requests right now."
    ));
    assert!(html.contains(r#"aria-label="Try again, transactions">Try again</button>"#));
    // Trying again needs no second yes.
    let first = loads(&app.act("latest", "")).remove(0);
    app.loaded(&first, Ok(page(0..25, true)));
    assert!(!app.page().contains("We couldn’t"));

    for (act, what, other) in [
        ("older", "the older transactions", "Refresh</button>"),
        (
            "latest",
            "the latest transactions",
            "Load older transactions</button>",
        ),
    ] {
        for answer in [
            Err(Reason::Slow),
            Err(Reason::Offline),
            Err(Reason::Unknown),
        ] {
            let reason = *answer.as_ref().unwrap_err();
            let load = loads(&app.act(act, "")).remove(0);
            app.loading(&load);
            assert!(!app.page().contains("We couldn’t"));
            let effects = app.loaded(&load, answer);
            assert_eq!(effects, [Effect::Progress, failed.clone()]);
            let html = app.page();
            assert_eq!(rows(&app), 25);
            let why = reason.text(Chain::Bitcoin);
            assert!(
                html.contains(&format!("We couldn’t load {what}.{why}</p>")),
                "{html}"
            );
            assert!(html.contains(other) && !html.contains("aria-disabled"));
            assert_eq!(html.matches("We couldn’t").count(), 1);
        }
        let load = loads(&app.act(act, "")).remove(0);
        app.loaded(
            &load,
            Ok(page(if act == "older" { 25..50 } else { 0..25 }, true)),
        );
        assert!(!app.page().contains("We couldn’t"));
        assert_eq!(rows(&app), if act == "older" { 50 } else { 25 });
        let load = loads(&app.act("latest", "")).remove(0);
        app.loaded(&load, Ok(page(0..25, true)));
    }
    // A page that has something from the list again can't be the next one.
    let older = loads(&app.act("older", "")).remove(0);
    app.loaded(&older, Ok(page(24..49, true)));
    assert_eq!(rows(&app), 25);
    assert!(
        app.page()
            .contains("We couldn’t load the older transactions.</p>")
    );
}

#[test]
fn waiting_is_mentioned_only_if_it_takes_a_moment() {
    let mut app = savings();
    let first = agree(&mut app, 1);
    assert!(app.page().contains("Show transactions</button>"));
    let effects = app.loading(&first);
    assert_eq!(
        effects,
        [
            Effect::Progress,
            Effect::Say("Loading transactions of Savings".into())
        ]
    );
    let html = app.page();
    assert!(html.contains("Loading from blockstream.info…"));
    assert!(html.contains(r#" aria-disabled="true">Loading…</button>"#));
    let effects = app.loaded(&first, Ok(page(0..25, true)));
    assert_eq!(
        effects[1],
        Effect::Say("25 transactions of Savings loaded".into())
    );
    assert!(app.loading(&first).is_empty());
    for (act, labels) in [
        ("older", ["Loading…", "Refresh"]),
        ("latest", ["Load older transactions", "Refreshing…"]),
    ] {
        let load = loads(&app.act(act, "")).remove(0);
        assert!(!app.page().contains("aria-disabled"));
        app.loading(&load);
        for label in labels {
            let button = format!(r#" aria-disabled="true">{label}</button>"#);
            assert!(app.page().contains(&button), "{label}");
        }
        app.loaded(&load, Ok(page(25..26, true)));
    }
}

/// Whoever used the keyboard goes on with what the button brought.
#[test]
fn the_focus_goes_on_to_what_was_loaded() {
    let mut app = savings();
    let first = agree(&mut app, 1);
    let row = |number| format!(r#"[data-act="transaction"][data-id="{}"]"#, id(number));
    let latest = || r#"[data-act="latest"]"#.to_owned();
    let asked = r#"[data-id="activity"],[data-act="latest"]"#;
    let effects = app.loaded(&first, Err(Reason::Unknown));
    assert_eq!(effects[0], Effect::Onward(asked, latest()));
    let first = loads(&app.act("latest", "")).remove(0);
    let effects = app.loaded(&first, Ok(page(0..25, true)));
    assert_eq!(effects[0], Effect::Onward(asked, row(0)));
    for (numbers, next, said) in [
        (25..50, row(25), "25 older transactions of Savings loaded"),
        (50..51, row(50), "1 older transaction of Savings loaded"),
        (51..51, latest(), "Savings has no older transactions"),
    ] {
        let older = loads(&app.act("older", "")).remove(0);
        let effects = app.loaded(&older, Ok(page(numbers, true)));
        let on = Effect::Onward(r#"[data-act="older"]"#, next);
        assert_eq!(effects, [on, Effect::Say(said.into())]);
    }
    // The button for a refresh stays where it is.
    let load = loads(&app.act("latest", "")).remove(0);
    let effects = app.loaded(&load, Ok(page(0..0, false)));
    let said = Effect::Say("Savings has no transactions yet".into());
    assert_eq!(effects, [Effect::Progress, said]);
    let html = app.page();
    assert!(html.contains("No transactions yet.") && html.contains("Refresh</button>"));
    assert!(!html.contains("Only this address") && !html.contains("older"));
}

#[test]
fn leaving_the_page_is_no_failure() {
    let mut app = savings();
    let first = agree(&mut app, 1);
    app.loading(&first);
    assert_eq!(app.stop(false), [Effect::Refresh]);
    assert!(app.loaded(&first, Err(Reason::Unknown)).is_empty());
    let html = app.page();
    assert!(html.contains("Show transactions</button>") && !html.contains("We couldn’t"));
    assert!(app.act("latest", "").is_empty());
    let first = agree(&mut app, 1);
    app.loaded(&first, Ok(page(0..25, true)));
    assert!(app.stop(false).is_empty());
    // What is there already stays for somebody who comes back.
    let older = loads(&app.act("older", "")).remove(0);
    app.loading(&older);
    assert_eq!(app.stop(true), [Effect::Refresh]);
    assert!(app.loaded(&older, Err(Reason::Unknown)).is_empty());
    assert_eq!(rows(&app), 25);
    assert!(!app.page().contains("We couldn’t") && !app.page().contains("aria-disabled"));
    assert_eq!(loads(&app.act("older", "")).len(), 1);
}

#[test]
fn rows_say_what_happened_to_the_balance() {
    let mut app = savings();
    load_examples(&mut app, 1, false);
    let html = app.page();
    let row = |number| {
        let (_, row) = html
            .split_once(&format!(r#"data-id="{}""#, id(number)))
            .unwrap();
        row.split("</li>").next().unwrap().to_owned()
    };
    for (number, sign, words, amount) in [
        (
            0,
            Icon::Wait,
            "<b>Received</b><small>Waiting for confirmation</small>",
            "+0.03217 BTC",
        ),
        (1, Icon::Send, "<b>Sent</b>", "−1,234.56789012 BTC"),
        (2, Icon::Send, "<b>Sent</b>", "−0.07431 BTC"),
        (
            3,
            Icon::Within,
            "<b>Moved within this address</b>",
            "−0.00000344 BTC",
        ),
    ] {
        let row = row(number);
        assert!(row.contains(&icon(sign)) && row.contains(words), "{row}");
        assert!(row.contains(&format!("<b>{amount}</b>")), "{row}");
    }
    assert!(row(1).contains(r#"<span class="sr">14 Nov 2023, </span>21:13 UTC</small>"#));
    assert!(
        html.contains("Only this address. Change that went to another address counts as sent.")
    );
    assert!(html.contains("from blockstream.info"));
    // Nothing came in or went out, so there is no sign either.
    let load = loads(&app.act("latest", "")).remove(0);
    let mut none = page(0..1, false);
    none.transactions[0].kind = Kind::Sent;
    none.transactions[0].amount = "0".into();
    app.loaded(&load, Ok(none));
    assert!(app.page().contains("<b>0 BTC</b>"));
}

#[test]
fn days_are_days_in_utc() {
    let mut app = savings();
    let load = agree(&mut app, 1);
    // Around midnight, over a leap day and a new year. The time of a block can be before that of the one below it.
    let times = [
        1_709_251_200,
        1_709_251_199,
        1_709_251_260,
        1_709_164_800,
        1_709_164_799,
        1_704_067_200,
        1_704_067_199,
    ];
    let blocks = (1..).zip(times);
    let blocks = blocks.map(|(number, time)| one(number, Some((TIP - number, time))));
    let all = History {
        transactions: blocks.collect(),
        tip: Some(TIP),
        more: false,
    };
    app.loaded(&load, Ok(all));
    let html = app.page();
    let days: Vec<_> = html.split(r#"<h3 class="day">"#).skip(1).collect();
    let days: Vec<_> = days
        .iter()
        .map(|part| {
            let (day, rows) = part.split_once("</h3>").unwrap();
            let times = rows.split(", </span>").skip(1);
            let times: Vec<_> = times.map(|time| time.split('<').next().unwrap()).collect();
            (day, times)
        })
        .collect();
    assert_eq!(
        days,
        [
            ("1 Mar 2024", vec!["00:00 UTC", "00:01 UTC"]),
            ("29 Feb 2024", vec!["23:59 UTC", "00:00 UTC"]),
            ("28 Feb 2024", vec!["23:59 UTC"]),
            ("1 Jan 2024", vec!["00:00 UTC"]),
            ("31 Dec 2023", vec!["23:59 UTC"]),
        ]
    );
}

#[test]
fn a_transaction_is_shown_in_full() {
    let mut app = savings();
    load_examples(&mut app, 1, false);
    for (number, title, parts) in [
        (
            0,
            "Received",
            [
                "+0.03217 BTC",
                "Waiting for confirmation",
                "None yet",
                "0.00000311 BTC<small>Paid by the sender</small>",
            ],
        ),
        (
            1,
            "Sent",
            [
                "−1,234.56789012 BTC",
                "14 Nov 2023, 21:13 UTC",
                "<dd>2</dd>",
                "0.00000322 BTC<small>Included in the amount</small>",
            ],
        ),
        (
            2,
            "Sent",
            [
                "−0.07431 BTC",
                "14 Nov 2023, 20:13 UTC",
                "<dd>3</dd>",
                "0.00000333 BTC<small>For the whole transaction</small>",
            ],
        ),
        (
            3,
            "Moved within this address",
            [
                "−0.00000344 BTC",
                "14 Nov 2023, 19:13 UTC",
                "<dd>4</dd>",
                "0.00000344 BTC<small>Included in the amount</small>",
            ],
        ),
    ] {
        app.act("transaction", &id(number));
        let html = sheet(&app);
        assert!(
            html.contains(&format!(r#"id="sheet">{title}</h2>"#)),
            "{html}"
        );
        for part in parts {
            assert!(html.contains(part), "{part} in {html}");
        }
        assert!(html.contains(&addr(&id(number))));
        let link = format!(
            r#"<a class="btn alt" target="_blank" rel="noopener noreferrer" href="https://blockstream.info/tx/{}">Open on blockstream.info</a>"#,
            id(number)
        );
        assert!(html.contains(&link), "{html}");
        assert!(html.contains(
            "blockstream.info then sees your IP address and which transaction you look at."
        ));
        let said = [
            "Transaction ID copied",
            "Select the transaction ID to copy it",
        ];
        assert_eq!(app.act("copy-id", ""), [Effect::Copy(id(number), said)]);
        app.act("close", "");
    }
    // Only a transaction from the list can be opened.
    assert!(app.act("transaction", &id(9)).is_empty() && app.sheet.is_none());

    // The latest block has one confirmation, and so has one that is newer than the answer about the latest.
    // New coins have no sender.
    let load = loads(&app.act("latest", "")).remove(0);
    let mut newest = page(0..1, false);
    newest.transactions[0].fee = "0".into();
    newest.transactions.push(one(7, Some((1, NOW))));
    newest.transactions.insert(0, one(8, Some((TIP + 1, NOW))));
    app.loaded(&load, Ok(newest));
    for (number, count) in [(0, "1".to_owned()), (7, TIP.to_string()), (8, "1".into())] {
        app.act("transaction", &id(number));
        let html = sheet(&app);
        assert!(html.contains(&format!("<dd>{count}</dd>")), "{html}");
        assert_eq!(html.contains("Paid by the sender"), number != 0);
    }
}

/// A slow refresh must not take away or change what somebody reads, except for the better.
#[test]
fn a_refresh_leaves_the_open_transaction_alone() {
    let mut app = savings();
    load_examples(&mut app, 1, true);
    let older = loads(&app.act("older", "")).remove(0);
    app.loaded(&older, Ok(page(25..50, true)));
    for (number, confirmed) in [(30, "<dd>41</dd>"), (0, "<dd>11</dd>")] {
        let load = loads(&app.act("latest", "")).remove(0);
        app.act("transaction", &id(number));
        let mut new = page(0..25, true);
        new.tip = Some(TIP + 10);
        app.loaded(&load, Ok(new));
        assert_eq!(app.sheet, Some(Sheet::Transaction));
        let html = sheet(&app);
        assert!(
            html.contains(&addr(&id(number))) && html.contains(confirmed),
            "{html}"
        );
        app.act("close", "");
        load_examples_again(&mut app);
    }
}

/// The first transaction waits for its block again.
fn load_examples_again(app: &mut App<Memory>) {
    let load = loads(&app.act("latest", "")).remove(0);
    let mut all = page(0..25, true);
    all.transactions[0].block = None;
    app.loaded(&load, Ok(all));
}

#[test]
fn hidden_amounts_are_in_neither_the_list_nor_the_sheet() {
    let mut app = savings();
    load_examples(&mut app, 1, true);
    let amounts = [
        "0.03217",
        "1,234.56789012",
        "0.07431",
        "0.00000344",
        "0.00000322",
    ];
    let all = |app: &mut App<Memory>| {
        let mut html = app.page();
        for number in 0..4 {
            app.act("transaction", &id(number));
            html += &sheet(app);
        }
        app.act("close", "");
        html
    };
    let shown = all(&mut app);
    for amount in amounts {
        assert!(shown.contains(amount), "{amount}");
    }
    app.act("hide", "");
    let hidden = all(&mut app);
    for amount in amounts {
        assert!(!hidden.contains(amount), "{amount}");
    }
    assert!(hidden.contains(&format!("<b>−{HIDDEN} BTC</b>")));
    assert_eq!(hidden.matches(HIDDEN).count(), 4 + 4 * 2);
}
