//! Several wallets: what shows where, and that an offline wallet causes no request.
use super::tests::{check, online, with};
use super::*;
use crate::store::tests::{BASE, BTC, EVM, Memory, add, add_to, balance, reading};
use voyager_live::{History, Kind, Transaction};

const NOW: u64 = 1_700_000_000;

fn open(disk: &Memory) -> App<Memory> {
    App::new(disk.clone(), NOW)
}

fn wallet(name: &str, online: bool) -> Change {
    Change::NewWallet {
        name: name.into(),
        online,
    }
}

/// Goes through page changes like the browser does.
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

fn submit(app: &mut App<Memory>, form: &str) -> Vec<Effect> {
    let effects = app.submit(form);
    follow(app, effects)
}

fn sheet(app: &mut App<Memory>, id: &str) -> String {
    app.act("sheet", id);
    app.panel().map(|panel| panel.html).unwrap_or_default()
}

fn hint(app: &App<Memory>, name: &str) -> String {
    let hints = app.hints().into_iter();
    hints
        .filter(|(other, _)| *other == name)
        .map(|(_, html)| html)
        .collect()
}

fn requests(effects: &[Effect]) -> usize {
    let one = |effect: &Effect| match effect {
        Effect::Check(jobs) => jobs.len(),
        Effect::Load(_) => 1,
        _ => 0,
    };
    effects.iter().map(one).sum()
}

fn answer() -> Result<voyager_live::Reading, Reason> {
    Ok(voyager_live::Reading {
        height: "Confirmed".into(),
        balances: reading(Chain::Bitcoin, NOW, &["9"]).balances,
        observed_at: NOW,
    })
}

fn history() -> History {
    let one = Transaction {
        id: "ab".repeat(32),
        kind: Kind::Received,
        amount: "0.5".into(),
        fee: "0.00001".into(),
        paid: false,
        block: Some((5, NOW)),
    };
    History {
        transactions: vec![one],
        tip: Some(9),
        more: true,
    }
}

fn load(effects: &[Effect]) -> crate::activity::Load {
    let found = effects.iter().find_map(|effect| match effect {
        Effect::Load(load) => Some(load.clone()),
        _ => None,
    });
    found.expect("a request")
}

/// Bitcoin account 1 with a balance, on its own page, in an online wallet that another tab shares.
fn two_tabs() -> (Memory, App<Memory>, App<Memory>) {
    let disk = Memory::default();
    let mut one = open(&disk);
    one.vault.commit(online(1, true)).unwrap();
    one.vault
        .commit(add("Savings", Chain::Bitcoin, BTC))
        .unwrap();
    let known = reading(Chain::Bitcoin, 7, &["1"]);
    one.vault
        .commit(balance(1, Some(BTC.into()), known))
        .unwrap();
    one.visit(Route::Account(1));
    (disk.clone(), one, open(&disk))
}

