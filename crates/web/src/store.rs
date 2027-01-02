//! Wallets and their accounts, saved in this browser. What comes back from storage is checked like a file from a stranger.
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use voyager_core::{Balance, Chain, validate};
use voyager_formats::{Likeness, Snapshot, compare, normalize};

/// The one place for everything, whatever the format. A new format gets a new `VERSION` and keeps this name: one write
/// moves everything over, and an older Voyager finds data it can't read and leaves it alone.
pub const KEY: &str = "voyager-wallet-1";
const VERSION: u8 = 2;
const MAX_BYTES: usize = 256 * 1024;
/// In all wallets together.
pub const MAX_ACCOUNTS: usize = 100;
pub const MAX_WALLETS: usize = 20;
/// What the accounts of a Voyager without wallets are in.
pub const FIRST_WALLET: &str = "My wallet";
pub const MAX_NAME: usize = 24;
const MAX_TIME: u64 = 253_402_300_799;
const MAX_ID: u32 = 1_000_000_000;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Source {
    /// Answered by `Chain::provider()`, with the block or slot it named.
    Provider(String),
    /// A balance file. It reports its own time and nothing proves its origin.
    File,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Reading {
    pub source: Source,
    pub observed_at: u64,
    pub balances: Vec<Balance>,
}

/// Clocks may be a little off. A day is more than that, so such a time says nothing about when a balance was read.
pub fn in_future(time: u64, now: u64) -> bool {
    time > now.saturating_add(86_400)
}

impl Reading {
    /// Whether somebody could lose a newer balance if this one took the place of `old`.
    pub fn doubtful(&self, old: &Self, now: u64) -> bool {
        let earlier = self.observed_at < old.observed_at;
        match (&self.source, &old.source) {
            // The same clock wrote both times. If the old one is still to come, that clock was wrong.
            (Source::Provider(_), Source::Provider(_)) => earlier && old.observed_at <= now,
            // An answer counts more than what a file says about its time.
            (Source::Provider(_), Source::File) => false,
            (Source::File, _) => {
                !in_future(old.observed_at, now) && (earlier || in_future(self.observed_at, now))
            }
        }
    }
}

impl From<Snapshot> for Reading {
    fn from(file: Snapshot) -> Self {
        Self {
            source: Source::File,
            observed_at: file.observed_at,
            balances: file.balances,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Account {
    pub id: u32,
    pub name: String,
    pub chain: Chain,
    /// Missing only for an account that came from a balance file.
    pub address: Option<String>,
    pub reading: Option<Reading>,
    /// The last check failed. `reading` is what was known before.
    pub failed: bool,
}

impl Account {
    /// Whether a public service can be asked about this account from a web page.
    pub fn checkable(&self) -> bool {
        self.address.is_some() && checkable(self.chain)
    }
}

/// Solana's public service refuses requests from web pages. Monero has no public balance.
pub fn checkable(chain: Chain) -> bool {
    !matches!(chain, Chain::Solana | Chain::Monero)
}

/// A named group of accounts. It has no keys.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Wallet {
    /// Never used twice.
    pub id: u32,
    pub name: String,
    /// Whether public services may be asked about its accounts.
    pub online: bool,
    pub accounts: Vec<Account>,
}

impl Wallet {
    /// The network's name, with a number if it is taken.
    pub fn free_name(&self, chain: Chain) -> String {
        let taken = |name: &str| self.accounts.iter().any(|account| account.name == name);
        let mut name = chain.name().to_owned();
        let mut number = 1;
        while taken(&name) {
            number += 1;
            name = format!("{} {number}", chain.name());
        }
        name
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Store {
    pub hidden: bool,
    /// There is always one.
    pub wallets: Vec<Wallet>,
    /// The wallet that was opened last, in any tab.
    pub last: u32,
    /// Numbers are never used twice, so an old link or a late answer can't reach another account.
    next: u32,
    next_wallet: u32,
}

impl Default for Store {
    fn default() -> Self {
        Self {
            hidden: false,
            wallets: vec![Wallet {
                id: 1,
                name: FIRST_WALLET.into(),
                online: false,
                accounts: Vec::new(),
            }],
            last: 1,
            next: 0,
            next_wallet: 1,
        }
    }
}

#[derive(Clone, Debug)]
pub enum Change {
    Add {
        wallet: u32,
        name: String,
        chain: Chain,
        address: Option<String>,
        reading: Option<Reading>,
    },
    Rename(u32, String),
    Remove(u32),
    /// The answer to a check, or a balance file, for the account that has this address.
    Read {
        id: u32,
        address: Option<String>,
        reading: Reading,
        /// When it came, by the clock of this browser.
        now: u64,
        /// The time of the balance that somebody saw and gives up for a doubtful file.
        seen: Option<u64>,
    },
    Fail(u32, Option<String>),
    Hide(bool),
    NewWallet {
        name: String,
        online: bool,
    },
    /// Only what somebody changed, so an old form takes nothing back that another tab did.
    EditWallet {
        id: u32,
        name: Option<String>,
        online: Option<bool>,
    },
    RemoveWallet(u32),
    Open(u32),
}

/// The numbers that changes of this tab got when another tab was quicker. Zero is nothing.
#[derive(Default)]
struct Moved {
    accounts: HashMap<u32, u32>,
    wallets: HashMap<u32, u32>,
}

impl Moved {
    /// Points this change where it was meant to go.
    fn aim(&self, change: &mut Change) {
        let (map, id) = match change {
            Change::Rename(id, _)
            | Change::Remove(id)
            | Change::Read { id, .. }
            | Change::Fail(id, _) => (&self.accounts, id),
            Change::Add { wallet: id, .. }
            | Change::EditWallet { id, .. }
            | Change::RemoveWallet(id)
            | Change::Open(id) => (&self.wallets, id),
            Change::Hide(_) | Change::NewWallet { .. } => return,
        };
        *id = map.get(id).copied().unwrap_or(*id);
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Refused {
    /// The name of the account that already has this address, and of its wallet if that is another one.
    Duplicate(String, Option<String>),
    Full,
    ManyWallets,
    /// The only wallet stays.
    LastWallet,
    BadName,
    BadAddress,
    /// The account or wallet is gone or another one.
    Outdated,
    /// The account has a newer balance.
    Newer,
    /// What is stored can't be read, so nothing may be written over it.
    Unreadable,
}

impl Store {
    pub fn wallet(&self, id: u32) -> Option<&Wallet> {
        self.wallets.iter().find(|wallet| wallet.id == id)
    }

    fn all(&self) -> impl Iterator<Item = (&Wallet, &Account)> {
        let wallets = self.wallets.iter();
        wallets.flat_map(|wallet| wallet.accounts.iter().map(move |account| (wallet, account)))
    }

    /// In whatever wallet it is.
    pub fn account(&self, id: u32) -> Option<&Account> {
        self.home_of(id)?
            .accounts
            .iter()
            .find(|account| account.id == id)
    }

    /// The wallet of this account.
    pub fn home_of(&self, id: u32) -> Option<&Wallet> {
        let mut all = self.all();
        all.find(|(_, account)| account.id == id)
            .map(|(wallet, _)| wallet)
    }

    /// Accounts in all wallets.
    pub fn count(&self) -> usize {
        self.all().count()
    }

    /// The account and its number after the change, or the number of the wallet it was about.
    pub fn apply(&mut self, change: Change) -> Result<u32, Refused> {
        match change {
            Change::Add {
                wallet,
                name,
                chain,
                address,
                reading,
            } => {
                if self.count() >= MAX_ACCOUNTS || self.next >= MAX_ID {
                    return Err(Refused::Full);
                }
                if let Some(address) = &address {
                    if normalize(chain, address).as_ref() != Some(address) {
                        return Err(Refused::BadAddress);
                    }
                    if let Some((home, twin)) = self.holder(chain, address) {
                        let other = (home.id != wallet).then(|| home.name.clone());
                        return Err(Refused::Duplicate(twin.name.clone(), other));
                    }
                } else if reading.is_none() {
                    return Err(Refused::BadAddress);
                }
                let next = self.next + 1;
                let home = self.find_wallet(wallet)?;
                let name = match tidy(&name) {
                    name if name.is_empty() => home.free_name(chain),
                    name if good_name(&name) => name,
                    _ => return Err(Refused::BadName),
                };
                // The newest comes first, where it is seen at once.
                let account = Account {
                    id: next,
                    name,
                    chain,
                    address,
                    reading,
                    failed: false,
                };
                home.accounts.insert(0, account);
                self.next = next;
                Ok(next)
            }
            Change::Rename(id, name) => {
                let name = tidy(&name);
                if !good_name(&name) {
                    return Err(Refused::BadName);
                }
                self.find(id)?.name = name;
                Ok(id)
            }
            Change::Remove(id) => {
                self.find(id)?;
                for wallet in &mut self.wallets {
                    wallet.accounts.retain(|account| account.id != id);
                }
                Ok(id)
            }
            Change::Read {
                id,
                address,
                reading,
                now,
                seen,
            } => {
                let account = self.find(id)?;
                if account.address != address {
                    return Err(Refused::Outdated);
                }
                if let Some(old) = &account.reading
                    && seen != Some(old.observed_at)
                    && reading.doubtful(old, now)
                {
                    return Err(Refused::Newer);
                }
                account.reading = Some(reading);
                account.failed = false;
                Ok(id)
            }
            Change::Fail(id, address) => {
                let account = self.find(id)?;
                if account.address != address {
                    return Err(Refused::Outdated);
                }
                account.failed = true;
                Ok(id)
            }
            Change::Hide(hidden) => {
                self.hidden = hidden;
                Ok(0)
            }
            Change::NewWallet { name, online } => {
                if self.wallets.len() >= MAX_WALLETS || self.next_wallet >= MAX_ID {
                    return Err(Refused::ManyWallets);
                }
                let name = match tidy(&name) {
                    name if name.is_empty() => self.free_wallet_name(),
                    name if good_name(&name) => name,
                    _ => return Err(Refused::BadName),
                };
                self.next_wallet += 1;
                let id = self.next_wallet;
                self.wallets.push(Wallet {
                    id,
                    name,
                    online,
                    accounts: Vec::new(),
                });
                self.last = id;
                Ok(id)
            }
            Change::EditWallet { id, name, online } => {
                let name = name.map(|name| tidy(&name));
                if name.as_ref().is_some_and(|name| !good_name(name)) {
                    return Err(Refused::BadName);
                }
                let wallet = self.find_wallet(id)?;
                wallet.name = name.unwrap_or_else(|| wallet.name.clone());
                wallet.online = online.unwrap_or(wallet.online);
                Ok(id)
            }
            Change::RemoveWallet(id) => {
                self.find_wallet(id)?;
                if self.wallets.len() == 1 {
                    return Err(Refused::LastWallet);
                }
                let at = self.wallets.iter().position(|wallet| wallet.id == id);
                let at = at.ok_or(Refused::Outdated)?;
                self.wallets.remove(at);
                if self.last == id {
                    // The one that takes its place, or the one before.
                    self.last = self.wallets[at.min(self.wallets.len() - 1)].id;
                }
                Ok(id)
            }
            Change::Open(id) => {
                self.find_wallet(id)?;
                self.last = id;
                Ok(id)
            }
        }
    }

    fn find_wallet(&mut self, id: u32) -> Result<&mut Wallet, Refused> {
        let mut wallets = self.wallets.iter_mut();
        wallets
            .find(|wallet| wallet.id == id)
            .ok_or(Refused::Outdated)
    }

    fn find(&mut self, id: u32) -> Result<&mut Account, Refused> {
        let wallets = self.wallets.iter_mut();
        wallets
            .flat_map(|wallet| &mut wallet.accounts)
            .find(|account| account.id == id)
            .ok_or(Refused::Outdated)
    }

    /// Who has this address already, in any wallet. Letter case does not make a second account.
    pub fn holder(&self, chain: Chain, address: &str) -> Option<(&Wallet, &Account)> {
        self.all().find(|(_, account)| {
            account.chain == chain
                && account
                    .address
                    .as_ref()
                    .is_some_and(|known| compare(chain, known, address) == Likeness::Same)
        })
    }

    /// `Wallet 2`, or the next number that is free.
    pub fn free_wallet_name(&self) -> String {
        let taken = |name: &String| self.wallets.iter().any(|wallet| wallet.name == *name);
        let mut names = (2..).map(|number| format!("Wallet {number}"));
        names.find(|name| !taken(name)).unwrap_or_default()
    }

    pub fn print(&self) -> String {
        let account = |account: &Account| SavedAccount {
            id: account.id,
            name: account.name.clone(),
            chain: account.chain.id().into(),
            address: account.address.clone(),
            failed: account.failed,
            reading: account.reading.as_ref().map(|reading| SavedReading {
                source: match &reading.source {
                    Source::Provider(_) => "provider".into(),
                    Source::File => "file".into(),
                },
                height: match &reading.source {
                    Source::Provider(height) => Some(height.clone()),
                    Source::File => None,
                },
                observed_at: reading.observed_at,
                balances: reading
                    .balances
                    .iter()
                    .map(|balance| SavedBalance {
                        symbol: balance.symbol.clone(),
                        amount: balance.amount.clone(),
                    })
                    .collect(),
            }),
        };
        let wallets = self.wallets.iter().map(|wallet| SavedWallet {
            id: wallet.id,
            name: wallet.name.clone(),
            online: wallet.online.into(),
            accounts: wallet.accounts.iter().map(account).collect(),
        });
        let saved = Saved {
            version: VERSION,
            hidden: self.hidden,
            next: self.next,
            next_wallet: self.next_wallet,
            open: self.last,
            wallets: wallets.collect(),
        };
        serde_json::to_string(&saved).unwrap_or_default()
    }

    /// Everything or nothing. A half-read list would be written back with accounts missing.
    pub fn parse(text: &str) -> Option<Self> {
        if text.len() > MAX_BYTES {
            return None;
        }
        // The rest refuses fields it doesn't know, so the version is read first.
        let saved = match serde_json::from_str::<Version>(text).ok()?.version {
            // Accounts from before there were wallets. Every tab reads them the same way, and nothing is written.
            1 => {
                let old: SavedFirst = serde_json::from_str(text).ok()?;
                Saved {
                    version: VERSION,
                    hidden: old.hidden,
                    next: old.next,
                    next_wallet: 1,
                    open: 1,
                    wallets: vec![SavedWallet {
                        id: 1,
                        name: FIRST_WALLET.into(),
                        online: false.into(),
                        accounts: old.accounts,
                    }],
                }
            }
            VERSION => serde_json::from_str(text).ok()?,
            _ => return None,
        };
        if !(1..=MAX_WALLETS).contains(&saved.wallets.len())
            || saved.next > MAX_ID
            || saved.next_wallet > MAX_ID
        {
            return None;
        }
        let mut store = Self {
            hidden: saved.hidden,
            wallets: Vec::new(),
            last: saved.open,
            next: saved.next,
            next_wallet: saved.next_wallet,
        };
        let mut seen = HashSet::new();
        for saved in saved.wallets {
            let named = good_name(&saved.name) && one_line(&saved.name) == saved.name;
            let known = saved.id > 0 && saved.id <= store.next_wallet;
            if !named || !known || store.wallet(saved.id).is_some() {
                return None;
            }
            let name = match tidy(&saved.name) {
                name if name.is_empty() => store.free_wallet_name(),
                name => name,
            };
            store.wallets.push(Wallet {
                id: saved.id,
                name,
                // Missing or anything else is not online.
                online: saved.online == Value::Bool(true),
                accounts: Vec::new(),
            });
            for account in saved.accounts {
                let account = store.check(account)?;
                if !seen.insert(account.id) || seen.len() > MAX_ACCOUNTS {
                    return None;
                }
                store.wallets.last_mut()?.accounts.push(account);
            }
        }
        store.wallet(store.last)?;
        Some(store)
    }

    /// One account of the wallet that is read last.
    fn check(&self, saved: SavedAccount) -> Option<Account> {
        let chain = Chain::parse(&saved.chain)?;
        let fits = match &saved.address {
            Some(address) => {
                normalize(chain, address).as_ref() == Some(address)
                    && self.holder(chain, address).is_none()
            }
            None => saved.reading.is_some(),
        };
        let named = good_name(&saved.name) && one_line(&saved.name) == saved.name;
        if !fits || !named || saved.id == 0 || saved.id > self.next {
            return None;
        }
        let reading = match saved.reading {
            Some(reading) => Some(reading.check(chain)?),
            None => None,
        };
        // Earlier versions kept characters nobody can see. They are no reason to refuse all accounts.
        let name = match tidy(&saved.name) {
            name if name.is_empty() => self.wallets.last()?.free_name(chain),
            name => name,
        };
        Some(Account {
            id: saved.id,
            name,
            chain,
            address: saved.address,
            reading,
            failed: saved.failed,
        })
    }
}

/// One line without double spaces.
fn one_line(name: &str) -> String {
    name.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The same without the characters nobody can see. Some of them turn the writing direction around, and a name made of
/// nothing else would look empty. The ones that hold an emoji together stay.
pub fn tidy(name: &str) -> String {
    let mut seen = String::with_capacity(name.len());
    let mut rest = name.chars().peekable();
    while let Some(letter) = rest.next() {
        let after = seen.chars().next_back().is_some_and(emoji);
        let before = rest.peek().is_some_and(|next| emoji(*next));
        let stays = match letter {
            '\u{200d}' => after && before,
            '\u{fe0f}' => after,
            _ => !unseen(letter),
        };
        if stays {
            seen.push(letter);
        }
    }
    one_line(&seen)
}

/// Parts of a sign that several characters make together, such as a family.
fn emoji(letter: char) -> bool {
    matches!(letter, '\u{fe0f}' | '\u{2190}'..='\u{2bff}' | '\u{1f000}'..='\u{1faff}')
}

/// Control characters, what Unicode calls ignorable, and the two that look like a space but don't count as one.
fn unseen(letter: char) -> bool {
    (letter.is_control() && !letter.is_whitespace())
        || matches!(letter,
            '\u{ad}' | '\u{34f}' | '\u{61c}' | '\u{115f}'..='\u{1160}' | '\u{17b4}'..='\u{17b5}'
            | '\u{180b}'..='\u{180f}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}'
            | '\u{2060}'..='\u{206f}' | '\u{2800}' | '\u{3164}' | '\u{fe00}'..='\u{fe0f}' | '\u{feff}'
            | '\u{ffa0}' | '\u{fff0}'..='\u{fffb}' | '\u{1bca0}'..='\u{1bca3}'
            | '\u{1d173}'..='\u{1d17a}' | '\u{e0000}'..='\u{e0fff}')
}

pub fn good_name(name: &str) -> bool {
    !name.is_empty() && name.chars().count() <= MAX_NAME && !name.chars().any(char::is_control)
}

#[derive(Deserialize)]
struct Version {
    version: u8,
}

/// Version 1, before there were wallets.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedFirst {
    #[serde(rename = "version")]
    _version: u8,
    hidden: bool,
    next: u32,
    accounts: Vec<SavedAccount>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Saved {
    version: u8,
    hidden: bool,
    next: u32,
    next_wallet: u32,
    open: u32,
    wallets: Vec<SavedWallet>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct SavedWallet {
    id: u32,
    name: String,
    /// Only `true` is online. Whatever else is there is no reason to lose the accounts.
    #[serde(default)]
    online: Value,
    accounts: Vec<SavedAccount>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct SavedAccount {
    id: u32,
    name: String,
    chain: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    address: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    reading: Option<SavedReading>,
    failed: bool,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct SavedReading {
    source: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    height: Option<String>,
    observed_at: u64,
    balances: Vec<SavedBalance>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct SavedBalance {
    symbol: String,
    amount: String,
}

impl SavedReading {
    fn check(self, chain: Chain) -> Option<Reading> {
        let source = match (self.source.as_str(), self.height) {
            ("provider", Some(height)) if good_height(&height) => Source::Provider(height),
            ("file", None) => Source::File,
            _ => return None,
        };
        let balances: Vec<_> = self
            .balances
            .into_iter()
            .map(|SavedBalance { symbol, amount }| Balance { symbol, amount })
            .collect();
        validate(chain, &balances).ok()?;
        (1..=MAX_TIME)
            .contains(&self.observed_at)
            .then_some(Reading {
                source,
                observed_at: self.observed_at,
                balances,
            })
    }
}

/// `Block 123` or `Confirmed`.
fn good_height(height: &str) -> bool {
    (1..=100).contains(&height.len())
        && height
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b' ')
}

/// The browser refused. Storage can be switched off, full or missing.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Blocked;

/// The one entry in the browser's storage.
pub trait Disk {
    fn read(&self) -> Result<Option<String>, Blocked>;
    fn write(&self, text: &str) -> Result<(), Blocked>;
    fn clear(&self) -> Result<(), Blocked>;
}

/// What stands between the accounts on screen and the ones in storage.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Trouble {
    /// This browser lets the page keep nothing.
    Blocked,
    /// The last change is on screen, but not in storage.
    Unsaved,
    /// Something is stored that this version can't read. It is never overwritten.
    Unreadable,
}

/// The saved wallets plus the changes the browser would not save, as one tab sees them.
pub struct Vault<D> {
    disk: D,
    pub store: Store,
    pub trouble: Option<Trouble>,
    /// The wallet that is open in this tab. Another tab may have another one.
    pub open: u32,
    /// The wallet that was open is gone. Whatever was on screen for it has to go.
    pub moved_on: bool,
    /// Going online was not saved, so the wallet stayed offline.
    pub held_back: bool,
    /// With the number of the account or wallet each change was about.
    pending: Vec<(Change, u32)>,
    /// Something was stored the last time this tab looked.
    stored: bool,
}

impl<D: Disk> Vault<D> {
    pub fn open(disk: D) -> Self {
        let mut vault = Self {
            disk,
            store: Store::default(),
            trouble: None,
            open: 0,
            moved_on: false,
            held_back: false,
            pending: Vec::new(),
            stored: false,
        };
        vault.reload();
        vault.open = vault.store.last;
        vault.moved_on = false;
        vault
    }

    /// Whether anything was ever chosen or added here, saved or not.
    pub fn started(&self) -> bool {
        self.stored || !self.pending.is_empty()
    }

    /// Reads storage again. Another tab may have changed it.
    pub fn reload(&mut self) {
        if let Ok((store, _)) = self.fresh() {
            self.store = store;
        }
    }

    fn fresh(&mut self) -> Result<(Store, Moved), Refused> {
        let text = self.disk.read();
        if let Ok(text) = &text
            && std::mem::replace(&mut self.stored, text.is_some())
            && text.is_none()
        {
            self.give_up();
            // Even a wallet with the same number is another one now.
            (self.open, self.moved_on) = (0, true);
        }
        let mut store = match text {
            Ok(None) => Store::default(),
            Ok(Some(text)) => match Store::parse(&text) {
                Some(store) => store,
                None => {
                    self.trouble = Some(Trouble::Unreadable);
                    self.store = Store::default();
                    return Err(Refused::Unreadable);
                }
            },
            Err(Blocked) => {
                self.trouble = Some(Trouble::Blocked);
                Store::default()
            }
        };
        if self.trouble == Some(Trouble::Unreadable) {
            self.trouble = None;
        }
        // Another tab may have given the number of an account or wallet that is still waiting here to another one.
        let mut moved = Moved::default();
        for (change, id) in &mut self.pending {
            moved.aim(change);
            let applied = store.apply(change.clone());
            match change {
                Change::Add {
                    wallet,
                    chain,
                    address,
                    ..
                } => {
                    // The same account, added to the same wallet elsewhere, takes the changes that wait for it.
                    let twin = || {
                        let (home, twin) = store.holder(*chain, address.as_deref()?)?;
                        (home.id == *wallet).then_some(twin.id)
                    };
                    let new = applied.ok().or_else(twin).unwrap_or(0);
                    moved.accounts.insert(*id, new);
                    *id = new;
                }
                Change::NewWallet { .. } => {
                    let new = applied.unwrap_or(0);
                    moved.wallets.insert(*id, new);
                    *id = new;
                }
                // What it was about may be gone. Then there is nothing to do.
                _ => {}
            }
        }
        self.open = moved.wallets.get(&self.open).copied().unwrap_or(self.open);
        if store.wallet(self.open).is_none() {
            (self.open, self.moved_on) = (store.last, true);
        }
        Ok((store, moved))
    }

    /// Applies one change to what is stored now, not to what this tab remembers.
    pub fn commit(&mut self, mut change: Change) -> Result<u32, Refused> {
        let (mut store, moved) = self.fresh()?;
        moved.aim(&mut change);
        let result = store.apply(change.clone());
        self.store = store;
        let id = result?;
        self.pending.push((change, id));
        self.save();
        Ok(id)
    }

    /// Tries the changes that were not saved once more.
    pub fn save_again(&mut self) {
        if let Ok((store, _)) = self.fresh() {
            self.store = store;
            if !self.pending.is_empty() {
                self.save();
            }
        }
    }

    /// Everything was forgotten elsewhere, or the page closes. What was never saved is not saved later either.
    pub fn give_up(&mut self) {
        self.pending.clear();
        self.held_back = false;
        if self.trouble == Some(Trouble::Unsaved) {
            self.trouble = None;
        }
    }

    fn save(&mut self) {
        if self.disk.write(&self.store.print()).is_ok() {
            self.pending.clear();
            self.trouble = None;
            self.held_back = false;
            self.stored = true;
        } else if self.trouble != Some(Trouble::Blocked) {
            self.trouble = Some(Trouble::Unsaved);
            self.stay_offline();
        }
    }

    /// A wallet is online only once that is saved. Other tabs and the next visit go by what is stored.
    fn stay_offline(&mut self) {
        for (change, id) in &mut self.pending {
            let asked = match change {
                Change::NewWallet { online, .. } => std::mem::take(online),
                Change::EditWallet { online, .. } if *online == Some(true) => {
                    *online = None;
                    true
                }
                _ => false,
            };
            if asked && let Ok(wallet) = self.store.find_wallet(*id) {
                wallet.online = false;
                self.held_back = true;
            }
        }
    }

    /// Removes everything Voyager stored. False if the browser refused.
    pub fn forget(&mut self) -> bool {
        self.pending.clear();
        self.held_back = false;
        let cleared = self.disk.clear().is_ok();
        if cleared {
            self.trouble = None;
        }
        self.reload();
        (self.open, self.moved_on) = (self.store.last, false);
        cleared
    }
}

#[cfg(test)]
pub(crate) mod tests;
