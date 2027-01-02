use super::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use voyager_core::demo;

/// Public examples: EIP-55 for both, BIP173.
pub(crate) const EVM: &str = "0x52908400098527886E0F7030069857D2E4169EE7";
pub(crate) const BASE: &str = "0xde709f2102306220921060314715629080e2fb77";
pub(crate) const BTC: &str = "bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4";
pub(crate) const SOL: &str = "So11111111111111111111111111111111111111112";

/// Storage that several tabs share and that can refuse.
#[derive(Clone, Default)]
pub(crate) struct Memory {
    pub text: Rc<RefCell<Option<String>>>,
    pub locked: Rc<Cell<bool>>,
    pub full: Rc<Cell<bool>>,
}

impl Memory {
    pub fn holding(text: &str) -> Self {
        let disk = Self::default();
        *disk.text.borrow_mut() = Some(text.into());
        disk
    }

    pub fn text(&self) -> String {
        self.text.borrow().clone().unwrap_or_default()
    }
}

impl Disk for Memory {
    fn read(&self) -> Result<Option<String>, Blocked> {
        if self.locked.get() {
            return Err(Blocked);
        }
        Ok(self.text.borrow().clone())
    }

    fn write(&self, text: &str) -> Result<(), Blocked> {
        if self.locked.get() || self.full.get() {
            return Err(Blocked);
        }
        *self.text.borrow_mut() = Some(text.into());
        Ok(())
    }

    fn clear(&self) -> Result<(), Blocked> {
        if self.locked.get() {
            return Err(Blocked);
        }
        *self.text.borrow_mut() = None;
        Ok(())
    }
}

pub(crate) fn account(id: u32, name: &str, chain: Chain, address: &str) -> Account {
    Account {
        id,
        name: name.into(),
        chain,
        address: (!address.is_empty()).then(|| address.into()),
        reading: None,
        failed: false,
    }
}

pub(crate) fn failed(account: Account) -> Account {
    Account {
        failed: true,
        ..account
    }
}

/// Amounts in the order the network lists its coins. A second NEAR amount is the locked part.
pub(crate) fn reading(chain: Chain, observed_at: u64, amounts: &[&str]) -> Reading {
    let mut symbols: Vec<_> = demo(chain).into_iter().map(|b| b.symbol).collect();
    symbols.push("NEAR locked".into());
    let balances = symbols
        .into_iter()
        .zip(amounts)
        .map(|(symbol, amount)| Balance {
            symbol,
            amount: (*amount).into(),
        });
    let balances: Vec<_> = balances.collect();
    assert_eq!(validate(chain, &balances), Ok(()));
    Reading {
        source: Source::Provider("Block 1".into()),
        observed_at,
        balances,
    }
}

pub(crate) fn read(account: Account, observed_at: u64, amounts: &[&str]) -> Account {
    Account {
        reading: Some(reading(account.chain, observed_at, amounts)),
        ..account
    }
}

pub(crate) fn add(name: &str, chain: Chain, address: &str) -> Change {
    add_to(1, name, chain, address)
}

pub(crate) fn add_to(wallet: u32, name: &str, chain: Chain, address: &str) -> Change {
    Change::Add {
        wallet,
        name: name.into(),
        chain,
        address: Some(address.into()),
        reading: None,
    }
}

/// This balance comes long after every time in the tests.
pub(crate) fn balance(id: u32, address: Option<String>, reading: Reading) -> Change {
    Change::Read {
        id,
        address,
        reading,
        now: MAX_TIME,
        seen: None,
    }
}

fn file(observed_at: u64, amount: &str) -> Reading {
    Reading {
        source: Source::File,
        ..reading(Chain::Bitcoin, observed_at, &[amount])
    }
}

fn names(store: &Store) -> Vec<&str> {
    store.wallets[0]
        .accounts
        .iter()
        .map(|a| a.name.as_str())
        .collect()
}

/// One account of every kind.
fn full_store() -> Store {
    let mut store = Store::default();
    store
        .apply(add("Main \"<b>\"", Chain::Ethereum, EVM))
        .unwrap();
    store.apply(add("", Chain::Bitcoin, BTC)).unwrap();
    store.apply(add("", Chain::Solana, SOL)).unwrap();
    let monero = Change::Add {
        wallet: 1,
        name: "Cold".into(),
        chain: Chain::Monero,
        address: None,
        reading: Some(Reading {
            source: Source::File,
            ..reading(Chain::Monero, 9, &["2.62", "2.5"])
        }),
    };
    store.apply(monero).unwrap();
    let first = reading(Chain::Ethereum, 7, &["1.245", "0"]);
    store.apply(balance(1, Some(EVM.into()), first)).unwrap();
    store.apply(Change::Fail(2, Some(BTC.into()))).unwrap();
    store.apply(Change::Hide(true)).unwrap();
    store
}

#[test]
fn what_is_saved_comes_back_unchanged() {
    let store = full_store();
    assert_eq!(names(&store), ["Cold", "Solana", "Bitcoin", "Main \"<b>\""]);
    assert_eq!(Store::parse(&store.print()), Some(store));
    let empty = Store::default();
    assert_eq!(Store::parse(&empty.print()), Some(empty));
}

