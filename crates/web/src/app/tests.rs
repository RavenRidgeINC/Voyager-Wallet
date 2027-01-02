use super::*;
use crate::store::tests::{BASE, BTC, EVM, Memory, SOL, add, reading};
use crate::text::addr;
use voyager_core::Balance;
use voyager_formats::write_snapshot;

const NOW: u64 = 1_700_000_000;
const EVM_NETWORKS: [Chain; 5] = [
    Chain::Ethereum,
    Chain::Base,
    Chain::Arbitrum,
    Chain::Optimism,
    Chain::Polygon,
];
const PHRASE: &str =
    "abandon ability able about above absent absorb abstract absurd abuse access accident";
/// Its first 43 letters without spaces are a Solana address.
const DISGUISED: &str =
    "abstract business consider champion daughter mountain attitude between cat dog art egg";
const COPIED: [&str; 2] = ["Address copied", "Select the address to copy it"];
const KEY: &str = "0x4c0883a69102937d6231471b5dbb6204fe5129617082792ae468d01a3f362318";

fn open(disk: &Memory) -> App<Memory> {
    App::new(disk.clone(), NOW)
}

/// An app whose wallet is online and already has these accounts, numbered from one.
pub(crate) fn with(accounts: &[(&str, Chain, &str)]) -> App<Memory> {
    let mut app = open(&Memory::default());
    app.vault.commit(online(1, true)).unwrap();
    for (name, chain, address) in accounts {
        app.vault.commit(add(name, *chain, address)).unwrap();
    }
    app
}

pub(crate) fn online(id: u32, online: bool) -> Change {
    Change::EditWallet {
        id,
        name: None,
        online: Some(online),
    }
}

fn balances(chain: Chain, amounts: &[&str]) -> Vec<Balance> {
    reading(chain, 1, amounts).balances
}

fn answer(
    chain: Chain,
    observed_at: u64,
    amounts: &[&str],
) -> Result<voyager_live::Reading, Reason> {
    Ok(voyager_live::Reading {
        height: "Block 5".into(),
        balances: balances(chain, amounts),
        observed_at,
    })
}

fn snapshot(chain: Chain, observed_at: u64, amounts: &[&str]) -> String {
    write_snapshot(&Snapshot {
        chain,
        observed_at,
        balances: balances(chain, amounts),
    })
    .unwrap()
}

/// The checks that these steps start.
fn jobs(effects: &[Effect]) -> Vec<Job> {
    let started = effects.iter().filter_map(|effect| match effect {
        Effect::Check(jobs) => Some(jobs.clone()),
        _ => None,
    });
    started.flatten().collect()
}

fn hint(app: &App<Memory>, name: &str) -> String {
    let hints = app.hints().into_iter();
    hints
        .filter(|(other, _)| *other == name)
        .map(|(_, html)| html)
        .collect()
}

fn sheet(app: &App<Memory>) -> String {
    app.panel().map(|panel| panel.html).unwrap_or_default()
}

/// Goes through every page change like the browser does.
fn follow(app: &mut App<Memory>, effects: Vec<Effect>) -> Vec<Effect> {
    for effect in &effects {
        if let Effect::Go(route) | Effect::Replace(route) | Effect::Up(route) = effect {
            app.visit(*route);
        }
    }
    effects
}

fn press(app: &mut App<Memory>, act: &str, id: &str) -> Vec<Effect> {
    let effects = app.act(act, id);
    follow(app, effects)
}

/// Opens the question and says yes.
pub(crate) fn check(app: &mut App<Memory>, id: u32) -> Vec<Job> {
    app.act("sheet", &format!("check/{id}"));
    jobs(&press(app, "check", &id.to_string()))
}

fn paste(app: &mut App<Memory>, address: &str) {
    press(app, "go", "#/add");
    app.input("address", address, true);
}

fn send(app: &mut App<Memory>, form: &str) -> Vec<Effect> {
    let effects = app.submit(form);
    follow(app, effects)
}

fn names(app: &App<Memory>) -> Vec<&str> {
    let shown = app.on(app.network());
    shown.map(|account| account.name.as_str()).collect()
}

fn amount(app: &App<Memory>, id: u32) -> &str {
    let reading = app.saved(id).unwrap().reading.as_ref();
    reading.map_or("", |reading| &reading.balances[0].amount)
}

#[test]
fn opening_and_walking_around_asks_nobody() {
    let mut app = with(&[("Main", Chain::Ethereum, EVM), ("", Chain::Bitcoin, BTC)]);
    for route in [
        Route::Home,
        Route::Account(1),
        Route::Add,
        Route::Sample,
        Route::SampleAccount(1),
        Route::Send,
        Route::Home,
    ] {
        app.visit(route);
        assert_eq!(app.route, route);
    }
    for (act, id) in [
        ("go", "#/account/1"),
        ("sheet", "check-all"),
        ("sheet", "check/1"),
        ("sheet", "receive"),
        ("sheet", "nothing"),
        ("hide", ""),
        ("list", "coins"),
        ("coin", "ETH"),
        ("copy", "1"),
        ("reload", ""),
        ("save", ""),
        ("unknown", "1"),
    ] {
        assert!(jobs(&app.act(act, id)).is_empty(), "{act}");
    }
    assert!(jobs(&app.changed_elsewhere(false)).is_empty());
}

#[test]
fn an_address_names_its_network() {
    for (address, chain) in [
        (BTC, Chain::Bitcoin),
        (SOL, Chain::Solana),
        ("sample.near", Chain::Near),
    ] {
        let mut app = with(&[]);
        paste(&mut app, &format!(" {address}\n"));
        assert_eq!(app.chosen(), Some(chain));
        assert!(hint(&app, "address").contains(chain.name()));
        let effects = send(&mut app, "add");
        // Adding asks nobody. The new account waits in the list.
        assert_eq!(
            effects,
            [
                Effect::Up(Route::Home),
                Effect::Enter(1),
                Effect::Focus(row(1)),
                Effect::Say(format!("{} added", chain.name()))
            ]
        );
        let account = app.account(1).unwrap();
        assert_eq!(
            (account.name.as_str(), account.chain),
            (chain.name(), chain)
        );
        assert_eq!(account.address.as_deref(), Some(address));
        assert_eq!(account.reading, None);
        // The next account starts with an empty form.
        assert!(app.add.address.is_empty());
    }
}

#[test]
fn one_address_on_five_networks_is_five_accounts() {
    let mut app = with(&[]);
    for (id, chain) in (1..).zip(EVM_NETWORKS) {
        paste(&mut app, EVM);
        // Even the last one left is a choice.
        assert_eq!(app.chosen(), None);
        assert_eq!(app.submit("add"), [Effect::Hints, focus("chain")]);
        assert!(hint(&app, "error").contains("Choose a network"));
        // A network that the address doesn't fit is none.
        app.change("chain", "bitcoin", false);
        assert_eq!(app.chosen(), None);
        app.change("chain", chain.id(), false);
        assert!(hint(&app, "error").is_empty());
        send(&mut app, "add");
        let account = app.account(id).unwrap();
        assert_eq!(
            (account.name.as_str(), account.chain),
            (chain.name(), chain)
        );
        assert_eq!(account.address.as_deref(), Some(EVM));
    }
    // The newest one is on top.
    let added = ["Polygon", "Optimism", "Arbitrum", "Base", "Ethereum"];
    assert_eq!(names(&app), added);
}