#[test]
fn the_first_visit_asks_offline_or_online_and_offline_is_chosen() {
    let disk = Memory::default();
    let mut app = open(&disk);
    for route in [Route::Home, Route::Add, Route::Account(1), Route::NewWallet] {
        app.visit(route);
        let page = app.page();
        assert!(page.contains("Set up your wallet"), "{route:?}");
        assert!(page.contains(r#"value="no" checked"#) && !page.contains(r#"value="yes" checked"#));
        assert!(page.contains("Try the sample wallet"));
        assert!(page.contains("Voyager never asks for a recovery phrase or private key."));
        assert!(page.contains("You can change this later"));
    }
    app.visit(Route::Sample);
    assert!(app.page().contains("Made-up money"));
    app.visit(Route::Home);
    assert_eq!(hint(&app, "online"), "");
    // Going online says what leaves the device, and who gets it for which network, before it is saved.
    app.change("online", "yes", true);
    let facts = hint(&app, "online");
    assert!(facts.contains("public address and your IP address"));
    assert!(facts.contains("to read the balance, and for Bitcoin the transactions"));
    for chain in Chain::ALL {
        let named = facts.contains(&format!("<dt>{}</dt>", chain.name()));
        assert_eq!(named, crate::store::checkable(chain), "{chain:?}");
        assert_eq!(
            facts.contains(chain.provider()),
            crate::store::checkable(chain)
        );
    }
    assert_eq!(disk.text.borrow().clone(), None);
    app.change("online", "no", true);
    submit(&mut app, "setup");
    assert!(!app.needs_setup() && !app.online());
    assert!(disk.text().contains(r#""online":false"#));
    assert!(app.page().contains("Add your first account"));

    // Forgetting everything is a new first visit.
    sheet(&mut app, "forget");
    press(&mut app, "forget", "");
    assert!(app.page().contains("Set up your wallet"));

    // Another tab was quicker, and its choice stays.
    let mut other = open(&disk);
    other.change("online", "no", true);
    submit(&mut other, "setup");
    app.change("online", "yes", true);
    submit(&mut app, "setup");
    assert!(!app.online() && disk.text().contains(r#""online":false"#));

    let disk = Memory::default();
    let mut app = open(&disk);
    app.change("online", "yes", true);
    submit(&mut app, "setup");
    assert!(app.online() && open(&disk).online());
}

#[test]
fn a_new_wallet_has_a_name_and_takes_over_the_screen() {
    let mut app = with(&[("Main", Chain::Base, EVM), ("Savings", Chain::Bitcoin, BTC)]);
    app.act("network", "base");
    app.act("list", "coins");
    app.act("coin", "ETH");
    press(&mut app, "go", "#/add");
    app.input("address", "typed", false);
    app.visit(Route::Home);
    assert!(sheet(&mut app, "wallets").contains("2 accounts · Online"));
    press(&mut app, "go", "#/new-wallet");
    assert!(app.page().contains(r#"placeholder="Wallet 2""#));
    app.input("wallet", &"x".repeat(MAX_NAME + 1), false);
    assert_eq!(app.submit("new-wallet"), [Effect::Hints]);
    assert!(hint(&app, "wallet").contains("up to 24 characters"));
    app.input("wallet", "  ", false);
    submit(&mut app, "new-wallet");
    // Offline unless somebody says otherwise.
    let opened = app.opened().unwrap();
    assert_eq!((opened.name.as_str(), opened.online), ("Wallet 2", false));
    assert_eq!((app.route, app.sheet), (Route::Home, None));
    assert_eq!((app.list, app.network()), (List::Accounts, None));
    assert!(app.unfolded.is_empty() && app.add.address.is_empty());
    // A wallet without accounts has the line to switch with.
    let page = app.page();
    assert!(page.contains("Add your first account"));
    assert!(page.contains(r#"aria-label="Wallet 2, Offline, switch wallet""#));

    let list = sheet(&mut app, "wallets");
    assert!(list.contains("0 accounts · Offline") && list.contains("New wallet"));
    press(&mut app, "wallet", "1");
    assert!(app.page().contains("My wallet") && app.sheet.is_none());
    // The wallet that was opened last is open next time.
    assert_eq!(app.vault.store.last, 1);
    for number in 3..=MAX_WALLETS {
        app.vault
            .commit(wallet(&format!("W{number}"), false))
            .unwrap();
    }
    let full = sheet(&mut app, "wallets");
    assert!(full.contains("up to 20 wallets") && !full.contains("#/new-wallet"));
}

#[test]
fn nothing_of_another_wallet_shows_up() {
    let mut app = with(&[
        ("Hidden name", Chain::Ethereum, EVM),
        ("Secret pot", Chain::Bitcoin, BTC),
    ]);
    let held = reading(Chain::Ethereum, 7, &["123.456", "0"]);
    app.vault
        .commit(balance(1, Some(EVM.into()), held))
        .unwrap();
    app.vault.commit(wallet("Other", true)).unwrap();
    app.vault.open = 2;
    app.vault
        .commit(add_to(2, "Here", Chain::Base, BASE))
        .unwrap();
    let mut all = Vec::new();
    for route in [Route::Home, Route::Add, Route::Account(3)] {
        app.visit(route);
        for list in ["coins", "accounts"] {
            app.act("list", list);
            all.push(app.page());
        }
        for id in [
            "accounts",
            "networks",
            "receive",
            "check-all",
            "file",
            "code/1",
            "check/1",
            "code/3",
            "check/3",
        ] {
            all.push(sheet(&mut app, id));
        }
        app.act("sheet", "file");
        app.file(Some(
            r#"{"version":1,"chain":"ethereum","observed_at":5,"balances":[{"symbol":"ETH","amount":"1"},{"symbol":"USDC","amount":"1"}]}"#,
        ));
        all.push(app.panel().unwrap().html);
        app.act("close", "");
    }
    for html in &all {
        for other in ["Hidden name", "Secret pot", "123.456", EVM, BTC, "bc1q"] {
            assert!(!html.contains(other), "{other} in {html}");
        }
    }
    // Balance files only reach the accounts of the open wallet.
    app.visit(Route::Home);
    app.act("sheet", "file");
    app.file(Some(
        r#"{"version":1,"chain":"ethereum","observed_at":9,"balances":[{"symbol":"ETH","amount":"1"},{"symbol":"USDC","amount":"1"}]}"#,
    ));
    app.act("attach", "1");
    assert!(app.file.error.contains("removed or changed"));
    assert_eq!(
        app.saved(1).unwrap().reading.as_ref().unwrap().observed_at,
        7
    );

    // Only the message about a second time names it, with its wallet.
    press(&mut app, "go", "#/add");
    app.input("address", BTC, true);
    app.submit("add");
    let said = "You already added this account as Secret pot in the wallet My wallet.";
    assert_eq!(hint(&app, "error"), crate::text::wrong(said));
    app.input("address", EVM, true);
    let choices = hint(&app, "address");
    assert!(choices.contains("Already added in My wallet"));
}

#[test]
fn an_offline_wallet_has_no_way_to_cause_a_request() {
    let (_, mut app, _) = two_tabs();
    app.vault.commit(online(1, false)).unwrap();
    for route in [Route::Home, Route::Account(1)] {
        app.visit(route);
        let page = app.page();
        assert!(page.contains("This wallet is offline"), "{page}");
        for button in [
            "check/1",
            "check-all",
            r#"data-id="activity""#,
            "Check balance</button>",
        ] {
            assert!(!page.contains(button), "{button} in {page}");
        }
        assert!(page.contains(r#"data-id="wallet""#));
    }
    assert_eq!(app.checkable().count(), 0);
    // Old buttons, and sheets that were open before.
    for (before, act, id) in [
        (None, "sheet", "check/1"),
        (None, "sheet", "check-all"),
        (None, "sheet", "activity"),
        (Some(Sheet::Check(1)), "check", "1"),
        (Some(Sheet::CheckAll), "check-all", ""),
        (Some(Sheet::Activity), "activity", ""),
        (None, "latest", ""),
        (None, "older", ""),
        (None, "reload", ""),
        (None, "go", "#/account/1"),
    ] {
        app.visit(Route::Account(1));
        app.sheet = before;
        let effects = app.act(act, id);
        assert_eq!(requests(&effects), 0, "{act} {id}");
        assert!(app.activities.is_empty());
        assert!(app.panel().is_none() || before.is_none(), "{act} {id}");
    }
    // A link from the time it was online.
    app.visit(Route::Home);
    app.visit(Route::Account(1));
    assert!(app.page().contains("This wallet is offline"));
}

#[test]
fn another_tab_switches_to_offline_before_the_request_goes_out() {
    // This tab has not heard of it in any of these.
    let (_, mut one, mut two) = two_tabs();
    let job = check(&mut one, 1).remove(0);
    assert!(one.wanted(&job));
    two.vault.commit(online(1, false)).unwrap();
    assert!(!one.wanted(&job));

    // The answer is on its way.
    let (disk, mut one, mut two) = two_tabs();
    let job = check(&mut one, 1).remove(0);
    two.vault.commit(online(1, false)).unwrap();
    let before = disk.text();
    assert_eq!(one.answer(&job, answer()), [Effect::Refresh]);
    assert_eq!(disk.text(), before);
    assert!(!one.busy(1) && one.waiting(std::slice::from_ref(&job)).is_empty());
    // The old balance stays with its date.
    let known = one.saved(1).unwrap().reading.as_ref().unwrap();
    assert_eq!(
        (known.observed_at, known.balances[0].amount.as_str()),
        (7, "1")
    );
    // Online again is no reason to take the old answer.
    two.vault.commit(online(1, true)).unwrap();
    assert!(one.answer(&job, answer()).is_empty());
    assert_eq!(disk.text().matches(r#""observed_at":7"#).count(), 1);

    // The question is on screen and somebody says yes.
    let (_, mut one, mut two) = two_tabs();
    assert!(sheet(&mut one, "check/1").contains("blockstream.info"));
    two.vault.commit(online(1, false)).unwrap();
    assert_eq!(requests(&one.act("check", "1")), 0);
    let (_, mut one, mut two) = two_tabs();
    sheet(&mut one, "activity");
    two.vault.commit(online(1, false)).unwrap();
    assert_eq!(requests(&one.act("activity", "")), 0);
    assert!(one.activities.is_empty());

    // Transactions are on screen, and there are older ones.
    let (_, mut one, mut two) = two_tabs();
    sheet(&mut one, "activity");
    let first = load(&one.act("activity", ""));
    one.loaded(&first, Ok(history()));
    two.vault.commit(online(1, false)).unwrap();
    assert_eq!(requests(&one.act("older", "")), 0);
    assert_eq!(requests(&one.act("latest", "")), 0);

    // A page of them is on its way.
    let (_, mut one, mut two) = two_tabs();
    sheet(&mut one, "activity");
    let first = load(&one.act("activity", ""));
    two.vault.commit(online(1, false)).unwrap();
    assert!(!one.wanted(&first.job));
    assert_eq!(one.loaded(&first, Ok(history())), [Effect::Refresh]);
    assert!(one.activities.is_empty());
}

#[test]
fn switching_to_offline_ends_what_is_under_way() {
    for elsewhere in [false, true] {
        let (_, mut one, mut two) = two_tabs();
        sheet(&mut one, "activity");
        let first = load(&one.act("activity", ""));
        one.loaded(&first, Ok(history()));
        press(&mut one, "transaction", &"ab".repeat(32));
        assert!(one.panel().is_some());
        let older = load(&one.act("older", ""));
        let job = check(&mut one, 1).remove(0);
        if elsewhere {
            two.vault.commit(online(1, false)).unwrap();
            one.changed_elsewhere(false);
        } else {
            sheet(&mut one, "wallet");
            one.change("online", "no", true);
            submit(&mut one, "wallet");
        }
        assert!(!one.wanted(&job) && !one.wanted(&older.job), "{elsewhere}");
        assert!(one.activities.is_empty() && one.checks.is_empty());
        assert!(one.panel().is_none() && !one.busy(1));
        assert!(one.answer(&job, answer()).is_empty());
        assert!(one.loaded(&older, Ok(history())).is_empty());
        assert!(one.saved(1).unwrap().reading.is_some() && !one.saved(1).unwrap().failed);
    }
}

#[test]
fn settings_save_only_what_was_changed() {
    let (disk, mut one, mut two) = two_tabs();
    assert!(sheet(&mut one, "wallet").contains(r#"value="yes" checked"#));
    assert!(hint(&one, "online").contains("What leaves your device"));
    // Another tab goes offline while the settings are open here, and this tab only renames.
    two.vault.commit(online(1, false)).unwrap();
    one.input("wallet", "Renamed", false);
    submit(&mut one, "wallet");
    assert!(disk.text().contains(r#""name":"Renamed","online":false"#));

    // Untouched settings follow what is stored.
    sheet(&mut one, "wallet");
    two.vault.commit(online(1, true)).unwrap();
    one.changed_elsewhere(false);
    assert!(one.wallet.online);
    one.input("wallet", "", false);
    assert_eq!(one.submit("wallet"), [Effect::Hints, focus("wallet")]);
    assert!(hint(&one, "wallet").contains("Enter a name."));
}

#[test]
fn removing_a_wallet_asks_and_takes_its_accounts() {
    let mut app = with(&[("Main", Chain::Base, EVM)]);
    let only = sheet(&mut app, "wallet");
    assert!(!only.contains("remove-wallet") && only.contains("Forget everything"));
    app.vault.commit(wallet("Spare", true)).unwrap();
    app.vault.open = 2;
    app.vault
        .commit(add_to(2, "Gone", Chain::Bitcoin, BTC))
        .unwrap();
    app.visit(Route::Home);
    let job = check(&mut app, 2).remove(0);
    app.visit(Route::Home);
    sheet(&mut app, "wallet");
    // Nothing happens without the question.
    assert!(app.act("remove-wallet", "").is_empty());
    let question = sheet(&mut app, "remove-wallet");
    assert!(question.contains("Remove Spare?"));
    assert!(question.contains("its 1 account from Voyager. Your money stays where it is."));
    press(&mut app, "remove-wallet", "");
    assert_eq!(app.opened().unwrap().name, "My wallet");
    assert!(app.saved(2).is_none() && !app.wanted(&job) && app.checks.is_empty());
    assert_eq!(app.vault.store.wallets.len(), 1);
}

#[test]
fn a_link_opens_the_wallet_of_its_account() {
    let mut app = with(&[("Main", Chain::Base, EVM)]);
    app.vault.commit(wallet("Second", false)).unwrap();
    app.vault.open = 2;
    app.vault
        .commit(add_to(2, "Other", Chain::Bitcoin, BTC))
        .unwrap();
    app.visit(Route::Home);
    app.act("network", "bitcoin");
    app.visit(Route::Account(1));
    assert_eq!((app.vault.open, app.vault.store.last), (1, 1));
    assert!(app.page().contains("Main") && app.network().is_none());
    app.visit(Route::Account(2));
    assert_eq!(app.vault.open, 2);
    // An account that is gone opens nothing else.
    app.visit(Route::Account(77));
    assert_eq!(app.vault.open, 2);
}

#[test]
fn each_tab_has_its_own_open_wallet() {
    let disk = Memory::default();
    let mut one = open(&disk);
    one.vault.commit(online(1, true)).unwrap();
    one.vault.commit(wallet("Second", false)).unwrap();
    let mut two = open(&disk);
    assert_eq!(two.vault.open, 2);
    sheet(&mut two, "wallets");
    press(&mut two, "wallet", "1");
    one.changed_elsewhere(false);
    assert_eq!((one.vault.open, two.vault.open), (1, 1));
    sheet(&mut one, "wallets");
    press(&mut one, "wallet", "2");
    two.changed_elsewhere(false);
    assert_eq!((one.vault.open, two.vault.open), (2, 1));
    // A reload keeps the wallet of the tab, if it is still there.
    let mut again = open(&disk);
    again.reopen(1);
    assert_eq!(again.vault.open, 1);
    again.reopen(9);
    assert_eq!(again.vault.open, 1);
}

#[test]
fn a_wallet_that_another_tab_removed_takes_nothing_along() {
    let disk = Memory::default();
    let mut one = open(&disk);
    one.vault.commit(online(1, true)).unwrap();
    one.vault.commit(wallet("Second", false)).unwrap();
    one.vault.open = 2;
    press(&mut one, "go", "#/add");
    one.input("address", BTC, true);
    let mut two = open(&disk);
    two.vault.commit(Change::RemoveWallet(2)).unwrap();
    // The word about it has not come yet. The account must not land in another wallet.
    let effects = submit(&mut one, "add");
    assert_eq!(requests(&effects), 0);
    assert_eq!(open(&disk).vault.store.count(), 0);
    assert_eq!(follow(&mut one, vec![Effect::Draw]), [Effect::Draw]);
    let effects = one.changed_elsewhere(false);
    follow(&mut one, effects);
    assert!(one.add.address.is_empty());
    assert_eq!(one.route, Route::Home);

    // The same with a button, and with the word about it first.
    one.vault.commit(wallet("Third", false)).unwrap();
    one.vault.open = 3;
    one.visit(Route::Home);
    sheet(&mut one, "wallet");
    two.vault.reload();
    two.vault.commit(Change::RemoveWallet(3)).unwrap();
    one.changed_elsewhere(false);
    assert_eq!((one.vault.open, one.sheet), (1, None));
    assert!(one.wallet.name.is_empty());
}

#[test]
fn an_answer_for_another_wallet_is_saved_and_not_said() {
    let (disk, mut app, _) = two_tabs();
    app.vault.commit(wallet("Second", false)).unwrap();
    app.visit(Route::Home);
    let job = check(&mut app, 1).remove(0);
    app.visit(Route::Home);
    sheet(&mut app, "wallets");
    press(&mut app, "wallet", "2");
    assert!(app.waiting(std::slice::from_ref(&job)).is_empty());
    assert_eq!(app.answer(&job, answer()), [Effect::Progress]);
    assert!(disk.text().contains(r#""amount":"9""#));
    assert!(!app.page().contains("Savings"));
}