#[test]
fn damaged_data_is_refused_as_a_whole() {
    let good = full_store().print();
    let swap = |from: &str, to: &str| {
        assert!(good.contains(from), "{from}");
        good.replacen(from, to, 1)
    };
    for bad in [
        String::new(),
        "null".into(),
        "[]".into(),
        good[..good.len() - 1].into(),
        format!("{good} "),
        swap(r#""version":2"#, r#""version":3"#),
        swap(r#""version":2"#, r#""version":1"#),
        swap(r#""hidden":true"#, r#""hidden":1"#),
        swap(r#""hidden":true"#, r#""hidden":true,"more":1"#),
        // Numbers that were never given out, are zero or appear twice.
        swap(r#""next":4"#, r#""next":3"#),
        swap(r#""next":4"#, r#""next":4000000000"#),
        swap(r#""id":4,"#, r#""id":0,"#),
        swap(r#""id":4,"#, r#""id":2,"#),
        swap(r#""id":4,"#, r#""id":-1,"#),
        // Names that the forms would refuse.
        swap("Cold", ""),
        swap("Cold", " Cold"),
        swap("Cold", "Co  ld"),
        swap("Cold", "Co\\u0000ld"),
        swap("Cold", &"x".repeat(MAX_NAME + 1)),
        // Addresses that fail their check, belong elsewhere or are there twice.
        swap("bitcoin", "dogecoin"),
        swap("bitcoin", "base"),
        swap(EVM, &EVM.replace("0F70", "0f70")),
        swap(BTC, &BTC.to_uppercase()),
        swap(EVM, "javascript:alert(1)"),
        // Amounts that the shared rules refuse.
        swap("1.245", "1.2450"),
        swap("1.245", "-1"),
        swap("1.245", "<i>"),
        swap(r#""amount":"2.5""#, r#""amount":"2.63""#),
        swap(r#""symbol":"USDC""#, r#""symbol":"USDT""#),
        // Sources that don't exist.
        swap(r#""source":"provider""#, r#""source":"me""#),
        swap(r#""height":"Block 1""#, r#""height":"<img>""#),
        swap(r#""height":"Block 1","#, ""),
        swap(r#""observed_at":7"#, r#""observed_at":0"#),
        swap(r#""observed_at":7"#, r#""observed_at":253402300800"#),
        // An account with neither address nor balance.
        swap(&format!(r#""address":"{BTC}","#), ""),
    ] {
        if bad == format!("{good} ") {
            // Harmless white space, to show that the rest fails for its own reason.
            assert!(Store::parse(&bad).is_some());
            continue;
        }
        assert_eq!(Store::parse(&bad), None, "{bad}");
    }
    let twin =
        format!(r#"{{"id":4,"name":"Twin","chain":"bitcoin","address":"{BTC}","failed":false}},"#);
    let twice = swap(r#""accounts":["#, &format!(r#""accounts":[{twin}"#));
    assert_eq!(Store::parse(&twice), None);
    // Spaces are harmless, so this is only about how much there is.
    let padded = |length: usize| good.clone() + &" ".repeat(length - good.len());
    assert!(Store::parse(&padded(MAX_BYTES)).is_some());
    assert_eq!(Store::parse(&padded(MAX_BYTES + 1)), None);
}

#[test]
fn an_address_is_kept_once_per_network() {
    let mut store = Store::default();
    let id = store.apply(add("Main", Chain::Ethereum, EVM)).unwrap();
    let lower = EVM.to_lowercase();
    for again in [EVM, &lower] {
        let twin = store.apply(add("Other", Chain::Ethereum, again));
        assert_eq!(twin, Err(Refused::Duplicate("Main".into(), None)));
    }
    assert!(store.apply(add("", Chain::Base, EVM)).is_ok());
    assert_eq!(store.wallets[0].accounts.len(), 2);

    // After it is removed it can be added again, under a new number.
    store.apply(Change::Remove(id)).unwrap();
    assert_eq!(store.apply(add("Main", Chain::Ethereum, EVM)), Ok(3));
}

#[test]
fn new_accounts_need_a_good_address_and_name() {
    let mut store = Store::default();
    for (chain, address) in [
        (Chain::Bitcoin, EVM),
        (Chain::Ethereum, "0x1234"),
        (Chain::Bitcoin, "bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t5"),
        (Chain::Near, "<b>.near"),
        (Chain::Ethereum, ""),
    ] {
        assert_eq!(
            store.apply(add("", chain, address)),
            Err(Refused::BadAddress)
        );
    }
    let nothing = Change::Add {
        wallet: 1,
        name: String::new(),
        chain: Chain::Monero,
        address: None,
        reading: None,
    };
    assert_eq!(store.apply(nothing), Err(Refused::BadAddress));
    let long = "x".repeat(MAX_NAME + 1);
    assert_eq!(
        store.apply(add(&long, Chain::Base, EVM)),
        Err(Refused::BadName)
    );
    assert_eq!(
        store.apply(Change::Rename(1, "\u{200b}".into())),
        Err(Refused::BadName)
    );
    assert_eq!(store, Store::default());

    // Letters count, not bytes.
    assert!(
        store
            .apply(add(&"é".repeat(MAX_NAME), Chain::Base, EVM))
            .is_ok()
    );
}

#[test]
fn names_keep_only_what_can_be_seen() {
    let family = "👨\u{200d}👩\u{200d}👧 ❤\u{fe0f}\u{200d}🔥 👩🏽\u{200d}🚀";
    for (typed, name) in [
        ("Main", "Main"),
        (family, family),
        ("Zoë العربية", "Zoë العربية"),
        ("\u{202e}sgnivaS\u{202c}", "sgnivaS"),
        ("\u{2066}Sav\u{200b}ings\u{2069}\u{feff}", "Savings"),
        ("a\u{7}b\u{ad}c \u{200e} d", "abc d"),
        // The joiner of an emoji joins nothing else.
        ("Ma\u{200d}in\u{fe0f}", "Main"),
        ("👧\u{200d}", "👧"),
        ("\u{200d}👧", "👧"),
        (
            "\u{200b}\u{200d}\u{fe0f}\u{2800}\u{3164}\u{2060}\u{e0041}",
            "",
        ),
    ] {
        assert_eq!(tidy(typed), name, "{}", typed.escape_unicode());
        // What an earlier version saved is cleaned too, and doesn't lock anybody out.
        let mut store = Store::default();
        store.apply(add("Name", Chain::Bitcoin, BTC)).unwrap();
        let saved = store.print().replace("Name", typed);
        let shown = if name.is_empty() { "Bitcoin" } else { name };
        if !typed.contains('\u{7}') {
            assert_eq!(names(&Store::parse(&saved).unwrap()), [shown]);
        }
        store.wallets[0].accounts.clear();
        store.apply(add(typed, Chain::Bitcoin, BTC)).unwrap();
        assert_eq!(names(&store), [shown]);
    }
}

#[test]
fn deep_or_incomplete_data_is_refused_too() {
    let good = full_store().print();
    let deep = "[".repeat(100_000);
    let ends = format!("{deep}{}", "]".repeat(100_000));
    let objects = r#"{"a":"#.repeat(30_000);
    let nobody = r#"{"version":1,"hidden":false,"next":1}"#.into();
    let mut bad = vec![deep, ends.clone(), objects, nobody];
    // In the place of every value, and in a field that doesn't exist.
    for (from, to) in [
        (r#""accounts":["#, format!(r#""accounts":[{ends},"#)),
        (r#""accounts":["#, r#""accounts":[null,"#.into()),
        (r#""accounts":["#, r#""accounts":[{},"#.into()),
        (r#""accounts":["#, r#""other":["#.into()),
        (r#""name":"Cold""#, format!(r#""name":{ends}"#)),
        (r#""balances":["#, format!(r#""balances":[{ends},"#)),
        (
            r#""hidden":true"#,
            format!(r#""more":{ends},"hidden":true"#),
        ),
    ] {
        assert!(good.contains(from), "{from}");
        bad.push(good.replacen(from, &to, 1));
    }
    for text in bad {
        assert_eq!(Store::parse(&text), None);
        let vault = Vault::open(Memory::holding(&text));
        assert_eq!(vault.trouble, Some(Trouble::Unreadable));
    }
}

#[test]
fn names_fall_back_to_the_network_and_are_numbered() {
    let mut store = Store::default();
    store
        .apply(add("  My \n main  ", Chain::Ethereum, EVM))
        .unwrap();
    store.apply(add("", Chain::Ethereum, BASE)).unwrap();
    store.apply(add(" ", Chain::Base, EVM)).unwrap();
    store.apply(add("Base 2", Chain::Bitcoin, BTC)).unwrap();
    store.apply(add("", Chain::Base, BASE)).unwrap();
    assert_eq!(
        names(&store),
        ["Base 3", "Base 2", "Base", "Ethereum", "My main"]
    );
}

#[test]
fn renaming_and_removing_touch_one_account() {
    let mut store = full_store();
    assert_eq!(store.apply(Change::Rename(2, " Long  term ".into())), Ok(2));
    assert_eq!(
        names(&store),
        ["Cold", "Solana", "Long term", "Main \"<b>\""]
    );
    for bad in ["", "  ", &"x".repeat(25)] {
        assert_eq!(
            store.apply(Change::Rename(2, bad.into())),
            Err(Refused::BadName)
        );
    }
    assert_eq!(store.apply(Change::Remove(1)), Ok(1));
    for gone in [1, 0, 99] {
        assert_eq!(store.apply(Change::Remove(gone)), Err(Refused::Outdated));
        assert_eq!(
            store.apply(Change::Rename(gone, "x".into())),
            Err(Refused::Outdated)
        );
    }
    assert_eq!(names(&store), ["Cold", "Solana", "Long term"]);
}

#[test]
fn there_is_room_for_a_hundred_accounts() {
    let mut store = Store::default();
    for number in 0..MAX_ACCOUNTS {
        let address = format!("0x{number:040x}");
        store.apply(add("", Chain::Base, &address)).unwrap();
    }
    assert_eq!(
        store.apply(add("", Chain::Bitcoin, BTC)),
        Err(Refused::Full)
    );
    let printed = store.print();
    assert!(printed.len() < MAX_BYTES / 2, "{}", printed.len());
    assert_eq!(Store::parse(&printed), Some(store));
    // One more, in an entry that has no other fault.
    let one = |id| {
        format!(
            r#"{{"id":{id},"name":"One","chain":"base","address":"0x{id:040x}","failed":false}}"#
        )
    };
    let stored = |count: usize| {
        let accounts: Vec<_> = (1..=count).map(one).collect();
        let accounts = accounts.join(",");
        format!(r#"{{"version":1,"hidden":false,"next":{count},"accounts":[{accounts}]}}"#)
    };
    assert!(Store::parse(&stored(MAX_ACCOUNTS)).is_some());
    assert_eq!(Store::parse(&stored(MAX_ACCOUNTS + 1)), None);
}

#[test]
fn a_failed_check_keeps_the_old_balance() {
    let mut store = Store::default();
    store.apply(add("", Chain::Bitcoin, BTC)).unwrap();
    let address = Some(BTC.to_owned());
    let old = reading(Chain::Bitcoin, 50, &["1"]);
    store
        .apply(balance(1, address.clone(), old.clone()))
        .unwrap();
    store.apply(Change::Fail(1, address.clone())).unwrap();
    assert!(store.wallets[0].accounts[0].failed);
    assert_eq!(store.wallets[0].accounts[0].reading, Some(old));

    let new = reading(Chain::Bitcoin, 60, &["2"]);
    store.apply(balance(1, address, new.clone())).unwrap();
    assert!(!store.wallets[0].accounts[0].failed);
    assert_eq!(store.wallets[0].accounts[0].reading, Some(new));
}

#[test]
fn an_older_answer_never_replaces_a_newer_one() {
    let mut store = Store::default();
    store.apply(add("", Chain::Bitcoin, BTC)).unwrap();
    let address = Some(BTC.to_owned());
    let at = |time, amount| balance(1, address.clone(), reading(Chain::Bitcoin, time, &[amount]));
    store.apply(at(60, "2")).unwrap();
    assert_eq!(store.apply(at(59, "1")), Err(Refused::Newer));
    assert_eq!(
        store.wallets[0].accounts[0]
            .reading
            .as_ref()
            .unwrap()
            .observed_at,
        60
    );

    // An older file needs the word of somebody who saw this very balance. A check after it counts again.
    let old = |seen| Change::Read {
        id: 1,
        address: address.clone(),
        reading: file(5, "3"),
        now: 100,
        seen,
    };
    for seen in [None, Some(59)] {
        assert_eq!(store.apply(old(seen)), Err(Refused::Newer));
    }
    store.apply(old(Some(60))).unwrap();
    assert_eq!(
        store.wallets[0].accounts[0]
            .reading
            .as_ref()
            .unwrap()
            .source,
        Source::File
    );
    assert!(store.apply(at(4, "1")).is_ok());

    for change in [
        balance(1, Some(EVM.into()), file(70, "3")),
        balance(1, None, file(70, "3")),
        Change::Fail(1, Some(EVM.into())),
        balance(2, address.clone(), file(70, "3")),
    ] {
        assert_eq!(store.apply(change), Err(Refused::Outdated));
    }
}

/// The clock was once ahead, or a file came from a computer with a wrong one.
#[test]
fn a_time_that_is_still_to_come_counts_for_nothing() {
    const DAY: u64 = 86_400;
    let now = 1_000 * DAY;
    let after = |old: &Reading, new: Reading| {
        let mut store = Store::default();
        store.apply(add("", Chain::Bitcoin, BTC)).unwrap();
        store.wallets[0].accounts[0].reading = Some(old.clone());
        store.apply(Change::Read {
            id: 1,
            address: Some(BTC.into()),
            reading: new,
            now,
            seen: None,
        })
    };
    let live = |time| reading(Chain::Bitcoin, time, &["1"]);
    // Every new answer has the time of now.
    for ahead in [1, 60, DAY, 400 * DAY] {
        assert_eq!(after(&live(now + ahead), live(now)), Ok(1), "{ahead}");
        assert_eq!(after(&file(now + ahead, "2"), live(now)), Ok(1), "{ahead}");
    }
    // Two tabs that asked at nearly the same time are no reason to doubt the clock.
    assert_eq!(after(&live(now), live(now - 1)), Err(Refused::Newer));

    // The clock of another computer may be a little off, so an older file still asks.
    let old = || file(now - DAY, "3");
    for known in [file(now + DAY, "2"), live(now + DAY)] {
        assert_eq!(after(&known, old()), Err(Refused::Newer));
    }
    for known in [file(now + DAY + 1, "2"), live(now + DAY + 1)] {
        assert_eq!(after(&known, old()), Ok(1));
    }
    // A file with such a date is no newer balance either.
    assert_eq!(
        after(&live(now), file(now + DAY + 1, "3")),
        Err(Refused::Newer)
    );
    assert_eq!(after(&live(now), file(now + DAY, "3")), Ok(1));
}

#[test]
fn only_some_networks_answer_web_pages() {
    for chain in Chain::ALL {
        let works = !matches!(chain, Chain::Solana | Chain::Monero);
        assert_eq!(checkable(chain), works);
    }
    assert!(account(1, "", Chain::Base, EVM).checkable());
    assert!(!account(1, "", Chain::Base, "").checkable());
}

#[test]
fn two_tabs_keep_each_others_accounts() {
    let disk = Memory::default();
    let (mut one, mut two) = (Vault::open(disk.clone()), Vault::open(disk.clone()));
    assert_eq!(one.commit(add("One", Chain::Ethereum, EVM)), Ok(1));
    // This tab hasn't heard of the first account yet.
    assert!(two.store.wallets[0].accounts.is_empty());
    assert_eq!(two.commit(add("Two", Chain::Bitcoin, BTC)), Ok(2));
    assert_eq!(names(&two.store), ["Two", "One"]);
    assert_eq!(
        two.commit(add("Again", Chain::Ethereum, EVM)),
        Err(Refused::Duplicate("One".into(), None))
    );

    one.commit(Change::Rename(1, "First".into())).unwrap();
    two.commit(Change::Remove(1)).unwrap();
    assert_eq!(
        one.commit(Change::Rename(1, "Late".into())),
        Err(Refused::Outdated)
    );
    one.reload();
    assert_eq!(names(&one.store), ["Two"]);
    assert_eq!(Store::parse(&disk.text()), Some(two.store));
}

#[test]
fn unreadable_data_is_never_written_over() {
    for text in ["{", r#"{"version":3,"accounts":"new"}"#] {
        let disk = Memory::holding(text);
        let mut vault = Vault::open(disk.clone());
        assert_eq!(vault.trouble, Some(Trouble::Unreadable));
        for change in [
            add("", Chain::Bitcoin, BTC),
            Change::Hide(true),
            Change::Remove(1),
        ] {
            assert_eq!(vault.commit(change), Err(Refused::Unreadable));
        }
        vault.save_again();
        assert_eq!(disk.text(), text);

        // Another tab, or an update, may repair it.
        *disk.text.borrow_mut() = Some(full_store().print());
        vault.reload();
        assert_eq!(
            (vault.trouble, vault.store.wallets[0].accounts.len()),
            (None, 4)
        );

        *disk.text.borrow_mut() = Some(text.into());
        vault.reload();
        assert!(vault.store.wallets[0].accounts.is_empty());
        assert!(vault.forget());
        assert_eq!((vault.trouble, disk.text.borrow().clone()), (None, None));
        assert!(vault.commit(add("", Chain::Bitcoin, BTC)).is_ok());
    }
}

#[test]
fn a_full_storage_is_reported_and_tried_again() {
    let disk = Memory::default();
    let mut vault = Vault::open(disk.clone());
    vault.commit(add("One", Chain::Ethereum, EVM)).unwrap();
    disk.full.set(true);
    assert_eq!(vault.commit(add("Two", Chain::Bitcoin, BTC)), Ok(2));
    vault.commit(Change::Rename(2, "Second".into())).unwrap();
    assert_eq!(vault.trouble, Some(Trouble::Unsaved));
    assert_eq!(names(&vault.store), ["Second", "One"]);
    assert_eq!(names(&Store::parse(&disk.text()).unwrap()), ["One"]);
    vault.reload();
    vault.save_again();
    assert_eq!(vault.trouble, Some(Trouble::Unsaved));

    disk.full.set(false);
    vault.save_again();
    assert_eq!((vault.trouble, vault.pending.len()), (None, 0));
    assert_eq!(
        names(&Store::parse(&disk.text()).unwrap()),
        ["Second", "One"]
    );
}

/// One tab forgets everything while another one waits to save something.
#[test]
fn forgetting_wins_over_a_change_that_waits() {
    let disk = Memory::default();
    let (mut one, mut two) = (Vault::open(disk.clone()), Vault::open(disk.clone()));
    let mut wait = |one: &mut Vault<Memory>| {
        two.commit(add("Stored", Chain::Ethereum, EVM)).unwrap();
        one.reload();
        disk.full.set(true);
        one.commit(add("Waiting", Chain::Bitcoin, BTC)).unwrap();
        assert_eq!(names(&one.store), ["Waiting", "Stored"]);
        disk.full.set(false);
        assert!(two.forget());
    };
    // It finds nothing where something was.
    wait(&mut one);
    one.save_again();
    assert_eq!(
        (one.trouble, one.store.wallets[0].accounts.len()),
        (None, 0)
    );
    assert_eq!(*disk.text.borrow(), None);
    // A new account is a new start.
    wait(&mut one);
    one.commit(add("New", Chain::Base, BASE)).unwrap();
    assert_eq!(names(&Store::parse(&disk.text()).unwrap()), ["New"]);

    // Nothing was ever stored, so nothing was forgotten.
    let disk = Memory::default();
    disk.full.set(true);
    let mut one = Vault::open(disk.clone());
    one.commit(add("Waiting", Chain::Bitcoin, BTC)).unwrap();
    one.reload();
    assert_eq!(names(&one.store), ["Waiting"]);
}

#[test]
fn blocked_storage_still_works_until_the_page_closes() {
    let disk = Memory::default();
    disk.locked.set(true);
    let mut vault = Vault::open(disk.clone());
    assert_eq!(vault.trouble, Some(Trouble::Blocked));
    vault.commit(add("One", Chain::Ethereum, EVM)).unwrap();
    vault.commit(add("Two", Chain::Bitcoin, BTC)).unwrap();
    assert_eq!(names(&vault.store), ["Two", "One"]);
    assert_eq!(vault.trouble, Some(Trouble::Blocked));
    assert!(!vault.forget());
    assert!(vault.store.wallets[0].accounts.is_empty());
}

#[test]
fn a_waiting_change_never_reaches_an_account_from_another_tab() {
    let disk = Memory::default();
    let (mut one, mut two) = (Vault::open(disk.clone()), Vault::open(disk.clone()));
    disk.full.set(true);
    one.commit(add("Mine", Chain::Ethereum, EVM)).unwrap();
    disk.full.set(false);
    // Both tabs call their first account number one.
    assert_eq!(two.commit(add("Theirs", Chain::Bitcoin, BTC)), Ok(1));
    disk.full.set(true);
    one.reload();
    assert_eq!(names(&one.store), ["Mine", "Theirs"]);
    one.commit(Change::Rename(2, "Still mine".into())).unwrap();
    one.commit(add("Third", Chain::Base, BASE)).unwrap();
    two.reload();
    disk.full.set(false);
    two.commit(add("Fourth", Chain::Solana, SOL)).unwrap();
    disk.full.set(true);
    one.reload();
    let id = one.store.wallets[0]
        .accounts
        .iter()
        .find(|a| a.name == "Still mine")
        .unwrap()
        .id;
    one.commit(Change::Remove(id)).unwrap();
    disk.full.set(false);
    one.save_again();
    assert_eq!(
        names(&Store::parse(&disk.text()).unwrap()),
        ["Third", "Fourth", "Theirs"]
    );
}

#[test]
fn a_waiting_account_that_another_tab_added_keeps_its_changes() {
    let disk = Memory::default();
    let (mut one, mut two) = (Vault::open(disk.clone()), Vault::open(disk.clone()));
    two.commit(add("Theirs", Chain::Bitcoin, BTC)).unwrap();
    disk.full.set(true);
    one.commit(add("Mine", Chain::Ethereum, EVM)).unwrap();
    one.commit(Change::Rename(2, "Renamed".into())).unwrap();
    disk.full.set(false);
    two.commit(Change::Remove(1)).unwrap();
    two.commit(add("Same", Chain::Ethereum, EVM)).unwrap();
    one.save_again();
    assert_eq!(names(&Store::parse(&disk.text()).unwrap()), ["Renamed"]);
}

fn new_wallet(name: &str, online: bool) -> Change {
    Change::NewWallet {
        name: name.into(),
        online,
    }
}

fn go_online(id: u32) -> Change {
    Change::EditWallet {
        id,
        name: None,
        online: Some(true),
    }
}

/// The names of the wallets, and of the accounts in each.
fn held(store: &Store) -> Vec<(&str, bool, Vec<&str>)> {
    let wallets = store.wallets.iter();
    wallets
        .map(|wallet| {
            let names = wallet.accounts.iter().map(|a| a.name.as_str()).collect();
            (wallet.name.as_str(), wallet.online, names)
        })
        .collect()
}

fn stored(disk: &Memory) -> Store {
    Store::parse(&disk.text()).unwrap()
}

/// What the version before wallets saved: a checked account that failed since, one never checked, one that only a
/// balance file knows, a locked amount and a number that was given out and removed.
fn first_version() -> String {
    format!(
        r#"{{"version":1,"hidden":true,"next":7,"accounts":[{{"id":6,"name":"Cold","chain":"monero","reading":{{"source":"file","observed_at":9,"balances":[{{"symbol":"XMR total","amount":"2.62"}},{{"symbol":"XMR unlocked","amount":"2.5"}}]}},"failed":false}},{{"id":4,"name":"Travel","chain":"near","address":"sample.near","reading":{{"source":"provider","height":"Block 5","observed_at":11,"balances":[{{"symbol":"NEAR","amount":"48.5"}},{{"symbol":"NEAR locked","amount":"7.25"}}]}},"failed":false}},{{"id":2,"name":"Savings","chain":"bitcoin","address":"{BTC}","reading":{{"source":"provider","height":"Confirmed","observed_at":7,"balances":[{{"symbol":"BTC","amount":"0.5"}}]}},"failed":true}},{{"id":1,"name":"Trading","chain":"solana","address":"{SOL}","failed":false}}]}}"#
    )
}

#[test]
fn accounts_from_before_wallets_end_up_in_one_and_nothing_is_lost() {
    let old = first_version();
    let disk = Memory::holding(&old);
    let (one, mut two) = (Vault::open(disk.clone()), Vault::open(disk.clone()));
    assert_eq!(one.store, two.store);
    assert_eq!((one.open, one.trouble), (1, None));
    // Reading writes nothing.
    assert_eq!(disk.text(), old);
    assert_eq!(
        held(&one.store),
        [(
            "My wallet",
            false,
            vec!["Cold", "Travel", "Savings", "Trading"]
        )]
    );
    assert!(one.store.hidden);
    let accounts = &one.store.wallets[0].accounts;
    let ids: Vec<_> = accounts.iter().map(|a| (a.id, a.failed)).collect();
    assert_eq!(ids, [(6, false), (4, false), (2, true), (1, false)]);
    let times: Vec<_> = accounts
        .iter()
        .map(|a| {
            a.reading
                .as_ref()
                .map(|r| (r.observed_at, r.balances.len()))
        })
        .collect();
    assert_eq!(times, [Some((9, 2)), Some((11, 2)), Some((7, 1)), None]);

    // The first change writes the new format, under the same name, with all of it. The number 7 stays used.
    assert_eq!(two.commit(add("New", Chain::Base, BASE)), Ok(8));
    let saved = stored(&disk);
    assert!(disk.text().starts_with(r#"{"version":2,"#));
    assert_eq!(
        saved.wallets[0].accounts[1..],
        one.store.wallets[0].accounts
    );
    assert!(saved.hidden && !saved.wallets[0].online);
    // The version before wallets can't read that, so it leaves it alone.
    assert!(serde_json::from_str::<SavedFirst>(&disk.text()).is_err());

    // Damage in the old format is still damage.
    for bad in [
        old.replacen(r#""next":7"#, r#""next":5"#, 1),
        old.replacen(r#""id":4"#, r#""id":2"#, 1),
        old.replacen(r#""next":7"#, r#""next":7,"wallets":[]"#, 1),
    ] {
        assert_ne!(bad, old);
        assert_eq!(Store::parse(&bad), None, "{bad}");
    }
}

fn two_wallets() -> Store {
    let mut store = Store::default();
    store.apply(add("One", Chain::Ethereum, EVM)).unwrap();
    store.apply(new_wallet("Second", true)).unwrap();
    store.apply(add_to(2, "Two", Chain::Bitcoin, BTC)).unwrap();
    store
}

#[test]
fn damaged_wallets_are_refused_as_a_whole() {
    let good = two_wallets().print();
    assert_eq!(Store::parse(&good), Some(two_wallets()));
    for (from, to) in [
        (r#""open":2"#, r#""open":3"#),
        (r#""open":2,"#, ""),
        (r#""next_wallet":2"#, r#""next_wallet":1"#),
        (r#""next_wallet":2"#, r#""next_wallet":4000000000"#),
        (r#""id":2,"name":"Second""#, r#""id":1,"name":"Second""#),
        (r#""id":2,"name":"Second""#, r#""id":0,"name":"Second""#),
        (r#""name":"Second""#, r#""name":"""#),
        (r#""name":"Second""#, r#""name":" Second""#),
        (
            r#""name":"Second""#,
            r#""name":"1234567890123456789012345""#,
        ),
        (r#""name":"Second","#, ""),
        (r#""name":"Second""#, r#""name":"Second","more":1"#),
        // One number and one address for two accounts in different wallets.
        (r#""id":2,"name":"Two""#, r#""id":1,"name":"Two""#),
        (
            &format!(r#""chain":"bitcoin","address":"{BTC}""#),
            &format!(r#""chain":"ethereum","address":"{EVM}""#),
        ),
        (r#""wallets":["#, r#""wallets":null,"other":["#),
    ] {
        assert!(good.contains(from), "{from}");
        let bad = good.replacen(from, to, 1);
        assert_eq!(Store::parse(&bad), None, "{bad}");
    }
    let none = r#"{"version":2,"hidden":false,"next":0,"next_wallet":1,"open":1,"wallets":[]}"#;
    assert_eq!(Store::parse(none), None);
}

#[test]
fn a_wallet_is_online_only_if_that_is_what_is_saved() {
    let good = two_wallets().print();
    let online = |text: &str| Store::parse(text).unwrap().wallets[1].online;
    assert!(online(&good));
    let from = r#""online":true,"#;
    assert!(good.contains(from));
    for to in [
        "",
        r#""online":false,"#,
        r#""online":null,"#,
        r#""online":1,"#,
        r#""online":"true","#,
        r#""online":"online","#,
        r#""online":[true],"#,
        r#""online":{"value":true},"#,
    ] {
        assert!(!online(&good.replacen(from, to, 1)), "{to}");
    }
}

#[test]
fn accounts_are_counted_together_and_wallets_are_limited() {
    let mut store = Store::default();
    store.apply(new_wallet("", false)).unwrap();
    for number in 0..MAX_ACCOUNTS {
        let (wallet, address) = (1 + number as u32 % 2, format!("0x{number:040x}"));
        store
            .apply(add_to(wallet, "", Chain::Base, &address))
            .unwrap();
    }
    for wallet in [1, 2] {
        let more = add_to(wallet, "", Chain::Bitcoin, BTC);
        assert_eq!(store.apply(more), Err(Refused::Full));
    }
    for number in 2..MAX_WALLETS {
        assert_eq!(store.apply(new_wallet("", false)), Ok(number as u32 + 1));
    }
    assert_eq!(
        store.apply(new_wallet("", false)),
        Err(Refused::ManyWallets)
    );
    assert_eq!(store.wallets[1].name, "Wallet 2");
    assert_eq!(store.wallets[19].name, "Wallet 20");
    let printed = store.print();
    assert!(printed.len() < MAX_BYTES / 2, "{}", printed.len());
    assert_eq!(Store::parse(&printed), Some(store.clone()));

    // One wallet or one account more, in an entry with no other fault.
    let wallet = r#"{"id":21,"name":"One more","online":false,"accounts":[]}"#;
    let more = printed
        .replacen(r#""next_wallet":20"#, r#""next_wallet":21"#, 1)
        .replacen(r#""wallets":["#, &format!(r#""wallets":[{wallet},"#), 1);
    assert_eq!(Store::parse(&more), None);
    let account = r#"{"id":101,"name":"One","chain":"base","address":"0x00000000000000000000000000000000000000ff","failed":false}"#;
    let more = printed
        .replacen(r#""next":100"#, r#""next":101"#, 1)
        .replacen(
            r#""name":"Wallet 20","online":false,"accounts":["#,
            &format!(r#""name":"Wallet 20","online":false,"accounts":[{account}"#),
            1,
        );
    assert_ne!(more, printed);
    assert_eq!(Store::parse(&more), None);
}

#[test]
fn an_address_is_in_one_wallet_only_and_the_other_one_is_named() {
    let mut store = two_wallets();
    let twin = add_to(2, "", Chain::Ethereum, &EVM.to_lowercase());
    let named = Refused::Duplicate("One".into(), Some("My wallet".into()));
    assert_eq!(store.apply(twin), Err(named));
    let twin = add_to(2, "", Chain::Bitcoin, BTC);
    assert_eq!(
        store.apply(twin),
        Err(Refused::Duplicate("Two".into(), None))
    );
    // On another network it is another account, and default names are counted in each wallet.
    store.apply(add_to(2, "", Chain::Base, EVM)).unwrap();
    store.apply(add_to(1, "", Chain::Base, BASE)).unwrap();
    assert_eq!(store.wallets[0].accounts[0].name, "Base");
}

#[test]
fn a_removed_wallet_takes_its_accounts_and_the_last_one_stays() {
    let mut store = two_wallets();
    store.apply(new_wallet("Third", false)).unwrap();
    store.apply(Change::Open(2)).unwrap();
    assert_eq!(store.apply(Change::RemoveWallet(2)), Ok(2));
    // The one that took its place is open next time.
    assert_eq!(store.last, 3);
    assert_eq!(
        held(&store),
        [("My wallet", false, vec!["One"]), ("Third", false, vec![])]
    );
    assert_eq!(store.apply(Change::RemoveWallet(2)), Err(Refused::Outdated));
    assert_eq!(
        store.apply(add_to(2, "", Chain::Base, BASE)),
        Err(Refused::Outdated)
    );
    store.apply(Change::RemoveWallet(3)).unwrap();
    assert_eq!(
        store.apply(Change::RemoveWallet(1)),
        Err(Refused::LastWallet)
    );
    // Its numbers are not used again.
    assert_eq!(store.apply(new_wallet("", false)), Ok(4));
    assert_eq!(store.apply(add("", Chain::Bitcoin, BTC)), Ok(3));
}

#[test]
fn a_new_wallet_that_waits_never_becomes_the_one_of_another_tab() {
    let disk = Memory::default();
    let (mut one, mut two) = (Vault::open(disk.clone()), Vault::open(disk.clone()));
    disk.full.set(true);
    assert_eq!(one.commit(new_wallet("Mine", false)), Ok(2));
    one.open = 2;
    one.commit(add_to(2, "Account", Chain::Ethereum, EVM))
        .unwrap();
    disk.full.set(false);
    // Both tabs call their new wallet number two.
    assert_eq!(two.commit(new_wallet("Theirs", true)), Ok(2));
    // This tab still means its own wallet with that number.
    disk.full.set(true);
    assert_eq!(one.commit(add_to(2, "Second", Chain::Base, BASE)), Ok(2));
    disk.full.set(false);
    one.save_again();
    assert_eq!(one.open, 3);
    assert!(!one.moved_on);
    assert_eq!(
        held(&stored(&disk)),
        [
            ("My wallet", false, vec![]),
            ("Theirs", true, vec![]),
            ("Mine", false, vec!["Second", "Account"])
        ]
    );
}

#[test]
fn what_waits_for_a_wallet_that_found_no_room_goes_nowhere() {
    let disk = Memory::default();
    let (mut one, mut two) = (Vault::open(disk.clone()), Vault::open(disk.clone()));
    for _ in 2..MAX_WALLETS {
        two.commit(new_wallet("", false)).unwrap();
    }
    one.reload();
    disk.full.set(true);
    one.commit(new_wallet("Mine", false)).unwrap();
    one.open = 20;
    one.commit(add_to(20, "Account", Chain::Ethereum, EVM))
        .unwrap();
    one.commit(Change::Rename(1, "Renamed".into())).unwrap();
    disk.full.set(false);
    // Another tab takes the last place, with the same number, and it is online.
    two.commit(new_wallet("Theirs", true)).unwrap();
    one.save_again();
    assert!(one.moved_on);
    let saved = stored(&disk);
    assert_eq!(saved.count(), 0);
    assert_eq!(saved.wallets.last().unwrap().name, "Theirs");
}

#[test]
fn a_wallet_goes_online_only_once_that_is_saved() {
    let disk = Memory::default();
    let mut one = Vault::open(disk.clone());
    one.commit(add("Main", Chain::Ethereum, EVM)).unwrap();
    disk.full.set(true);
    one.commit(go_online(1)).unwrap();
    one.commit(new_wallet("New", true)).unwrap();
    assert_eq!(one.trouble, Some(Trouble::Unsaved));
    assert!(one.held_back && one.store.wallets.iter().all(|wallet| !wallet.online));
    one.reload();
    assert!(one.store.wallets.iter().all(|wallet| !wallet.online));
    disk.full.set(false);
    one.save_again();
    assert!(!one.held_back);
    assert_eq!(
        held(&stored(&disk)),
        [("My wallet", false, vec!["Main"]), ("New", false, vec![])]
    );
    // Going offline works on screen at once, saved or not.
    one.commit(go_online(1)).unwrap();
    disk.full.set(true);
    let offline = Change::EditWallet {
        id: 1,
        name: None,
        online: Some(false),
    };
    one.commit(offline).unwrap();
    one.reload();
    assert!(!one.store.wallets[0].online);

    // Where nothing can be saved, there is nothing and no other tab to go by.
    let blocked = Memory::default();
    blocked.locked.set(true);
    let mut vault = Vault::open(blocked);
    vault.commit(go_online(1)).unwrap();
    vault.reload();
    assert!(vault.store.wallets[0].online && !vault.held_back);
}
