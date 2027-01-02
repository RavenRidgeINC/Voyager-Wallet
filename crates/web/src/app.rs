//! What the page knows and how it reacts. Every event returns the steps the browser takes next.
use std::collections::{BTreeMap, BTreeSet};
use voyager_core::Chain;
use voyager_formats::{Inspection, Snapshot, inspect, normalize, read_snapshot};

use crate::activity::{Activity, Load};
use crate::holdings::Holdings;
use crate::identity::{Identity, identities};
use crate::pages::sign;
use crate::reason::Reason;
use crate::route::Route;
use crate::sample::{self, SendForm};
use crate::store::{
    Account, Change, Disk, MAX_ACCOUNTS, MAX_NAME, MAX_WALLETS, Reading, Refused, Source, Store,
    Trouble, Vault, Wallet, good_name, tidy,
};
use crate::text::esc;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Effect {
    Go(Route),
    /// Takes the place of the page before it, so Back does not return there.
    Replace(Route),
    /// Returns to the page this one was opened from.
    Up(Route),
    /// This many steps back in the browser's history.
    Back(u32),
    /// Draw the page and its sheet again, because of something the person did.
    Draw,
    /// The same, and the line under the name of the list moves to the other one.
    List,
    /// The sheet leaves without an answer.
    Close,
    /// This new account gets its row.
    Enter(u32),
    /// What is left of a removed account, and the place its row had.
    Leave(String, usize),
    /// Something changed in the background. A form stays as it is.
    Refresh,
    /// A request takes a while or is over. The page of its account may still be moving.
    Progress,
    /// The same. If the focus is on the first of these, it goes on to the second.
    Onward(&'static str, String),
    /// Update only the texts around the fields of a form.
    Hints,
    /// Opens or closes the accounts that hold this coin.
    Unfold(String),
    Put(&'static str, String),
    /// The field loses the focus, so the next keys go nowhere.
    Shut(&'static str),
    Focus(String),
    Say(String),
    /// The same in a few words on screen, for something that leaves no other trace.
    Tell(String),
    Check(Vec<Job>),
    Load(Load),
    /// This text, and what to say if it worked and if it didn't.
    Copy(String, [&'static str; 2]),
    PickFile,
}

/// One account to ask about, because of one click.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Job {
    pub run: u64,
    pub id: u32,
    pub chain: Chain,
    pub address: String,
}

/// What lies above the page until it is answered or closed.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Sheet {
    /// The accounts to switch to.
    Accounts,
    Networks,
    Receive,
    /// The QR code of an account.
    Code(u32),
    Check(u32),
    CheckAll,
    /// A balance file, for one account or on its own.
    File(Option<u32>),
    /// The file is older than the balance of this account, or dated in the future.
    Older(u32),
    Rename,
    Remove,
    /// Whether to ask for the transactions of the account on this page.
    Activity,
    /// One of them. The account's `Activity` knows which.
    Transaction,
    Forget,
    /// The fee calculator needs the amounts that are hidden now.
    Reveal(u32),
    From,
    Coin,
    /// The wallets to switch to.
    Wallets,
    /// The settings of the wallet that is open.
    Wallet,
    RemoveWallet,
}

impl Sheet {
    pub fn parse(id: &str) -> Option<Self> {
        let (name, number) = match id.split_once('/') {
            Some((name, number)) => (name, Some(number.parse().ok()?)),
            None => (id, None),
        };
        Some(match (name, number) {
            ("accounts", None) => Self::Accounts,
            ("networks", None) => Self::Networks,
            ("receive", None) => Self::Receive,
            ("code", Some(id)) => Self::Code(id),
            ("check", Some(id)) => Self::Check(id),
            ("check-all", None) => Self::CheckAll,
            ("file", id) => Self::File(id),
            ("rename", None) => Self::Rename,
            ("remove", None) => Self::Remove,
            ("activity", None) => Self::Activity,
            ("forget", None) => Self::Forget,
            ("from", None) => Self::From,
            ("coin", None) => Self::Coin,
            ("wallets", None) => Self::Wallets,
            ("wallet", None) => Self::Wallet,
            ("remove-wallet", None) => Self::RemoveWallet,
            _ => return None,
        })
    }
}

/// What the list on the home page shows.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum List {
    #[default]
    Accounts,
    /// The coins, with the accounts that hold each.
    Coins,
}

#[derive(Clone, Debug, Default)]
pub struct AddForm {
    pub address: String,
    pub picked: Option<Chain>,
    pub name: String,
    /// Finished typing, so mistakes may be named.
    pub tried: bool,
    pub error: String,
}

impl AddForm {
    pub fn found(&self) -> Inspection {
        inspect(&self.address)
    }

    /// The address as it is saved for this network.
    fn saved_as(&self, chain: Chain) -> Option<String> {
        normalize(chain, &compact(chain, &self.address))
    }
}

#[derive(Clone, Debug, Default)]
pub struct FileForm {
    /// Opened from this account.
    pub origin: Option<u32>,
    pub snapshot: Option<Snapshot>,
    pub error: String,
}

#[derive(Clone, Debug, Default)]
pub struct NameForm {
    pub name: String,
    pub error: String,
}

/// The form for a new wallet, for the first one and for the settings of one.
#[derive(Clone, Debug, Default)]
pub struct WalletForm {
    /// The wallet these settings are of.
    pub id: u32,
    pub name: String,
    pub online: bool,
    pub error: String,
    /// Name and choice when the settings were opened. Only what differs is saved.
    was: (String, bool),
}

pub struct App<D> {
    pub vault: Vault<D>,
    /// The made-up accounts, in the same form as the real ones.
    sample: Vec<Account>,
    pub route: Route,
    /// Unix seconds, set by the browser before every event.
    pub now: u64,
    pub sheet: Option<Sheet>,
    pub add: AddForm,
    pub file: FileForm,
    pub rename: NameForm,
    pub wallet: WalletForm,
    pub send: SendForm,
    pub list: List,
    /// Coins that show who holds them.
    pub unfolded: BTreeSet<String>,
    /// Read it through `network`, which knows if the list still has such an account.
    filter: Option<Chain>,
    /// The sample wallet hides its amounts on its own and forgets it on reload.
    pub sample_hidden: bool,
    /// The field that just held a recovery phrase or private key.
    pub secret: Option<&'static str>,
    pub alert: &'static str,
    /// Checks on their way, and whether they take long enough to be mentioned.
    checks: BTreeMap<u32, (Job, bool)>,
    /// Why the last check of an account failed, if it was in this tab.
    reasons: BTreeMap<u32, Reason>,
    /// The transactions of each account that somebody asked for. They are only here.
    pub(crate) activities: BTreeMap<u32, Activity>,
    /// Counts the jobs, so that an answer belongs to one of them.
    pub(crate) runs: u64,
}

const FIELDS: [&str; 6] = ["address", "name", "rename", "to", "amount", "wallet"];

/// More than any field needs.
const MAX_TEXT: usize = 1_000;

/// The start of a text. Whatever is cut off is gone, so everything that stays has been checked.
pub fn cut(text: &str) -> &str {
    let end = text.char_indices().nth(MAX_TEXT);
    &text[..end.map_or(text.len(), |(end, _)| end)]
}

/// An address the way it is compared and saved. A field keeps the spaces it was typed or copied with, because words are
/// what gives a phrase away. NEAR names have no checksum, so two words must not become one name.
pub fn compact(chain: Chain, text: &str) -> String {
    if chain == Chain::Near {
        text.trim().to_owned()
    } else {
        text.split_whitespace().collect()
    }
}

impl<D: Disk> App<D> {
    pub fn new(disk: D, now: u64) -> Self {
        Self {
            vault: Vault::open(disk),
            sample: sample::accounts(),
            route: Route::Home,
            now,
            sheet: None,
            add: AddForm::default(),
            file: FileForm::default(),
            rename: NameForm::default(),
            wallet: WalletForm::default(),
            send: SendForm::default(),
            list: List::default(),
            unfolded: BTreeSet::new(),
            filter: None,
            sample_hidden: false,
            secret: None,
            alert: "",
            checks: BTreeMap::new(),
            reasons: BTreeMap::new(),
            activities: BTreeMap::new(),
            runs: 0,
        }
    }

    /// The accounts of the wallet on screen.
    pub fn accounts(&self) -> &[Account] {
        if self.route.sample() {
            &self.sample
        } else {
            self.opened().map_or(&[], |wallet| &wallet.accounts)
        }
    }

    /// The wallet that is open in this tab, whatever is on screen.
    pub fn opened(&self) -> Option<&Wallet> {
        self.vault.store.wallet(self.vault.open)
    }

    /// Whether public services may be asked about the wallet on screen.
    pub fn online(&self) -> bool {
        !self.route.sample() && self.opened().is_some_and(|wallet| wallet.online)
    }

    /// Whether nothing was ever chosen or added here, so the first wallet has to be set up.
    pub fn needs_setup(&self) -> bool {
        !self.route.sample()
            && !self.vault.started()
            && self.vault.trouble != Some(Trouble::Unreadable)
    }

    /// Whether this account is in the wallet that is open. Nothing is said about others.
    pub(crate) fn here_in_wallet(&self, id: u32) -> bool {
        let home = self.vault.store.home_of(id);
        home.is_some_and(|wallet| wallet.id == self.vault.open)
    }

    /// Opens the wallet this tab had before it was loaded again, if it is still there.
    pub fn reopen(&mut self, wallet: u32) {
        if self.vault.store.wallet(wallet).is_some() {
            self.vault.open = wallet;
        }
    }

    /// Nothing that belongs to one wallet comes along to another one.
    fn turned(&mut self) {
        self.show_all();
        self.add = AddForm::default();
        self.file = FileForm::default();
        self.rename = NameForm::default();
        self.wallet = WalletForm::default();
        (self.secret, self.alert, self.sheet) = (None, "", None);
        self.vault.moved_on = false;
    }

    /// Opens another wallet and remembers it for the next visit.
    fn switch(&mut self, wallet: u32) {
        if self.vault.store.wallet(wallet).is_none() {
            return;
        }
        self.vault.open = wallet;
        self.turned();
        if self.vault.store.last != wallet {
            let _ = self.vault.commit(Change::Open(wallet));
        }
    }

    /// How to tell the accounts of this wallet apart.
    pub fn identities(&self) -> BTreeMap<u32, Identity> {
        identities(self.accounts())
    }

    pub fn identity(&self, id: u32) -> Option<Identity> {
        self.identities().remove(&id)
    }

    pub fn account(&self, id: u32) -> Option<&Account> {
        self.accounts().iter().find(|account| account.id == id)
    }

    /// The account this page is about.
    pub fn here(&self) -> Option<&Account> {
        self.account(self.route.account()?)
    }

    /// A saved account, whatever is on screen.
    pub fn saved(&self, id: u32) -> Option<&Account> {
        self.vault.store.account(id)
    }

    /// Whether to show that this account is being checked. A quick answer needs no notice.
    pub fn busy(&self, id: u32) -> bool {
        !self.route.sample() && self.checks.get(&id).is_some_and(|(_, slow)| *slow)
    }

    /// What is known about the last failed check.
    pub fn why(&self, id: u32) -> Reason {
        self.reasons.get(&id).copied().unwrap_or(Reason::Unknown)
    }

    /// The network the list is limited to. Once its last account is gone, every account is shown again.
    pub fn network(&self) -> Option<Chain> {
        self.filter
            .filter(|chain| self.on(Some(*chain)).next().is_some())
    }

    /// The networks to choose from, in their usual order.
    pub fn networks(&self) -> Vec<Chain> {
        let used = |chain: &Chain| self.on(Some(*chain)).next().is_some();
        Chain::ALL.into_iter().filter(used).collect()
    }

    /// The accounts on this network, or all of them.
    pub fn on(&self, network: Option<Chain>) -> impl Iterator<Item = &Account> {
        let accounts = self.accounts().iter();
        accounts.filter(move |account| network.is_none_or(|chain| account.chain == chain))
    }

    pub fn holdings(&self, network: Option<Chain>) -> Holdings<'_> {
        Holdings::of(self.on(network), self.now)
    }

    pub fn hidden(&self) -> bool {
        if self.route.sample() {
            self.sample_hidden
        } else {
            self.vault.store.hidden
        }
    }

    /// Opens a page and returns the one that is really shown.
    pub fn visit(&mut self, route: Route) -> Route {
        // The page of an account opens the wallet it is in.
        let account = route.account().filter(|_| !route.sample());
        let home = account.and_then(|id| Some(self.vault.store.home_of(id)?.id));
        if let Some(home) = home.filter(|home| *home != self.vault.open) {
            self.switch(home);
        }
        self.sheet = None;
        self.secret = None;
        self.alert = "";
        let route = match route {
            // A review needs a finished form. After a reload there is none.
            Route::Review if self.send.review().is_none() => Route::Send,
            route => route,
        };
        if route.sample() != self.route.sample() {
            self.show_all();
        }
        self.route = route;
        self.filter = self.network();
        if matches!(route, Route::Send | Route::Review) {
            self.sample_hidden = false;
        }
        route
    }

    /// Opens a sheet, if there is something to show in it.
    pub(crate) fn open(&mut self, sheet: Sheet) -> Vec<Effect> {
        match sheet {
            // The answer is already on its way.
            Sheet::Check(id) if self.checks.contains_key(&id) => return Vec::new(),
            Sheet::Activity if self.agreed() => return Vec::new(),
            Sheet::File(origin) => {
                self.file = FileForm {
                    origin,
                    ..FileForm::default()
                };
            }
            Sheet::Rename => {
                self.secret = None;
                self.rename = NameForm {
                    name: self.here().map(|a| a.name.clone()).unwrap_or_default(),
                    error: String::new(),
                };
            }
            Sheet::Wallet => {
                self.secret = None;
                if let Some(wallet) = self.opened() {
                    let (name, online) = (wallet.name.clone(), wallet.online);
                    self.wallet = WalletForm {
                        id: wallet.id,
                        name: name.clone(),
                        online,
                        error: String::new(),
                        was: (name, online),
                    };
                }
            }
            _ => {}
        }
        self.sheet = Some(sheet);
        self.settle();
        vec![Effect::Draw]
    }

    /// A sheet about something that is gone closes.
    fn settle(&mut self) {
        if self.panel().is_none() {
            self.sheet = None;
        }
    }

    fn close(&mut self) -> Vec<Effect> {
        self.sheet = None;
        vec![Effect::Draw]
    }

    /// A button with `data-act` and `data-id`.
    pub fn act(&mut self, act: &str, id: &str) -> Vec<Effect> {
        // The button may be from a wallet that is gone by now.
        if self.vault.moved_on {
            self.turned();
            return vec![Effect::Draw];
        }
        let number = id.parse::<u32>().unwrap_or(0);
        self.alert = "";
        match act {
            "back" => vec![Effect::Back(1)],
            "done" => vec![Effect::Back(2)],
            "go" => {
                let Some(route) = Route::parse(id) else {
                    return Vec::new();
                };
                // The browser's Back and Forward keep what was typed. This button starts over.
                if route == Route::Add {
                    self.add = AddForm::default();
                }
                if route == Route::NewWallet {
                    self.wallet = WalletForm::default();
                }
                vec![Effect::Go(route)]
            }
            "sheet" => match Sheet::parse(id) {
                Some(sheet) => self.open(sheet),
                None => Vec::new(),
            },
            "close" => {
                self.sheet = None;
                vec![Effect::Close]
            }
            "hide" if self.route.sample() => {
                self.sample_hidden = !self.sample_hidden;
                vec![Effect::Draw]
            }
            "hide" => {
                let hidden = !self.vault.store.hidden;
                let _ = self.vault.commit(Change::Hide(hidden));
                vec![Effect::Draw]
            }
            "list" => {
                let list = if id == "coins" {
                    List::Coins
                } else {
                    List::Accounts
                };
                if std::mem::replace(&mut self.list, list) == list {
                    return Vec::new();
                }
                vec![Effect::List]
            }
            "network" => {
                self.filter = Chain::parse(id);
                self.close()
            }
            "coin" => {
                if !self.unfolded.remove(id) {
                    self.unfolded.insert(id.to_owned());
                }
                vec![Effect::Unfold(id.to_owned())]
            }
            "pick" => vec![Effect::Replace(self.route.sibling(number))],
            "check" if self.sheet == Some(Sheet::Check(number)) => {
                self.sheet = None;
                let mut effects = self.check(&[number]);
                if self.route != Route::Account(number) {
                    effects[0] = Effect::Go(Route::Account(number));
                }
                effects
            }
            "check-all" if self.sheet == Some(Sheet::CheckAll) => {
                self.sheet = None;
                let ids: Vec<_> = self.checkable().map(|account| account.id).collect();
                self.check(&ids)
            }
            "remove" if self.sheet == Some(Sheet::Remove) => self.remove(),
            "wallet" if self.sheet == Some(Sheet::Wallets) => {
                self.vault.reload();
                self.switch(number);
                let name = self.opened().map_or("", |wallet| &wallet.name);
                vec![Effect::Draw, Effect::Say(format!("{name} is open"))]
            }
            "remove-wallet" if self.sheet == Some(Sheet::RemoveWallet) => self.remove_wallet(),
            "activity" if self.sheet == Some(Sheet::Activity) => self.agree(),
            "latest" => self.load(false),
            "older" => self.load(true),
            "transaction" => self.show(id),
            "copy-id" => self.copy_id(),
            "forget" if self.sheet == Some(Sheet::Forget) => self.forget(),
            "save" => {
                self.vault.save_again();
                vec![Effect::Draw]
            }
            "reload" => {
                self.vault.reload();
                vec![Effect::Draw]
            }
            "copy" => {
                let address = self.account(number).and_then(|a| a.address.clone());
                let said = ["Address copied", "Select the address to copy it"];
                let copy = address.map(|address| Effect::Copy(address, said));
                copy.into_iter().collect()
            }
            "pick-file" => vec![Effect::PickFile],
            "attach" => self.attach(id, None),
            "replace" if self.sheet == Some(Sheet::Older(number)) => {
                let reading = self.saved(number).and_then(|a| a.reading.as_ref());
                let seen = reading.map(|reading| reading.observed_at);
                self.attach(id, seen)
            }
            "preview" => self.preview(),
            "send" if self.sample_hidden && self.sheet != Some(Sheet::Reveal(number)) => {
                self.open(Sheet::Reveal(number))
            }
            "send" => {
                self.send = SendForm::new(number);
                vec![Effect::Go(Route::Send)]
            }
            // A new account never inherits the old address or amount.
            "from" => {
                self.secret = None;
                self.send = SendForm::new(number);
                self.close()
            }
            "symbol" => {
                self.send.pick(id);
                self.close()
            }
            "fill" => {
                self.secret = None;
                let address = self.send.fill(id == "fake");
                vec![Effect::Put("to", address), Effect::Hints]
            }
            "max" => {
                self.secret = None;
                let amount = self.send.send_all();
                vec![Effect::Put("amount", amount), Effect::Hints]
            }
            _ => Vec::new(),
        }
    }

    /// Something was typed or pasted. `value` is what the field holds now.
    pub fn input(&mut self, field: &str, value: &str, pasted: bool) -> Vec<Effect> {
        let Some(field) = FIELDS.into_iter().find(|known| *known == field) else {
            return Vec::new();
        };
        if self.vault.moved_on {
            self.turned();
            return vec![Effect::Draw];
        }
        let mut effects = Vec::new();
        let mut text = cut(value).to_owned();
        if inspect(&text).secret {
            // Whoever types a phrase goes on for a moment. The rest of it must not end up in the field.
            effects.push(Effect::Shut(field));
            self.secret = Some(field);
            text.clear();
        } else if self.secret == Some(field) {
            self.secret = None;
        }
        // Anything else stays as it was typed.
        if text != value {
            effects.push(Effect::Put(field, text.clone()));
        }
        match field {
            "address" => {
                self.add.address = text;
                self.add.tried = pasted;
                self.add.error.clear();
            }
            "name" => {
                self.add.name = text;
                self.add.error.clear();
            }
            "rename" => {
                self.rename.name = text;
                self.rename.error.clear();
            }
            "wallet" => {
                self.wallet.name = text;
                self.wallet.error.clear();
            }
            "to" => self.send.enter_to(text, pasted),
            _ => self.send.enter_amount(text),
        }
        effects.push(Effect::Hints);
        effects
    }

    /// A choice was made, or a text field was left.
    pub fn change(&mut self, field: &str, value: &str, checked: bool) -> Vec<Effect> {
        match field {
            "address" => self.add.tried = !self.add.address.trim().is_empty(),
            "to" | "amount" => self.send.leave(field),
            "chain" => {
                self.add.picked = Chain::parse(value);
                self.add.error.clear();
            }
            "sure" => self.send.confirm(checked),
            "online" => {
                self.wallet.online = value == "yes";
                self.wallet.error.clear();
            }
            _ => return Vec::new(),
        }
        vec![Effect::Hints]
    }

    pub fn submit(&mut self, form: &str) -> Vec<Effect> {
        if self.vault.moved_on {
            self.turned();
            return vec![Effect::Draw];
        }
        match form {
            "setup" => self.set_up(),
            "new-wallet" => self.new_wallet(),
            "wallet" if self.sheet == Some(Sheet::Wallet) => self.save_wallet(),
            "add" => self.submit_add(),
            "rename" => self.submit_name(),
            "send" => match self.send.submit() {
                None => vec![Effect::Go(Route::Review)],
                Some(field) => vec![Effect::Hints, focus(field)],
            },
            _ => Vec::new(),
        }
    }

    /// The networks the address in the form belongs to, and whether it is saved on each already.
    pub fn options(&self) -> Vec<(Chain, bool)> {
        let chains = self.add.found().chains.into_iter();
        chains
            .map(|chain| (chain, self.holder(chain).is_some()))
            .collect()
    }

    /// Who has the address in the form on this network.
    fn holder(&self, chain: Chain) -> Option<(&Wallet, &Account)> {
        self.vault.store.holder(chain, &self.add.saved_as(chain)?)
    }

    /// The name of the wallet that has it, if that is not the one that is open.
    pub fn elsewhere(&self, chain: Chain) -> Option<&str> {
        let (wallet, _) = self.holder(chain)?;
        (wallet.id != self.vault.open).then_some(&wallet.name)
    }

    /// The network of the new account, once it is certain.
    pub fn chosen(&self) -> Option<Chain> {
        match self.options().as_slice() {
            // No choice here. If the address is saved already, adding it names the account.
            [(chain, _)] => Some(*chain),
            several => {
                let free = |chain: &Chain| several.contains(&(*chain, false));
                self.add.picked.filter(free)
            }
        }
    }

    fn submit_add(&mut self) -> Vec<Effect> {
        let chain = self.chosen();
        let taken = chain.is_none() && self.options().iter().all(|(_, saved)| *saved);
        let form = &mut self.add;
        form.tried = true;
        form.error.clear();
        let wrong = if form.address.trim().is_empty() {
            form.error = "Enter a public address.".into();
            "address"
        } else if taken || chain == Some(Chain::Monero) {
            // The text under the field already says what is wrong.
            "address"
        } else if chain.is_none() {
            form.error = "Choose a network to continue.".into();
            "chain"
        } else if !name_fits(&form.name) {
            "name"
        } else {
            ""
        };
        let Some(chain) = chain.filter(|_| wrong.is_empty()) else {
            return vec![Effect::Hints, focus(wrong)];
        };
        let added = self.vault.commit(Change::Add {
            wallet: self.vault.open,
            name: form.name.clone(),
            chain,
            address: form.saved_as(chain),
            reading: None,
        });
        match added {
            Ok(id) => {
                self.add = AddForm::default();
                self.added(id)
            }
            Err(refused) => {
                self.add.error = explain(&refused);
                if refused == Refused::Unreadable {
                    vec![Effect::Draw]
                } else {
                    vec![Effect::Hints]
                }
            }
        }
    }

    /// The first wallet gets its choice.
    fn set_up(&mut self) -> Vec<Effect> {
        self.vault.reload();
        // Another tab was quicker, and its choice stays.
        if self.vault.started() {
            return vec![Effect::Draw];
        }
        let _ = self.vault.commit(Change::EditWallet {
            id: self.vault.open,
            name: None,
            online: Some(self.wallet.online),
        });
        vec![Effect::Draw]
    }

    fn new_wallet(&mut self) -> Vec<Effect> {
        let added = self.vault.commit(Change::NewWallet {
            name: self.wallet.name.clone(),
            online: self.wallet.online,
        });
        match added {
            Ok(id) => {
                self.vault.open = id;
                self.turned();
                let name = self.opened().map_or("", |wallet| &wallet.name);
                let said = format!("{name} added");
                vec![self.home(), Effect::Say(said)]
            }
            Err(refused) => {
                self.wallet.error = explain(&refused);
                let unreadable = refused == Refused::Unreadable;
                vec![if unreadable {
                    Effect::Draw
                } else {
                    Effect::Hints
                }]
            }
        }
    }

    fn save_wallet(&mut self) -> Vec<Effect> {
        let form = &mut self.wallet;
        let name = tidy(&form.name);
        if !good_name(&name) {
            form.error = if name.is_empty() {
                "Enter a name.".into()
            } else {
                explain(&Refused::BadName)
            };
            return vec![Effect::Hints, focus("wallet")];
        }
        let name = (name != form.was.0).then_some(name);
        let online = (form.online != form.was.1).then_some(form.online);
        if name.is_none() && online.is_none() {
            return self.close();
        }
        let saved = self.vault.commit(Change::EditWallet {
            id: form.id,
            name,
            online,
        });
        self.cut_off();
        self.sheet = None;
        match saved {
            Ok(_) => vec![Effect::Draw, Effect::Say("Wallet settings saved".into())],
            Err(_) => vec![Effect::Draw],
        }
    }

    fn remove_wallet(&mut self) -> Vec<Effect> {
        let id = self.wallet.id;
        let name = self
            .vault
            .store
            .wallet(id)
            .map(|wallet| wallet.name.clone());
        if self.vault.commit(Change::RemoveWallet(id)).is_err() {
            return self.close();
        }
        self.vault.open = self.vault.store.last;
        self.turned();
        self.cut_off();
        let store = &self.vault.store;
        self.reasons.retain(|id, _| store.account(*id).is_some());
        let said = format!("{} removed", name.unwrap_or_default());
        vec![self.home(), Effect::Say(said)]
    }

    /// Ends the checks and drops the transactions that may not be asked for any more. Whether there were any.
    fn cut_off(&mut self) -> bool {
        let store = &self.vault.store;
        let before = (self.checks.len(), self.activities.len());
        self.checks.retain(|_, (job, _)| fits(store, job));
        self.activities.retain(|id, activity| {
            activity.fits(store.account(*id)) && store.home_of(*id).is_some_and(|w| w.online)
        });
        before != (self.checks.len(), self.activities.len())
    }

    /// The whole list again. An old filter could hide a new account.
    fn show_all(&mut self) {
        (self.list, self.filter) = (List::Accounts, None);
        self.unfolded.clear();
    }

    /// Back to the list of accounts, or drawn anew if it is there already.
    fn home(&mut self) -> Effect {
        self.show_all();
        self.sheet = None;
        if self.route == Route::Home {
            Effect::Draw
        } else {
            Effect::Up(Route::Home)
        }
    }

    fn added(&mut self, id: u32) -> Vec<Effect> {
        let said = format!("{} added", self.name(id));
        vec![
            self.home(),
            Effect::Enter(id),
            focus_row(id),
            Effect::Say(said),
        ]
    }

    pub(crate) fn name(&self, id: u32) -> &str {
        self.saved(id).map_or("", |account| &account.name)
    }

    /// The text of a chosen file, or nothing if it can't be read as text.
    pub fn file(&mut self, text: Option<&str>) -> Vec<Effect> {
        self.file.error.clear();
        self.file.snapshot = None;
        let origin = self.file.origin.and_then(|id| self.account(id));
        let error = match (text.and_then(read_snapshot), origin) {
            (Some(file), Some(account)) if file.chain != account.chain => format!(
                "This file is for {}, but {} is on {}. Nothing changed.",
                file.chain.name(),
                esc(&account.name),
                account.chain.name()
            ),
            (Some(file), _) => {
                self.file.snapshot = Some(file);
                String::new()
            }
            (None, _) => "This isn’t a Voyager balance file. Nothing changed.".into(),
        };
        self.file.error = error;
        vec![Effect::Draw]
    }

    /// From the question about a doubtful file back to what is in the file.
    fn preview(&mut self) -> Vec<Effect> {
        self.sheet = Some(Sheet::File(self.file.origin));
        self.settle();
        vec![Effect::Draw]
    }

    /// The opened file becomes the balance of this account, or of a new one without an address. `seen` is the time of a
    /// balance that somebody gives up for it.
    fn attach(&mut self, id: &str, seen: Option<u64>) -> Vec<Effect> {
        let Some(file) = self.file.snapshot.clone() else {
            return Vec::new();
        };
        let (chain, reading) = (file.chain, Reading::from(file));
        let into = id.parse().ok();
        let result = match into {
            None => self.vault.commit(Change::Add {
                wallet: self.vault.open,
                name: String::new(),
                chain,
                address: None,
                reading: Some(reading),
            }),
            Some(id) => match self.account(id).filter(|account| account.chain == chain) {
                Some(account) => {
                    let address = account.address.clone();
                    self.vault.commit(Change::Read {
                        id,
                        address,
                        reading,
                        now: self.now,
                        seen,
                    })
                }
                None => Err(Refused::Outdated),
            },
        };
        match result {
            Ok(id) => {
                self.file = FileForm::default();
                if into.is_none() {
                    return self.added(id);
                }
                // An answer on its way is newer than any file and may still come, unless somebody chose this file over
                // a balance.
                if seen.is_some() {
                    self.checks.remove(&id);
                }
                self.sheet = None;
                let page = Route::Account(id);
                let show = match self.route {
                    Route::Home => Effect::Go(page),
                    here if here == page => Effect::Draw,
                    _ => Effect::Replace(page),
                };
                let said = format!("Balance of {} replaced", self.name(id));
                vec![show, Effect::Say(said)]
            }
            Err(Refused::Newer) => self.open(Sheet::Older(into.unwrap_or(0))),
            Err(refused) => {
                self.file.error = explain(&refused);
                self.preview()
            }
        }
    }

    fn submit_name(&mut self) -> Vec<Effect> {
        let id = self.route.account().unwrap_or(0);
        let name = tidy(&self.rename.name);
        match self.vault.commit(Change::Rename(id, name.clone())) {
            Ok(_) => {
                self.sheet = None;
                vec![Effect::Draw, Effect::Say(format!("Renamed to {name}"))]
            }
            Err(Refused::BadName) => {
                self.rename.error = if name.is_empty() {
                    "Enter a name.".into()
                } else {
                    explain(&Refused::BadName)
                };
                vec![Effect::Hints, focus("rename")]
            }
            Err(_) => self.close(),
        }
    }

    fn remove(&mut self) -> Vec<Effect> {
        let id = self.route.account().unwrap_or(0);
        let said = format!("{} removed", self.name(id));
        let accounts = self.accounts();
        let at = accounts.iter().position(|account| account.id == id);
        // Only its name and planet are seen leaving, and only if a list is left.
        let trace = at.filter(|_| accounts.len() > 1);
        let trace = trace.zip(identities(accounts).remove(&id));
        let trace = trace.map(|(at, who)| {
            let lines = who.network() + &who.if_twin();
            Effect::Leave(sign(&accounts[at], &who, &lines), at)
        });
        // The focus moves on to the account that takes its place.
        let next = at.and_then(|at| {
            accounts
                .get(at + 1)
                .or_else(|| accounts.get(at.checked_sub(1)?))
        });
        let next = next.map(|account| focus_row(account.id));
        if self.vault.commit(Change::Remove(id)) == Err(Refused::Unreadable) {
            return self.close();
        }
        self.checks.remove(&id);
        self.reasons.remove(&id);
        self.activities.remove(&id);
        let mut effects = vec![self.home()];
        effects.extend(trace);
        effects.extend(next);
        effects.push(Effect::Say(said));
        effects
    }

    fn forget(&mut self) -> Vec<Effect> {
        self.checks.clear();
        self.reasons.clear();
        self.activities.clear();
        self.add = AddForm::default();
        let cleared = self.vault.forget();
        self.turned();
        let store = &self.vault.store;
        if cleared || (store.count() == 0 && self.vault.trouble != Some(Trouble::Unreadable)) {
            return vec![self.home(), Effect::Say("Everything is forgotten".into())];
        }
        self.alert = "This browser didn’t let Voyager remove the saved accounts. Clear the data of this site in the browser’s settings.";
        self.close()
    }

    /// Accounts a public service can be asked about from here, and that aren't being checked already. An offline wallet
    /// has none.
    pub fn checkable(&self) -> impl Iterator<Item = &Account> {
        let wallet = self.opened().filter(|wallet| wallet.online);
        let accounts = wallet.into_iter().flat_map(|wallet| &wallet.accounts);
        accounts.filter(|account| account.checkable() && !self.checks.contains_key(&account.id))
    }

    fn check(&mut self, ids: &[u32]) -> Vec<Effect> {
        self.vault.reload();
        let mut jobs = Vec::new();
        for id in ids {
            let account = self.checkable().find(|account| account.id == *id);
            let Some((chain, Some(address))) = account.map(|a| (a.chain, a.address.clone())) else {
                continue;
            };
            self.runs += 1;
            let job = Job {
                run: self.runs,
                id: *id,
                chain,
                address,
            };
            self.checks.insert(*id, (job.clone(), false));
            jobs.push(job);
        }
        vec![Effect::Draw, Effect::Check(jobs)]
    }

    /// These answers take a moment, so the page says that it is waiting.
    pub fn waiting(&mut self, jobs: &[Job]) -> Vec<Effect> {
        let mut slow = Vec::new();
        for job in jobs {
            if self.wanted(job) {
                self.checks.insert(job.id, (job.clone(), true));
                slow.push(job);
            }
        }
        slow.retain(|job| self.here_in_wallet(job.id));
        let said = match slow.as_slice() {
            [] => return Vec::new(),
            [job] => format!("Checking {}", self.name(job.id)),
            several => format!("Checking {} accounts", several.len()),
        };
        vec![Effect::Progress, Effect::Say(said)]
    }

    /// The one rule for every request. It is asked right before each one, and it reads what is stored again, because
    /// another tab may have switched the wallet to offline a moment ago. False once the account is gone, its wallet is
    /// offline or something newer took over. Nothing more is sent then, and no answer counts.
    pub fn wanted(&mut self, job: &Job) -> bool {
        self.vault.reload();
        let check = self.checks.get(&job.id).map(|(newest, _)| newest);
        let activity = self.activities.get(&job.id);
        let load = activity.and_then(|activity| Some(&activity.load.as_ref()?.0.job));
        [check, load].contains(&Some(job)) && fits(&self.vault.store, job)
    }

    /// What is left to do about an answer that doesn't count.
    pub(crate) fn dropped(&mut self) -> Vec<Effect> {
        if self.cut_off() {
            self.settle();
            vec![Effect::Refresh]
        } else {
            Vec::new()
        }
    }

    pub fn answer(
        &mut self,
        job: &Job,
        answer: Result<voyager_live::Reading, Reason>,
    ) -> Vec<Effect> {
        if !self.wanted(job) {
            return self.dropped();
        }
        self.checks.remove(&job.id);
        self.reasons.remove(&job.id);
        let shown = self.here_in_wallet(job.id);
        let name = self.name(job.id).to_owned();
        let address = Some(job.address.clone());
        let (change, said) = match answer {
            Ok(reading) => {
                let reading = Reading {
                    source: Source::Provider(reading.height),
                    observed_at: reading.observed_at,
                    balances: reading.balances,
                };
                let change = Change::Read {
                    id: job.id,
                    address,
                    reading,
                    now: self.now,
                    seen: None,
                };
                (change, format!("{name} is up to date"))
            }
            Err(why) => {
                self.reasons.insert(job.id, why);
                let change = Change::Fail(job.id, address);
                (change, format!("We couldn’t check {name}"))
            }
        };
        let said = match self.vault.commit(change) {
            Ok(_) => Effect::Say(said),
            // Another tab was quicker.
            Err(Refused::Newer) => Effect::Tell(format!("{name} already has a newer balance")),
            Err(_) => return vec![Effect::Refresh],
        };
        let mut effects = vec![Effect::Progress];
        effects.extend(shown.then_some(said));
        effects
    }

    /// The page is being left. The browser ends its requests, and that is no failed check. If the page is `gone`, so is
    /// what could not be saved. Another tab may forget everything meanwhile, and this one wouldn't hear of it.
    pub fn stop(&mut self, gone: bool) -> Vec<Effect> {
        if gone && self.vault.trouble == Some(Trouble::Unsaved) {
            self.vault.give_up();
        }
        let mut loads = self.activities.values().map(|activity| &activity.load);
        let idle = self.checks.is_empty() && loads.all(Option::is_none);
        self.checks.clear();
        self.activities.retain(|_, activity| activity.stop());
        if idle {
            Vec::new()
        } else {
            vec![Effect::Refresh]
        }
    }

    /// Another tab changed what is stored, or has `forgotten` all of it.
    pub fn changed_elsewhere(&mut self, forgotten: bool) -> Vec<Effect> {
        let trouble = self.vault.trouble;
        if forgotten {
            self.vault.give_up();
            self.activities.clear();
        }
        self.vault.reload();
        let store = &self.vault.store;
        let failed = |id| store.account(id).is_some_and(|account| account.failed);
        self.reasons.retain(|id, _| failed(*id));
        self.cut_off();
        if self.vault.moved_on {
            self.turned();
            // What was typed here was meant for the wallet that is gone.
            if self.route == Route::Add {
                return vec![Effect::Replace(Route::Home)];
            }
            return vec![Effect::Draw];
        }
        // What nobody touched in the open settings follows what is stored.
        if let Some(wallet) = self.vault.store.wallet(self.wallet.id) {
            if self.wallet.online == self.wallet.was.1 {
                (self.wallet.online, self.wallet.was.1) = (wallet.online, wallet.online);
            }
            if self.wallet.name == self.wallet.was.0 {
                self.wallet.name = wallet.name.clone();
                self.wallet.was.0 = wallet.name.clone();
            }
        }
        self.filter = self.network();
        self.settle();
        if trouble == self.vault.trouble {
            vec![Effect::Refresh]
        } else {
            vec![Effect::Draw]
        }
    }
}

/// Whether the account is still the one that was asked about, in a wallet that is online. Another tab can forget
/// everything and start again.
fn fits(store: &Store, job: &Job) -> bool {
    let account = store.account(job.id);
    account.is_some_and(|account| account.address.as_ref() == Some(&job.address))
        && store.home_of(job.id).is_some_and(|wallet| wallet.online)
}

/// The first control with this `data-f` that can be used.
fn focus(field: &str) -> Effect {
    Effect::Focus(format!("[data-f={field}]:enabled"))
}

fn focus_row(id: u32) -> Effect {
    Effect::Focus(row(id))
}

/// Finds the button that opens an account in the list.
pub fn row(id: u32) -> String {
    format!(r#"[data-key="{id}"] .hit"#)
}

/// Empty is fine, the network's name is used then.
pub fn name_fits(name: &str) -> bool {
    let name = tidy(name);
    name.is_empty() || good_name(&name)
}

pub fn explain(refused: &Refused) -> String {
    match refused {
        Refused::Duplicate(name, None) => {
            format!("You already added this account as {}.", esc(name))
        }
        Refused::Duplicate(name, Some(wallet)) => format!(
            "You already added this account as {} in the wallet {}.",
            esc(name),
            esc(wallet)
        ),
        Refused::ManyWallets => {
            format!("Voyager keeps up to {MAX_WALLETS} wallets. Remove one before you add another.")
        }
        Refused::LastWallet => "Voyager keeps at least one wallet.".into(),
        Refused::Full => {
            format!(
                "Voyager keeps up to {MAX_ACCOUNTS} accounts. Remove one before you add another."
            )
        }
        Refused::BadName => format!("Use up to {MAX_NAME} characters for the name."),
        Refused::BadAddress => {
            "We don’t recognise this address. Check that you copied all of it.".into()
        }
        Refused::Outdated => {
            "This was removed or changed in the meantime. Nothing was saved.".into()
        }
        // These have a page and a sheet of their own.
        Refused::Unreadable | Refused::Newer => String::new(),
    }
}

#[cfg(test)]
pub(crate) mod tests;
#[cfg(test)]
mod wallet_tests;
