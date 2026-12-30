//! Accounts saved in this browser. What comes back from storage is checked like a file from a stranger.
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use voyager_core::{Balance, Chain, validate};
use voyager_formats::{Likeness, Snapshot, compare, normalize};

/// A new format gets a new number here and in `Saved::version`.
pub const KEY: &str = "voyager-wallet-1";
const VERSION: u8 = 1;
const MAX_BYTES: usize = 256 * 1024;
pub const MAX_ACCOUNTS: usize = 100;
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

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Store {
    pub hidden: bool,
    pub accounts: Vec<Account>,
    /// Numbers are never used twice, so an old link or a late answer can't reach another account.
    next: u32,
}

#[derive(Clone, Debug)]
pub enum Change {
    Add {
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
}

impl Change {
    /// The number of the account this is about, if it exists already.
    fn account(&mut self) -> Option<&mut u32> {
        match self {
            Self::Rename(id, _) | Self::Remove(id) | Self::Read { id, .. } | Self::Fail(id, _) => {
                Some(id)
            }
            Self::Add { .. } | Self::Hide(_) => None,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Refused {
    /// The name of the account that already has this address.
    Duplicate(String),
    Full,
    BadName,
    BadAddress,
    /// The account is gone or another one.
    Outdated,
    /// The account has a newer balance.
    Newer,
    /// What is stored can't be read, so nothing may be written over it.
    Unreadable,
}

impl Store {
    pub fn account(&self, id: u32) -> Option<&Account> {
        self.accounts.iter().find(|account| account.id == id)
    }

    /// The account and its number after the change.
    pub fn apply(&mut self, change: Change) -> Result<u32, Refused> {
        match change {
            Change::Add {
                name,
                chain,
                address,
                reading,
            } => {
                if self.accounts.len() >= MAX_ACCOUNTS || self.next >= MAX_ID {
                    return Err(Refused::Full);
                }
                if let Some(address) = &address {
                    if normalize(chain, address).as_ref() != Some(address) {
                        return Err(Refused::BadAddress);
                    }
                    if let Some(twin) = self.holder(chain, address) {
                        return Err(Refused::Duplicate(twin.name.clone()));
                    }
                } else if reading.is_none() {
                    return Err(Refused::BadAddress);
                }
                let name = match tidy(&name) {
                    name if name.is_empty() => self.free_name(chain),
                    name if good_name(&name) => name,
                    _ => return Err(Refused::BadName),
                };
                let id = self.next + 1;
                self.next = id;
                // The newest comes first, where it is seen at once.
                let account = Account {
                    id,
                    name,
                    chain,
                    address,
                    reading,
                    failed: false,
                };
                self.accounts.insert(0, account);
                Ok(id)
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
                self.accounts.retain(|account| account.id != id);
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
        }
    }

    fn find(&mut self, id: u32) -> Result<&mut Account, Refused> {
        let mut accounts = self.accounts.iter_mut();
        accounts
            .find(|account| account.id == id)
            .ok_or(Refused::Outdated)
    }

    /// Who has this address already. Letter case does not make a second account.
    pub fn holder(&self, chain: Chain, address: &str) -> Option<&Account> {
        self.accounts.iter().find(|account| {
            account.chain == chain
                && account
                    .address
                    .as_ref()
                    .is_some_and(|known| compare(chain, known, address) == Likeness::Same)
        })
    }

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

    pub fn print(&self) -> String {
        let accounts = self.accounts.iter().map(|account| SavedAccount {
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
        });
        let saved = Saved {
            version: VERSION,
            hidden: self.hidden,
            next: self.next,
            accounts: accounts.collect(),
        };
        serde_json::to_string(&saved).unwrap_or_default()
    }

    /// Everything or nothing. A half-read list would be written back with accounts missing.
    pub fn parse(text: &str) -> Option<Self> {
        if text.len() > MAX_BYTES {
            return None;
        }
        let saved: Saved = serde_json::from_str(text).ok()?;
        if saved.version != VERSION || saved.accounts.len() > MAX_ACCOUNTS || saved.next > MAX_ID {
            return None;
        }
        let mut store = Self {
            hidden: saved.hidden,
            accounts: Vec::new(),
            next: saved.next,
        };
        let mut seen = HashSet::new();
        for saved in saved.accounts {
            let chain = Chain::parse(&saved.chain)?;
            let fits = match &saved.address {
                Some(address) => {
                    normalize(chain, address).as_ref() == Some(address)
                        && store.holder(chain, address).is_none()
                }
                None => saved.reading.is_some(),
            };
            let named = good_name(&saved.name) && one_line(&saved.name) == saved.name;
            if !fits || !named || saved.id == 0 || saved.id > store.next || !seen.insert(saved.id) {
                return None;
            }
            let reading = match saved.reading {
                Some(reading) => Some(reading.check(chain)?),
                None => None,
            };
            // Earlier versions kept characters nobody can see. They are no reason to refuse all accounts.
            let name = match tidy(&saved.name) {
                name if name.is_empty() => store.free_name(chain),
                name => name,
            };
            store.accounts.push(Account {
                id: saved.id,
                name,
                chain,
                address: saved.address,
                reading,
                failed: saved.failed,
            });
        }
        Some(store)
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

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Saved {
    version: u8,
    hidden: bool,
    next: u32,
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

/// The saved accounts plus the changes the browser would not save.
pub struct Vault<D> {
    disk: D,
    pub store: Store,
    pub trouble: Option<Trouble>,
    /// With the number of the account each change was about.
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
            pending: Vec::new(),
            stored: false,
        };
        vault.reload();
        vault
    }

    /// Reads storage again. Another tab may have changed it.
    pub fn reload(&mut self) {
        if let Ok(store) = self.fresh() {
            self.store = store;
        }
    }

    fn fresh(&mut self) -> Result<Store, Refused> {
        let text = self.disk.read();
        if let Ok(text) = &text
            && std::mem::replace(&mut self.stored, text.is_some())
            && text.is_none()
        {
            self.give_up();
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
        // Another tab may have given the number of an account that is still waiting here to another one.
        let mut moved = HashMap::new();
        for (change, id) in &mut self.pending {
            if let Some(aim) = change.account() {
                *aim = moved.get(aim).copied().unwrap_or(*aim);
            }
            let applied = store.apply(change.clone());
            let twin = |chain, address: &str| store.holder(chain, address).map(|twin| twin.id);
            let new = match (&*change, applied) {
                (_, Ok(new)) => Some(new),
                (
                    Change::Add {
                        chain,
                        address: Some(address),
                        ..
                    },
                    _,
                ) => twin(*chain, address),
                // The account was removed elsewhere.
                _ => None,
            };
            if let Some(new) = new {
                moved.insert(*id, new);
                *id = new;
            }
        }
        Ok(store)
    }

    /// Applies one change to what is stored now, not to what this tab remembers.
    pub fn commit(&mut self, change: Change) -> Result<u32, Refused> {
        let mut store = self.fresh()?;
        let result = store.apply(change.clone());
        self.store = store;
        let id = result?;
        self.pending.push((change, id));
        self.save();
        Ok(id)
    }

    /// Tries the changes that were not saved once more.
    pub fn save_again(&mut self) {
        if let Ok(store) = self.fresh() {
            self.store = store;
            if !self.pending.is_empty() {
                self.save();
            }
        }
    }

    /// Everything was forgotten elsewhere, or the page closes. What was never saved is not saved later either.
    pub fn give_up(&mut self) {
        self.pending.clear();
        if self.trouble == Some(Trouble::Unsaved) {
            self.trouble = None;
        }
    }

    fn save(&mut self) {
        if self.disk.write(&self.store.print()).is_ok() {
            self.pending.clear();
            self.trouble = None;
            self.stored = true;
        } else if self.trouble != Some(Trouble::Blocked) {
            self.trouble = Some(Trouble::Unsaved);
        }
    }

    /// Removes everything Voyager stored. False if the browser refused.
    pub fn forget(&mut self) -> bool {
        self.pending.clear();
        let cleared = self.disk.clear().is_ok();
        if cleared {
            self.trouble = None;
        }
        self.reload();
        cleared
    }
}

#[cfg(test)]
pub(crate) mod tests;