#[test]
fn a_network_that_has_the_address_already_is_no_choice() {
    let mut app = with(&[("Main", Chain::Base, EVM)]);
    for address in [EVM, &EVM.to_lowercase()] {
        paste(&mut app, address);
        app.change("chain", "base", false);
        assert_eq!(app.chosen(), None);
        let list = hint(&app, "address");
        let options: Vec<_> = list.split("<label>").skip(1).collect();
        assert_eq!(options.len(), EVM_NETWORKS.len());
        for (option, chain) in options.into_iter().zip(EVM_NETWORKS) {
            assert!(option.contains(&format!(r#"value="{}""#, chain.id())));
            let words = ["Already added", " disabled"].map(|word| option.contains(word));
            assert_eq!(words, [chain == Chain::Base; 2], "{chain:?}");
            assert!(!option.contains(" checked"));
        }
        assert_eq!(app.submit("add"), [Effect::Hints, focus("chain")]);
    }
    // Another tab adds the one that is chosen here.
    app.change("chain", "polygon", false);
    assert_eq!(app.chosen(), Some(Chain::Polygon));
    for chain in EVM_NETWORKS.into_iter().rev() {
        let _ = app.vault.commit(add("Other", chain, EVM));
        assert_eq!(app.chosen(), None);
    }
    // None is left.
    let said = "You already added this address on Ethereum, Base, Arbitrum, Optimism and Polygon.";
    assert_eq!(hint(&app, "address"), crate::text::wrong(said));
    assert_eq!(app.submit("add"), [Effect::Hints, focus("address")]);
    assert!(hint(&app, "error").is_empty());
    assert_eq!(app.accounts().len(), EVM_NETWORKS.len());
    // An address with one network has no list. Its account is named instead.
    for error in ["", "You already added this account as Bitcoin."] {
        paste(&mut app, BTC);
        send(&mut app, "add");
        assert_eq!(hint(&app, "error"), crate::text::wrong(error));
    }
}

#[test]
fn mistakes_in_an_address_are_named_but_not_while_typing() {
    let broken = "bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t5";
    let mut app = with(&[]);
    press(&mut app, "go", "#/add");
    app.input("address", &broken[..20], false);
    assert!(hint(&app, "address").is_empty());
    app.change("address", &broken[..20], false);
    assert!(hint(&app, "address").contains("mistyped or cut off"));

    for (text, words) in [
        (
            broken,
            "This looks like a Bitcoin address, but its built-in check fails",
        ),
        (
            "0x52908400098527886E0f7030069857D2E4169EE7",
            "This looks like an Ethereum address",
        ),
        ("hello", "Check the address. It may be mistyped or cut off."),
        // Names on NEAR, but these endings are too common to guess the network.
        ("token.sweat", "NEAR names need to end in .near or .tg."),
        (" relay.aurora\n", "NEAR names need to end in .near or .tg."),
        ("Relay.aurora", "Check the address."),
        ("pay relay.aurora", "Check the address."),
        ("relay-aurora", "Check the address."),
    ] {
        paste(&mut app, text);
        assert!(hint(&app, "address").contains(words), "{text}");
        let effects = app.submit("add");
        assert_eq!(effects, [Effect::Hints, focus("address")]);
    }
    paste(&mut app, "");
    app.submit("add");
    assert!(hint(&app, "error").contains("Enter a public address."));
    paste(&mut app, BTC);
    app.input("name", &"x".repeat(25), false);
    assert_eq!(app.submit("add"), [Effect::Hints, focus("name")]);
    assert!(hint(&app, "name").contains("up to 24 characters"));
    assert!(app.accounts().is_empty());
}

#[test]
fn a_monero_address_leads_to_the_balance_file() {
    let mut app = with(&[]);
    paste(
        &mut app,
        "4AdUndXHHZ6cfufTMvppY6JwXNouMBzSkbLYfpAV5Usx3skxNgYeYTRj5UzqtReoS44qo9mtmXCqY45DJ852K5Jv2684Rge",
    );
    assert!(hint(&app, "address").contains("Open a balance file"));
    assert_eq!(app.submit("add"), [Effect::Hints, focus("address")]);
    assert!(app.accounts().is_empty());
}

#[test]
fn recovery_phrases_and_private_keys_are_cleared_from_every_field() {
    for (route, open, fields) in [
        (
            Route::Add,
            "",
            &[("address", "address"), ("name", "name")][..],
        ),
        (Route::Account(1), "rename", &[("rename", "rename")]),
        (Route::Send, "", &[("to", "to"), ("amount", "quote")]),
    ] {
        for (field, place) in fields {
            for secret in [PHRASE, KEY] {
                let mut app = with(&[("Main", Chain::Ethereum, EVM)]);
                app.visit(route);
                app.act("sheet", open);
                let effects = app.input(field, secret, true);
                let closed = [Effect::Shut(field), Effect::Put(field, String::new())];
                assert_eq!(effects[..2], closed, "{field}");
                assert!(hint(&app, place).contains("Cleared a possible"), "{field}");
                let state = format!("{:?}{:?}{:?}{:?}", app.add, app.file, app.rename, app.send);
                for part in ["abandon", "accident", "4c0883"] {
                    for text in [&state, &app.page(), &sheet(&app), &format!("{effects:?}")] {
                        assert!(!text.contains(part), "{field}");
                    }
                }
                // The note stays while other fields are filled in, and goes once this one changes.
                for (other, _) in fields {
                    app.input(other, if other == field { "" } else { "1" }, false);
                    app.change(other, "1", false);
                    let stays = other != field;
                    assert_eq!(app.secret, stays.then_some(*field), "{other}");
                    app.input(field, secret, true);
                }
                app.input(field, "1", false);
                assert_eq!(app.secret, None);
            }
        }
    }
}

#[test]
fn a_phrase_typed_word_by_word_is_noticed_too() {
    for (route, field) in [(Route::Add, "address"), (Route::Send, "to")] {
        for phrase in [PHRASE, DISGUISED] {
            let mut app = with(&[]);
            app.visit(route);
            app.act("from", "4");
            let (mut shown, mut closed) = (String::new(), false);
            for letter in phrase.chars() {
                // Later keys go nowhere.
                if closed {
                    break;
                }
                shown.push(letter);
                for effect in app.input(field, &shown, false) {
                    match effect {
                        Effect::Put(_, text) => shown = text,
                        Effect::Shut(name) => closed = name == field,
                        _ => {}
                    }
                }
                // The page may be drawn again at any time, for example under a sheet.
                assert!(app.page().contains(&format!(r#"value="{shown}""#)));
            }
            // At the eighth word, and nobody types into the field after that.
            assert!(closed && shown.is_empty(), "{phrase}: {shown}");
            assert!(hint(&app, field).contains("Cleared a possible"));
            // It can be used again.
            app.input(field, SOL, false);
            assert_eq!(app.secret, None);
        }
    }
}

#[test]
fn spaces_stay_in_the_field_and_are_left_out_of_the_address() {
    for pasted in [true, false] {
        let mut app = with(&[]);
        press(&mut app, "go", "#/add");
        let spaced = format!(" {} {}", &BTC[..8], &BTC[8..]);
        assert_eq!(app.input("address", &spaced, pasted), [Effect::Hints]);
        assert_eq!(
            (app.add.address.as_str(), &app.add.tried),
            (&spaced[..], &pasted)
        );
        assert_eq!(app.chosen(), Some(Chain::Bitcoin));
        send(&mut app, "add");
        assert_eq!(app.account(1).unwrap().address.as_deref(), Some(BTC));
        // The same for one in many small groups.
        press(&mut app, "go", "#/add");
        let letters: Vec<_> = EVM.chars().collect();
        let groups: Vec<String> = letters
            .chunks(4)
            .map(|group| group.iter().collect())
            .collect();
        assert_eq!(
            app.input("address", &groups.join(" "), pasted),
            [Effect::Hints]
        );
        app.change("chain", "base", false);
        send(&mut app, "add");
        assert_eq!(app.account(2).unwrap().address.as_deref(), Some(EVM));
        // Spaces alone are nothing.
        press(&mut app, "go", "#/add");
        app.input("address", "  ", pasted);
        app.change("address", "  ", false);
        app.submit("add");
        assert!(hint(&app, "error").contains("Enter a public address."));
    }
}

#[test]
fn only_what_was_checked_is_kept() {
    for (route, field) in [
        (Route::Add, "address"),
        (Route::Add, "name"),
        (Route::Send, "to"),
        (Route::Send, "amount"),
    ] {
        let mut app = with(&[]);
        app.visit(route);
        let start = "é".repeat(MAX_TEXT - 8);
        let effects = app.input(field, &format!("{start} {PHRASE}"), true);
        // Seven letters of the first word are left, and nothing of the rest.
        let kept = format!("{start} abandon");
        assert_eq!(effects, [Effect::Put(field, kept.clone()), Effect::Hints]);
        assert!(
            app.page().contains(&format!(r#"value="{kept}""#)),
            "{field}"
        );
        assert!(!format!("{:?}{:?}", app.add, app.send).contains("ability"));
        // Before the cut it is found.
        app.input(field, &format!("{PHRASE} {start}"), true);
        assert_eq!(app.secret, Some(field));
    }
    assert_eq!((cut("aé"), cut("")), ("aé", ""));
}

#[test]
fn a_check_needs_its_question_and_names_the_service() {
    let mut app = with(&[
        ("Savings", Chain::Bitcoin, BTC),
        ("Trading", Chain::Solana, SOL),
    ]);
    assert!(app.act("check", "1").is_empty());
    app.act("sheet", "check/1");
    assert!(sheet(&app).contains(
        "Voyager asks blockstream.info for the balance on Bitcoin. They see the public address and your IP address."
    ));
    // The answer belongs to the account in the question.
    assert!(app.act("check", "2").is_empty());
    let effects = press(&mut app, "check", "1");
    assert_eq!(effects[0], Effect::Go(Route::Account(1)));
    let started = jobs(&effects);
    assert_eq!(
        (started.len(), started[0].id, started[0].chain),
        (1, 1, Chain::Bitcoin)
    );
    assert_eq!(started[0].address, BTC);
    assert_eq!(app.sheet, None);

    // Solana's service refuses web pages, and an account that isn't there has nothing to ask about.
    for id in [2, 9] {
        assert!(check(&mut app, id).is_empty());
        assert_eq!(app.sheet, None);
    }
}

#[test]
fn a_check_is_mentioned_only_if_it_takes_a_moment() {
    let mut app = with(&[("Savings", Chain::Bitcoin, BTC)]);
    app.visit(Route::Account(1));
    let started = check(&mut app, 1);
    assert!(!app.busy(1));
    // Pressing the button again changes nothing while an answer is on its way.
    assert!(app.act("sheet", "check/1").is_empty());
    let effects = app.waiting(&started);
    assert!(app.busy(1));
    assert_eq!(effects[1], Effect::Say("Checking Savings".into()));

    let effects = app.answer(&started[0], answer(Chain::Bitcoin, NOW, &["0.5"]));
    assert_eq!(
        effects,
        [
            Effect::Progress,
            Effect::Say("Savings is up to date".into())
        ]
    );
    assert!(!app.busy(1));
    let reading = app.account(1).unwrap().reading.as_ref().unwrap();
    assert_eq!(
        (reading.observed_at, &reading.source),
        (NOW, &Source::Provider("Block 5".into()))
    );
    // The answer was quicker than the notice.
    let started = check(&mut app, 1);
    app.answer(&started[0], answer(Chain::Bitcoin, NOW, &["0.5"]));
    assert!(app.waiting(&started).is_empty() && !app.busy(1));
}

#[test]
fn a_failed_check_is_said_and_keeps_the_last_known_balance() {
    let mut app = with(&[("Savings", Chain::Bitcoin, BTC)]);
    let started = check(&mut app, 1);
    app.answer(&started[0], answer(Chain::Bitcoin, NOW - 60, &["0.5"]));
    let started = check(&mut app, 1);
    let effects = app.answer(&started[0], Err(Reason::Unknown));
    assert_eq!(effects[1], Effect::Say("We couldn’t check Savings".into()));
    assert!(app.account(1).unwrap().failed);
    // It still counts, with its old time.
    let holdings = app.holdings(None);
    assert_eq!(holdings.coins[0].total, "0.5");
    assert_eq!((holdings.counted, holdings.oldest), (1, Some(NOW - 60)));
    // It can be tried again.
    assert_eq!(check(&mut app, 1).len(), 1);
}

#[test]
fn a_failed_check_names_the_reason_only_if_it_is_known() {
    let mut app = with(&[
        ("Savings", Chain::Bitcoin, BTC),
        ("Travel", Chain::Near, "sample.near"),
    ]);
    let said = |app: &mut App<Memory>, id, reason| {
        app.visit(Route::Account(id));
        let started = check(app, id);
        app.answer(&started[0], Err(reason));
        let page = app.page();
        let (_, said) = page.split_once(r#"<p class="note fail">"#).unwrap();
        said.split_once("</p>").unwrap().0.to_owned()
    };
    let plain = "We couldn’t check this account.";
    for (id, reason, more) in [
        (1, Reason::Offline, " This device is offline."),
        (
            1,
            Reason::Busy,
            " blockstream.info gets too many requests right now.",
        ),
        (1, Reason::Slow, " blockstream.info didn’t answer in time."),
        (2, Reason::NoAccount, " NEAR has no account with this name."),
        (1, Reason::Unknown, ""),
    ] {
        assert_eq!(said(&mut app, id, reason), format!("{plain}{more}"));
        assert!(!app.page().contains("No reply"));
    }
    // Only the failure is saved. After a reload nobody knows the reason any more.
    said(&mut app, 1, Reason::Slow);
    let mut later = App::new(Memory::holding(&app.vault.store.print()), NOW);
    later.visit(Route::Account(1));
    assert!(later.page().contains(&format!("{plain}</p>")));
    // The next check may fail for another reason, or in another tab.
    let started = check(&mut app, 1);
    app.answer(&started[0], answer(Chain::Bitcoin, NOW, &["1"]));
    assert!(!app.page().contains(plain));
    app.vault.commit(Change::Fail(1, Some(BTC.into()))).unwrap();
    assert!(app.page().contains(&format!("{plain}</p>")));
}

#[test]
fn leaving_the_page_is_no_failed_check() {
    let accounts = [("Savings", Chain::Bitcoin, BTC)];
    for gone in [false, true] {
        let mut app = with(&accounts);
        assert!(app.stop(gone).is_empty());
        app.visit(Route::Account(1));
        let started = check(&mut app, 1);
        app.waiting(&started);
        // The browser ends the request, and the page may still hear of that.
        assert_eq!(app.stop(gone), [Effect::Refresh]);
        assert!(app.answer(&started[0], Err(Reason::Unknown)).is_empty());
        assert!(!app.account(1).unwrap().failed && !app.busy(1));
        // Whoever stays after all can ask again.
        assert_eq!(check(&mut app, 1).len(), 1);
    }
    // What could not be saved is gone with the page. Before that it waits.
    let disk = Memory::default();
    disk.full.set(true);
    let mut app = open(&disk);
    app.vault.commit(add("One", Chain::Bitcoin, BTC)).unwrap();
    app.stop(false);
    assert_eq!(app.vault.trouble, Some(Trouble::Unsaved));
    app.stop(true);
    assert_eq!(app.vault.trouble, None);
    app.changed_elsewhere(false);
    assert!(app.accounts().is_empty());
    // A browser that keeps nothing at all has nothing to forget either.
    disk.locked.set(true);
    let mut app = open(&disk);
    app.vault.commit(add("One", Chain::Bitcoin, BTC)).unwrap();
    app.stop(true);
    app.changed_elsewhere(false);
    assert_eq!(app.accounts().len(), 1);
}

#[test]
fn an_answer_that_is_not_used_is_mentioned() {
    let disk = Memory::default();
    let mut one = open(&disk);
    one.vault.commit(online(1, true)).unwrap();
    one.vault
        .commit(add("Savings", Chain::Bitcoin, BTC))
        .unwrap();
    let mut two = open(&disk);
    let (first, second) = (check(&mut one, 1), check(&mut two, 1));
    two.answer(&second[0], answer(Chain::Bitcoin, NOW, &["2"]));
    assert_eq!(
        one.answer(&first[0], answer(Chain::Bitcoin, NOW - 1, &["1"])),
        [
            Effect::Progress,
            Effect::Tell("Savings already has a newer balance".into())
        ]
    );
    assert_eq!(amount(&one, 1), "2");
    // The clock was ahead when the first balance came. The next answers count all the same.
    let mut app = with(&[("Savings", Chain::Bitcoin, BTC)]);
    app.now = NOW + 400 * 86_400;
    let started = check(&mut app, 1);
    app.answer(&started[0], answer(Chain::Bitcoin, app.now, &["1"]));
    app.now = NOW;
    let started = check(&mut app, 1);
    let effects = app.answer(&started[0], answer(Chain::Bitcoin, NOW, &["2"]));
    assert_eq!(effects[1], Effect::Say("Savings is up to date".into()));
    assert_eq!(amount(&app, 1), "2");
}

#[test]
fn forgetting_in_another_tab_wins() {
    let disk = Memory::default();
    let (mut one, mut two) = (open(&disk), open(&disk));
    two.vault.commit(add("Stored", Chain::Base, EVM)).unwrap();
    one.changed_elsewhere(false);
    disk.full.set(true);
    one.vault
        .commit(add("Waiting", Chain::Bitcoin, BTC))
        .unwrap();
    disk.full.set(false);
    two.act("sheet", "forget");
    press(&mut two, "forget", "");
    // The word about it comes when the other tab has stored something new already.
    two.vault.commit(add("New", Chain::Base, BASE)).unwrap();
    assert_eq!(one.changed_elsewhere(true), [Effect::Draw]);
    one.act("save", "");
    assert_eq!((names(&one), one.vault.trouble), (vec!["New"], None));
    assert_eq!(open(&disk).accounts().len(), 1);
}

#[test]
fn a_late_answer_reaches_nobody() {
    let accounts = [("Savings", Chain::Bitcoin, BTC), ("Main", Chain::Base, EVM)];
    let late = || answer(Chain::Bitcoin, NOW, &["9"]);

    // The account was removed.
    let mut app = with(&accounts);
    app.visit(Route::Account(1));
    let started = check(&mut app, 1);
    app.act("sheet", "remove");
    press(&mut app, "remove", "");
    assert!(!app.wanted(&started[0]));
    assert!(app.answer(&started[0], late()).is_empty());
    assert_eq!(app.accounts().len(), 1);
    // The same address under a new number is another account.
    paste(&mut app, BTC);
    send(&mut app, "add");
    assert!(app.answer(&started[0], late()).is_empty());
    assert_eq!(app.account(3).unwrap().reading, None);

    // Everything was forgotten, and the numbers start again.
    let mut app = with(&accounts);
    let started = check(&mut app, 1);
    app.act("sheet", "forget");
    press(&mut app, "forget", "");
    paste(&mut app, BTC);
    send(&mut app, "add");
    assert!(app.account(1).is_some());
    assert!(app.answer(&started[0], late()).is_empty());
    assert_eq!(app.account(1).unwrap().reading, None);

    // A newer check took over, because the first one was given up.
    let mut app = with(&accounts);
    let first = check(&mut app, 1);
    app.answer(&first[0], Err(Reason::Unknown));
    let second = check(&mut app, 1);
    assert!(app.answer(&first[0], late()).is_empty());
    assert!(app.wanted(&second[0]));
    app.answer(&second[0], answer(Chain::Bitcoin, NOW, &["1"]));
    assert!(app.answer(&second[0], late()).is_empty());
    assert_eq!(amount(&app, 1), "1");
}

#[test]
fn an_answer_is_newer_than_a_file_opened_during_the_check() {
    let mut app = with(&[("Savings", Chain::Bitcoin, BTC)]);
    let file = snapshot(Chain::Bitcoin, 5, &["3"]);
    let started = check(&mut app, 1);
    app.act("sheet", "file/1");
    app.file(Some(&file));
    press(&mut app, "attach", "1");
    assert_eq!(amount(&app, 1), "3");
    app.answer(&started[0], answer(Chain::Bitcoin, NOW, &["9"]));
    assert_eq!(amount(&app, 1), "9");

    // The answer comes while the file is being looked at. Now the file is the older one.
    let started = check(&mut app, 1);
    app.act("sheet", "file/1");
    app.file(Some(&snapshot(Chain::Bitcoin, NOW, &["3"])));
    app.answer(&started[0], answer(Chain::Bitcoin, NOW + 1, &["10"]));
    press(&mut app, "attach", "1");
    assert_eq!((amount(&app, 1), app.sheet), ("10", Some(Sheet::Older(1))));

    // Somebody who wants the older one all the same gets it, whatever is still on its way.
    let started = check(&mut app, 1);
    app.act("sheet", "file/1");
    app.file(Some(&file));
    press(&mut app, "attach", "1");
    press(&mut app, "replace", "1");
    let late = app.answer(&started[0], answer(Chain::Bitcoin, NOW + 2, &["11"]));
    assert!(late.is_empty());
    assert_eq!(amount(&app, 1), "3");
}

#[test]
fn an_older_file_needs_a_second_yes() {
    let mut app = with(&[
        ("Savings <1>", Chain::Bitcoin, BTC),
        (
            "Other",
            Chain::Bitcoin,
            "1BvBMSEYstWetqTFn5Au4m4GFg7xJaNVN2",
        ),
    ]);
    for (id, live) in [(1, true), (2, false)] {
        if live {
            let started = check(&mut app, id);
            app.answer(
                &started[0],
                answer(Chain::Bitcoin, 1_600_000_000, &["0.0842"]),
            );
        } else {
            app.act("sheet", "file");
            app.file(Some(&snapshot(Chain::Bitcoin, 1_600_000_000, &["0.0842"])));
            press(&mut app, "attach", "2");
        }
        app.visit(Route::Home);
        // Neither the same age nor a newer one is a question.
        app.act("sheet", "file");
        app.file(Some(&snapshot(Chain::Bitcoin, 1_394_614_800, &["0.5"])));
        assert_eq!(app.act("attach", &id.to_string()), [Effect::Draw]);
        assert_eq!(
            (amount(&app, id), app.sheet),
            ("0.0842", Some(Sheet::Older(id)))
        );
        let shown = sheet(&app);
        let name = if live {
            "<b>Savings &#60;1&#62;</b><small>Bitcoin</small><span class=\"mark\">bc1qw508…f3t4</span></div>"
        } else {
            "<b>Other</b><small>Bitcoin</small>"
        };
        let mut at = 0;
        // The newer one is above the older one.
        for words in [
            "This file is older",
            name,
            "<p>13 Sep 2020, 12:26 UTC</p><div>0.0842 BTC</div>",
            "<b>Balance file</b></div><p>12 Mar 2014, 09:00 UTC</p><div>0.5 BTC</div>",
            "Keep newer balance",
            "Use older file",
        ] {
            at += shown[at..]
                .find(words)
                .unwrap_or_else(|| panic!("{words} in {shown}"));
        }
        // Back to what is in the file, which is still open.
        assert_eq!(app.act("preview", ""), [Effect::Draw]);
        assert!(sheet(&app).contains("Bitcoin balance") && sheet(&app).contains("0.5 BTC"));
        assert!(app.act("replace", &id.to_string()).is_empty());
        app.act("attach", &id.to_string());
        assert_eq!(app.act("close", ""), [Effect::Close]);
        assert!(app.act("replace", &id.to_string()).is_empty());
        assert_eq!(amount(&app, id), "0.0842");

        app.act("attach", &id.to_string());
        assert!(app.act("replace", "3").is_empty());
        let effects = press(&mut app, "replace", &id.to_string());
        assert_eq!(effects[0], Effect::Go(Route::Account(id)));
        assert_eq!((amount(&app, id), app.sheet), ("0.5", None));
        for (time, new) in [(1_394_614_800, "0.6"), (1_394_614_801, "0.7")] {
            app.act("sheet", &format!("file/{id}"));
            app.file(Some(&snapshot(Chain::Bitcoin, time, &[new])));
            press(&mut app, "attach", &id.to_string());
            assert_eq!((amount(&app, id), app.sheet), (new, None));
        }
    }
}

#[test]
fn a_file_with_a_date_in_the_future_asks_too() {
    let mut app = with(&[("Savings", Chain::Bitcoin, BTC)]);
    let started = check(&mut app, 1);
    app.answer(&started[0], answer(Chain::Bitcoin, NOW, &["0.0842"]));
    app.act("sheet", "file");
    let time = NOW + 400 * 86_400;
    app.file(Some(&snapshot(Chain::Bitcoin, time, &["0.5"])));
    let words = "Reported 18 Dec 2024, 22:13 UTC. This file isn’t verified. This file’s date is in the future.";
    assert!(sheet(&app).contains(words), "{}", sheet(&app));
    app.act("attach", "1");
    assert_eq!(app.sheet, Some(Sheet::Older(1)));
    for words in [
        "Date in the future</h2>",
        "Keep current balance",
        "Use this file",
        "<p>18 Dec 2024, 22:13 UTC</p><div>0.5 BTC</div>",
    ] {
        assert!(sheet(&app).contains(words), "{words}");
    }
    assert!(!sheet(&app).contains("older") && !sheet(&app).contains("newer"));
    press(&mut app, "replace", "1");
    assert_eq!(amount(&app, 1), "0.5");
    // Such a date is no age, neither here nor in the list.
    assert!(app.page().contains("File dated 18 Dec 2024, 22:13 UTC. This file isn’t verified. This file’s date is in the future."));
    app.visit(Route::Home);
    assert!(app.page().contains("1 of 1 account included</span>"));
    // Nobody can lose a newer balance now. Another date in the future, a real one and an answer need no question.
    for (time, amount) in [(time - 60, "0.6"), (time, "0.8"), (NOW - 60, "0.7")] {
        app.act("sheet", "file/1");
        app.file(Some(&snapshot(Chain::Bitcoin, time, &[amount])));
        press(&mut app, "attach", "1");
        assert_eq!((self::amount(&app, 1), app.sheet), (amount, None));
    }
    app.act("sheet", "file/1");
    app.file(Some(&snapshot(Chain::Bitcoin, time, &["0.5"])));
    press(&mut app, "attach", "1");
    press(&mut app, "replace", "1");
    assert_eq!(amount(&app, 1), "0.5");
    let started = check(&mut app, 1);
    app.answer(&started[0], answer(Chain::Bitcoin, NOW, &["0.9"]));
    assert_eq!((amount(&app, 1), app.sheet), ("0.9", None));
}

#[test]
fn a_balance_that_another_tab_just_saved_is_not_replaced_unseen() {
    let disk = Memory::default();
    let mut one = open(&disk);
    one.vault.commit(online(1, true)).unwrap();
    one.vault
        .commit(add("Savings", Chain::Bitcoin, BTC))
        .unwrap();
    let mut two = open(&disk);
    let read = |app: &mut App<Memory>, time, amount| {
        let started = check(app, 1);
        app.answer(&started[0], answer(Chain::Bitcoin, time, &[amount]));
    };
    read(&mut one, NOW, "1");
    // The second tab hasn't heard of that balance yet, and then not of the next one.
    two.act("sheet", "file");
    two.file(Some(&snapshot(Chain::Bitcoin, 7, &["9"])));
    two.act("attach", "1");
    assert!(sheet(&two).contains("<div>1 BTC</div>"));
    read(&mut one, NOW + 60, "2");
    assert_eq!(two.act("replace", "1"), [Effect::Draw]);
    assert!(sheet(&two).contains("<div>2 BTC</div>"));
    assert_eq!(amount(&two, 1), "2");
    // Once the balance is older than the file, there is nothing left to ask.
    let newer = disk.text();
    *disk.text.borrow_mut() = Some(newer.replace(&(NOW + 60).to_string(), "6"));
    two.changed_elsewhere(false);
    assert_eq!(two.sheet, None);
    *disk.text.borrow_mut() = Some(newer);
    two.changed_elsewhere(false);
    two.act("attach", "1");
    // Gone in the meantime, which the preview of the file says.
    let saved = disk.text();
    one.vault.commit(Change::Remove(1)).unwrap();
    two.act("replace", "1");
    assert_eq!(two.sheet, Some(Sheet::File(None)));
    assert!(sheet(&two).contains("Nothing was saved."));

    *disk.text.borrow_mut() = Some(saved);
    two.changed_elsewhere(false);
    two.act("attach", "1");
    press(&mut two, "replace", "1");
    assert_eq!(amount(&two, 1), "9");
    assert_eq!(open(&disk).vault.store, two.vault.store);
}

#[test]
fn the_question_about_an_older_file_shows_everything_that_was_read() {
    let mut app = with(&[]);
    let file = |time, amounts: &[&str]| snapshot(Chain::Monero, time, amounts);
    app.act("sheet", "file");
    app.file(Some(&file(9, &["2.62", "2.5"])));
    press(&mut app, "attach", "");
    app.act("sheet", "file/1");
    app.file(Some(&file(8, &["2.62", "0.5"])));
    app.act("attach", "1");
    assert!(sheet(&app).contains("<div>2.62 XMR</div><div>2.5 XMR ready to spend</div>"));
    assert!(sheet(&app).contains("<div>2.62 XMR</div><div>0.5 XMR ready to spend</div>"));
    // Hidden amounts stay hidden, the dates don't.
    app.act("hide", "");
    app.act("sheet", "file/1");
    app.file(Some(&file(8, &["2.62", "0.5"])));
    app.act("attach", "1");
    let shown = sheet(&app);
    assert!(shown.contains("1 Jan 1970, 00:00 UTC") && shown.matches("••••").count() == 4);
    assert!(!shown.contains("2.62") && !shown.contains("0.5"));
}

#[test]
fn an_account_that_another_tab_replaced_can_be_checked() {
    let disk = Memory::default();
    let (mut one, mut two) = (open(&disk), open(&disk));
    one.vault.commit(online(1, true)).unwrap();
    one.vault.commit(add("One", Chain::Bitcoin, BTC)).unwrap();
    let started = check(&mut one, 1);
    two.changed_elsewhere(false);
    two.act("sheet", "forget");
    press(&mut two, "forget", "");
    two.vault.commit(online(1, true)).unwrap();
    two.vault.commit(add("Two", Chain::Base, BASE)).unwrap();
    // Number one is somebody else now.
    one.changed_elsewhere(false);
    assert_eq!(one.account(1).unwrap().name, "Two");
    let late = one.answer(&started[0], answer(Chain::Bitcoin, NOW, &["9"]));
    assert!(late.is_empty());
    assert_eq!(one.account(1).unwrap().reading, None);
    assert_eq!(check(&mut one, 1)[0].address, BASE);
}

#[test]
fn another_tab_shows_up_without_disturbing_a_form() {
    let disk = Memory::default();
    let (mut one, mut two) = (open(&disk), open(&disk));
    paste(&mut two, BTC);
    one.vault.commit(add("One", Chain::Base, EVM)).unwrap();
    assert_eq!(two.changed_elsewhere(false), [Effect::Refresh]);
    assert_eq!((two.accounts().len(), two.add.address.as_str()), (1, BTC));
    // What its sheet was about is gone, so it closes.
    press(&mut two, "go", "#/account/1");
    two.act("sheet", "rename");
    assert_eq!(two.sheet, Some(Sheet::Rename));
    one.vault.commit(Change::Remove(1)).unwrap();
    assert_eq!(two.changed_elsewhere(false), [Effect::Refresh]);
    assert_eq!(two.sheet, None);
    assert!(two.page().contains("This account isn’t here"));
}

#[test]
fn check_all_needs_a_second_click_and_names_every_service() {
    let mut app = with(&[
        ("Main", Chain::Ethereum, EVM),
        ("Other", Chain::Ethereum, BASE),
        ("Savings", Chain::Bitcoin, BTC),
        ("Trading", Chain::Solana, SOL),
    ]);
    assert!(app.act("check-all", "").is_empty());
    app.act("sheet", "check-all");
    let question = sheet(&app);
    for words in [
        "<dt>ethereum-rpc.publicnode.com</dt><dd><ul><li><span aria-hidden=\"true\"><b>Other</b></span><span class=\"sr\">Other, Ethereum, 0xde70…fb77</span></li><li><span aria-hidden=\"true\"><b>Main</b></span>",
        "<dt>blockstream.info</dt><dd><ul><li><span aria-hidden=\"true\"><b>Savings</b>",
        "<dt>Not included</dt><dd><ul><li><span aria-hidden=\"true\"><b>Trading</b>",
        "your IP address",
        "belong together",
        "Check 3 accounts",
    ] {
        assert!(question.contains(words), "{words} in {question}");
    }
    assert!(!question.contains("solana.com"));
    let started = jobs(&app.act("check-all", ""));
    let mut ids: Vec<_> = started.iter().map(|job| job.id).collect();
    ids.sort_unstable();
    assert_eq!((ids, app.sheet), (vec![1, 2, 3], None));
    let said = &app.waiting(&started)[1];
    assert_eq!(*said, Effect::Say("Checking 3 accounts".into()));
}

#[test]
fn a_question_needs_its_own_answer() {
    let mut app = with(&[("Main", Chain::Ethereum, EVM)]);
    app.visit(Route::Account(1));
    for act in ["remove", "forget"] {
        assert!(app.act(act, "").is_empty());
    }
    app.act("sheet", "remove");
    assert!(app.act("forget", "").is_empty());
    // Leaving the page or closing the sheet takes the question back.
    app.visit(Route::Home);
    app.visit(Route::Account(1));
    assert!(app.act("remove", "").is_empty());
    app.act("sheet", "remove");
    app.act("close", "");
    assert!(app.act("remove", "").is_empty());
    assert_eq!(app.accounts().len(), 1);

    app.act("sheet", "remove");
    assert_eq!(
        press(&mut app, "remove", ""),
        [Effect::Up(Route::Home), Effect::Say("Main removed".into())]
    );
    assert!(app.accounts().is_empty());
}

#[test]
fn two_words_never_become_one_address() {
    let mut app = with(&[]);
    for pasted in [true, false] {
        app.input("address", "pay alice.near", pasted);
        assert_eq!(
            (app.chosen(), &app.add.address[..]),
            (None, "pay alice.near")
        );
        app.visit(Route::Send);
        app.act("from", "5");
        app.act("max", "");
        app.input("to", "pay alice.near", pasted);
        assert!(app.send.review().is_none() && app.send.to.contains(' '));
        // Spaces around a name and in an address with a checksum are only from copying.
        app.input("to", " alice.near ", pasted);
        assert_eq!(app.send.review().unwrap().to, "alice.near");
        app.input("address", " alice.near ", pasted);
        assert_eq!(app.chosen(), Some(Chain::Near));
        app.act("from", "1");
        app.act("max", "");
        app.input("to", &format!("{} {}", &EVM[..20], &EVM[20..]), pasted);
        assert_eq!(app.send.review().unwrap().to, EVM);
    }
}

#[test]
fn after_removing_an_account_its_neighbour_has_the_focus() {
    for (gone, next) in [(3, 2), (2, 1), (1, 2)] {
        let mut app = with(&[
            ("Main", Chain::Ethereum, EVM),
            ("Savings", Chain::Bitcoin, BTC),
            ("Trading", Chain::Solana, SOL),
        ]);
        app.visit(Route::Account(gone));
        app.act("sheet", "remove");
        let name = app.here().unwrap().name.clone();
        let effects = app.act("remove", "");
        // Only the name and the planet are seen leaving, from where the row was.
        let Effect::Leave(html, at) = &effects[1] else {
            panic!("{effects:?}");
        };
        assert!(html.contains(&name) && html.contains("data-planet"));
        assert!(!html.contains("<button") && !html.contains(EVM));
        assert_eq!(*at as u32, 3 - gone, "{gone}");
        assert_eq!(effects[2], Effect::Focus(row(next)), "{gone}");
    }
}

#[test]
fn forgetting_says_so_only_if_it_worked() {
    let disk = Memory::default();
    let mut app = open(&disk);
    app.vault.commit(add("Main", Chain::Ethereum, EVM)).unwrap();
    app.act("sheet", "forget");
    let effects = app.act("forget", "");
    assert_eq!(effects[1], Effect::Say("Everything is forgotten".into()));
    assert_eq!(*disk.text.borrow(), None);

    // Storage that can be read but not cleared.
    struct Stuck(Memory);
    impl Disk for Stuck {
        fn read(&self) -> Result<Option<String>, crate::store::Blocked> {
            self.0.read()
        }
        fn write(&self, text: &str) -> Result<(), crate::store::Blocked> {
            self.0.write(text)
        }
        fn clear(&self) -> Result<(), crate::store::Blocked> {
            Err(crate::store::Blocked)
        }
    }
    for text in [
        "{",
        &with(&[("Main", Chain::Ethereum, EVM)]).vault.store.print(),
    ] {
        let mut app = App::new(Stuck(Memory::holding(text)), NOW);
        app.act("sheet", "forget");
        assert_eq!(app.act("forget", ""), [Effect::Draw]);
        let words = "didn’t let Voyager remove the saved accounts";
        assert!(app.page().contains(words));
    }
}

#[test]
fn renaming_checks_the_name() {
    let mut app = with(&[("Main", Chain::Ethereum, EVM), ("Other", Chain::Base, EVM)]);
    app.visit(Route::Account(1));
    app.act("sheet", "rename");
    assert_eq!(app.rename.name, "Main");
    for (bad, words) in [
        ("  ", "Enter a name."),
        (&"x".repeat(25)[..], "up to 24 characters"),
    ] {
        app.input("rename", bad, false);
        assert_eq!(app.submit("rename"), [Effect::Hints, focus("rename")]);
        assert!(hint(&app, "rename").contains(words));
    }
    // Characters that nobody can see don't make a name, and don't become part of one.
    app.input("rename", "\u{200b}\u{3164}\u{202e}", false);
    assert_eq!(app.submit("rename"), [Effect::Hints, focus("rename")]);
    assert!(hint(&app, "rename").contains("Enter a name."));
    app.input("rename", "\u{202e} Every  day \u{2069}", false);
    assert_eq!(app.submit("rename")[0], Effect::Draw);
    assert_eq!(app.account(1).unwrap().name, "Every day");
    assert_eq!(app.sheet, None);
    // The form of another account starts with that account's name.
    app.visit(Route::Account(2));
    app.act("sheet", "rename");
    assert_eq!(app.rename.name, "Other");
}

#[test]
fn a_balance_file_becomes_an_account_or_updates_one() {
    let mut app = with(&[("Savings", Chain::Bitcoin, BTC)]);
    app.act("sheet", "file");
    let file = snapshot(Chain::Monero, 1_600_000_000, &["2.62", "2.5"]);
    app.file(Some(&file));
    for words in [
        "This file isn’t verified.",
        "13 Sep 2020, 12:26 UTC",
        "2.62 XMR",
        "2.5 XMR",
    ] {
        assert!(sheet(&app).contains(words), "{words}");
    }
    let effects = press(&mut app, "attach", "");
    assert_eq!(
        effects[..3],
        [Effect::Draw, Effect::Enter(2), Effect::Focus(row(2))]
    );
    let monero = app.account(2).unwrap();
    assert_eq!((monero.name.as_str(), &monero.address), ("Monero", &None));

    app.visit(Route::Account(1));
    app.act("sheet", "file/1");
    app.file(Some(&snapshot(Chain::Bitcoin, 7, &["0.25"])));
    assert!(sheet(&app).contains("Nothing in the file says whose balance it is."));
    assert!(sheet(&app).contains("Use it for Savings"));
    let effects = press(&mut app, "attach", "1");
    assert_eq!(effects[0], Effect::Draw);
    assert_eq!((amount(&app, 1), app.sheet), ("0.25", None));

    app.visit(Route::Home);
    app.act("sheet", "file");
    app.file(Some(&snapshot(Chain::Bitcoin, 8, &["0.5"])));
    let effects = press(&mut app, "attach", "1");
    assert_eq!(effects[0], Effect::Go(Route::Account(1)));
    assert_eq!((amount(&app, 1), app.accounts().len()), ("0.5", 2));
}

/// The button with this name for screen readers. There must be only one.
fn press_named(app: &mut App<Memory>, name: &str) -> Vec<Effect> {
    let html = sheet(app);
    let name = format!(r#" aria-label="{name}""#);
    let mut found = html.split("<button").filter(|tag| tag.contains(&name));
    let button = found.next().unwrap_or_else(|| panic!("{name} in {html}"));
    assert!(found.next().is_none(), "two are called {name}");
    let value = |key: &str| {
        let (_, rest) = button.split_once(&format!(r#"{key}=""#)).unwrap();
        rest.split('"').next().unwrap()
    };
    press(app, value("data-act"), value("data-id"))
}

/// Both accounts are called the same on the same network. Only their addresses differ.
fn twins() -> App<Memory> {
    with(&[
        ("Main", Chain::Ethereum, EVM),
        ("Main", Chain::Ethereum, BASE),
    ])
}

#[test]
fn receive_leads_to_the_chosen_one_of_two_accounts_with_one_name() {
    let mut app = twins();
    for (id, address, preview) in [(1, EVM, "0x5290…9EE7"), (2, BASE, "0xde70…fb77")] {
        app.act("sheet", "receive");
        let row =
            format!(r#"<b>Main</b><small>Ethereum</small><span class="mark">{preview}</span>"#);
        assert_eq!(sheet(&app).matches(&row).count(), 1);
        // The whole address comes before anything can be copied.
        assert!(!sheet(&app).contains(r#"data-act="copy""#));
        let name = format!("Main, Ethereum, {preview}");
        press_named(&mut app, &format!("Show address and QR code for {name}"));
        assert_eq!(app.sheet, Some(Sheet::Code(id)));
        assert!(sheet(&app).contains(&addr(address)));
        assert_eq!(
            press_named(&mut app, &format!("Copy address for {name}")),
            [Effect::Copy(address.into(), COPIED)]
        );
    }
}

#[test]
fn a_balance_file_goes_to_the_chosen_one_of_two_accounts_with_one_name() {
    let mut app = twins();
    let main = "Main, Ethereum, 0x";
    app.act("sheet", "file");
    app.file(Some(&snapshot(Chain::Ethereum, 1_000_000, &["1", "7"])));
    press_named(&mut app, &format!("Use balance file for {main}de70…fb77"));
    assert_eq!(
        (amount(&app, 2), &app.account(1).unwrap().reading),
        ("1", &None)
    );

    // From its own page there is only one to update, and it's named in full all the same.
    app.visit(Route::Account(1));
    app.act("sheet", "file/1");
    app.file(Some(&snapshot(Chain::Ethereum, 1_000_000, &["2", "0"])));
    let words = r#"<b>Main</b><small>Ethereum</small><span class="mark">0x5290…9EE7</span>"#;
    assert!(sheet(&app).contains(words));
    press_named(&mut app, &format!("Use it for {main}5290…9EE7"));
    assert_eq!((amount(&app, 1), amount(&app, 2)), ("2", "1"));

    // An older file says whose balance it would replace.
    app.visit(Route::Home);
    app.act("sheet", "file");
    app.file(Some(&snapshot(Chain::Ethereum, 999_999, &["3", "0"])));
    press_named(&mut app, &format!("Use balance file for {main}5290…9EE7"));
    assert!(sheet(&app).contains(words));
    press_named(&mut app, &format!("Use older file for {main}5290…9EE7"));
    assert_eq!((amount(&app, 1), amount(&app, 2)), ("3", "1"));
}

#[test]
fn two_accounts_without_an_address_have_their_numbers() {
    let mut app = with(&[]);
    for time in [1, 2] {
        app.act("sheet", "file");
        app.file(Some(&snapshot(Chain::Monero, time, &["1", "1"])));
        press(&mut app, "attach", "");
        press(&mut app, "go", &format!("#/account/{time}"));
        press(&mut app, "sheet", "rename");
        app.input("rename", "Main", false);
        send(&mut app, "rename");
        assert!(
            app.page()
                .contains(&format!("No address · Account {time}</span>"))
        );
        app.visit(Route::Home);
    }
    app.act("sheet", "file");
    app.file(Some(&snapshot(Chain::Monero, 3, &["5", "5"])));
    assert!(sheet(&app).contains("New account without an address</button>"));
    press_named(
        &mut app,
        "Use balance file for Main, Monero, No address, Account 2",
    );
    assert_eq!((amount(&app, 1), amount(&app, 2)), ("1", "5"));
}

#[test]
fn a_bad_balance_file_changes_nothing() {
    let mut app = with(&[("Savings", Chain::Bitcoin, BTC)]);
    let before = app.vault.store.clone();
    let good = snapshot(Chain::Bitcoin, 7, &["0.25"]);
    let wrong = [
        String::new(),
        "{}".into(),
        PHRASE.into(),
        good.replace("0.25", "0.250"),
        good.replace("BTC", "ETH"),
        good.replace(r#""version":1"#, r#""version":2"#),
        good.replace(r#""chain""#, r#""address":"x","chain""#),
        format!("{good}{}", " ".repeat(5_000)),
    ];
    for text in wrong.iter().map(|text| Some(text.as_str())).chain([None]) {
        app.act("sheet", "file/1");
        // The error takes the place of a file that was fine.
        app.file(Some(&good));
        assert_eq!(app.file(text), [Effect::Draw]);
        let shown = sheet(&app);
        assert!(
            shown.contains("This isn’t a Voyager balance file. Nothing changed.")
                && !shown.contains("abandon"),
            "{text:?}"
        );
        assert!(app.act("attach", "1").is_empty());
        assert_eq!(app.vault.store, before);
    }
}

#[test]
fn a_file_for_another_network_is_refused_or_kept_apart() {
    let mut app = with(&[("Savings", Chain::Bitcoin, BTC), ("Main", Chain::Base, EVM)]);
    let base = snapshot(Chain::Base, 7, &["1", "2"]);
    app.act("sheet", "file/1");
    app.file(Some(&base));
    let words = "This file is for Base, but Savings is on Bitcoin. Nothing changed.";
    assert!(sheet(&app).contains(words));
    assert!(app.act("attach", "1").is_empty());

    // Without a fixed account only the ones on the same network are offered.
    app.act("sheet", "file");
    app.file(Some(&base));
    let shown = sheet(&app);
    assert!(shown.contains("<b>Main</b>") && !shown.contains("<b>Savings</b>"));
    app.act("attach", "1");
    assert!(sheet(&app).contains("Nothing was saved."));
    assert!(app.accounts().iter().all(|a| a.reading.is_none()));
}

#[test]
fn the_list_can_show_coins_and_one_network() {
    let mut app = with(&[
        ("Main", Chain::Ethereum, EVM),
        ("Spending", Chain::Base, EVM),
        ("Savings", Chain::Bitcoin, BTC),
    ]);
    assert_eq!((app.list, app.network()), (List::Accounts, None));
    assert_eq!(
        app.networks(),
        [Chain::Ethereum, Chain::Base, Chain::Bitcoin]
    );
    for (id, chain, amounts) in [
        (1, Chain::Ethereum, ["1", "5"]),
        (2, Chain::Base, ["2", "0"]),
    ] {
        let started = check(&mut app, id);
        app.answer(&started[0], answer(chain, NOW, &amounts));
    }
    app.act("sheet", "networks");
    app.act("network", "base");
    assert_eq!((names(&app), app.sheet), (vec!["Spending"], None));
    let holdings = app.holdings(app.network());
    let base = holdings
        .coins
        .iter()
        .map(|coin| (coin.symbol, &coin.total[..]));
    assert_eq!(base.collect::<Vec<_>>(), [("ETH", "2")]);
    // The total on top always covers everything.
    assert_eq!(app.holdings(None).coins[0].total, "3");

    app.act("list", "coins");
    assert_eq!(app.act("coin", "ETH"), [Effect::Unfold("ETH".into())]);
    assert!(app.unfolded.contains("ETH"));
    // Opening an account and coming back keeps every choice.
    app.visit(Route::Account(1));
    app.visit(Route::Home);
    assert_eq!((app.list, app.network()), (List::Coins, Some(Chain::Base)));
    assert!(app.unfolded.contains("ETH"));
    app.act("coin", "ETH");
    assert!(app.unfolded.is_empty());

    // A new account is never hidden by an old filter, and the list is whole again after one is gone.
    paste(&mut app, SOL);
    send(&mut app, "add");
    assert_eq!((app.list, app.network()), (List::Accounts, None));
    app.act("network", "base");
    app.act("list", "coins");
    app.visit(Route::Account(4));
    app.act("sheet", "remove");
    press(&mut app, "remove", "");
    assert_eq!((app.list, app.network()), (List::Accounts, None));

    // An empty choice is dropped for good, also if such an account comes back.
    for value in ["dogecoin", "solana"] {
        app.act("network", value);
        assert_eq!(app.network(), None);
    }
    app.act("network", "base");
    app.vault.commit(Change::Remove(2)).unwrap();
    app.changed_elsewhere(false);
    app.vault.commit(add("", Chain::Base, EVM)).unwrap();
    assert_eq!(app.network(), None);
}

#[test]
fn both_wallets_work_alike_and_stay_apart() {
    let mut app = with(&[
        ("Main", Chain::Ethereum, EVM),
        ("Savings", Chain::Bitcoin, BTC),
    ]);
    app.act("network", "bitcoin");
    app.act("list", "coins");
    press(&mut app, "go", "#/sample");
    assert_eq!((app.list, app.network()), (List::Accounts, None));
    assert_eq!((app.accounts().len(), app.networks().len()), (6, 6));
    app.act("network", "near");
    assert_eq!(names(&app), ["Travel fund"]);
    assert_eq!(app.holdings(app.network()).coins[0].total, "48.5");
    press(&mut app, "go", "#/");
    assert_eq!((names(&app).len(), app.network()), (2, None));

    // Switching accounts stays in the same wallet.
    for (page, next) in [
        ("#/account/1", Route::Account(2)),
        ("#/sample/account/1", Route::SampleAccount(2)),
    ] {
        press(&mut app, "go", page);
        app.act("sheet", "accounts");
        assert_eq!(press(&mut app, "pick", "2"), [Effect::Replace(next)]);
        assert_eq!((app.route, app.sheet), (next, None));
    }
    // The sample accounts can't be asked about, removed or renamed.
    for id in ["check/2", "remove", "rename"] {
        app.act("sheet", id);
    }
    app.act("remove", "");
    app.visit(Route::Home);
    assert_eq!(names(&app), ["Savings", "Main"]);
}

#[test]
fn hiding_is_saved_and_the_sample_wallet_hides_on_its_own() {
    let disk = Memory::default();
    let mut app = open(&disk);
    app.vault.commit(add("Main", Chain::Ethereum, EVM)).unwrap();
    app.act("hide", "");
    assert!(app.hidden() && open(&disk).hidden());
    app.visit(Route::Sample);
    assert!(!app.hidden());
    app.act("hide", "");
    // The fee calculator shows amounts, so it asks first.
    app.act("send", "2");
    assert_eq!(app.sheet, Some(Sheet::Reveal(2)));
    app.act("close", "");
    assert!(app.hidden() && app.route == Route::Sample);
    app.act("send", "2");
    assert_eq!(press(&mut app, "send", "2"), [Effect::Go(Route::Send)]);
    assert!(!app.hidden());
    // Showing them there shows nothing in My accounts, on this page or after a reload.
    for route in [Route::Home, Route::Account(1)] {
        app.visit(route);
        assert!(app.hidden() && open(&disk).hidden());
        app.visit(Route::Sample);
        assert!(!app.hidden());
    }
    app.act("hide", "");
    app.visit(Route::Home);
    app.act("hide", "");
    assert!(!app.hidden() && app.sample_hidden);
}

#[test]
fn copying_takes_the_whole_address_of_that_account() {
    let mut app = with(&[("Main", Chain::Ethereum, EVM)]);
    assert_eq!(app.act("copy", "1"), [Effect::Copy(EVM.into(), COPIED)]);
    for id in ["2", "0", "", "main"] {
        assert!(app.act("copy", id).is_empty(), "{id}");
    }
    app.visit(Route::Sample);
    let sample = app.act("copy", "3");
    assert!(matches!(&sample[..], [Effect::Copy(address, _)] if address.starts_with("bc1q")));
    // Monero has no address here.
    assert!(app.act("copy", "6").is_empty());
}

#[test]
fn a_review_without_a_finished_form_leads_to_the_form() {
    let mut app = with(&[]);
    assert_eq!(app.visit(Route::Review), Route::Send);
    app.act("fill", "payee");
    app.act("max", "");
    assert_eq!(app.submit("send"), [Effect::Go(Route::Review)]);
    assert_eq!(app.visit(Route::Review), Route::Review);
    assert_eq!(app.act("done", ""), [Effect::Back(2)]);
}
