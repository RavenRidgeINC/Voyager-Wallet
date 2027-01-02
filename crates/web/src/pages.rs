//! Pages as HTML. Both wallets share them. The sheets above them are in `sheets`, Send and Review in `sample`.
use std::collections::BTreeMap;
use voyager_core::Chain;
use voyager_formats::{Problem, normalize};

use crate::app::{App, List, Sheet, explain, name_fits};
use crate::identity::Identity;
use crate::route::Route;
use crate::store::{Account, Disk, Refused, Source, Trouble, checkable, in_future};
use crate::text::{
    HIDDEN, Icon, LOGO, addr, button, coin, coins, date, dollars, esc, icon, line, named, note,
    planet, since, symbols, token, worth, wrong,
};

pub(crate) const SECRET: &str = r#"<p class="note fail">Cleared a possible recovery phrase or private key. Voyager only needs a public address.</p>"#;
const NEVER: &str = "Voyager never asks for a recovery phrase or private key.";

/// What stays while pages come and go. The pattern is the cut edge of every header band.
pub fn shell() -> &'static str {
    r#"<svg width="0" height="0" aria-hidden="true"><pattern id="cut" width="31" height="9" patternUnits="userSpaceOnUse"><path d="M0 9l5 -5m0 5l6 -6m-1 6l4 -4m1 4l7 -7m-2 7l5 -5m0 5l5 -5"/></pattern></svg><main></main><dialog aria-labelledby="sheet"><div class="scrim" data-act="close"></div><div class="sheet" tabindex="-1"></div><div class="sr" role="status"></div></dialog><div class="sr" role="status"></div><input type="file" accept=".json,.txt,application/json,text/plain" hidden>"#
}

/// The lower edge of a band.
pub(crate) const CUTS: &str = r#"<svg class="cuts" aria-hidden="true"><rect width="100%" height="9" fill="url(#cut)"/></svg>"#;

/// The orbits around the big planet. They stop where the planet covers them, at 160 units from its centre.
const ORBITS: &str = r#"<svg viewBox="-340 -340 680 680"><g transform="rotate(-15)"><path d="M128.700 -95.100A318 104 0 0 1 318 0A318 104 0 0 1 -318 0A318 104 0 0 1 -128.700 -95.100"/><path stroke-dasharray="3 5" d="M132.600 -89.500A310 99 0 0 1 310 0A310 99 0 0 1 -310 0A310 99 0 0 1 -132.600 -89.500"/><path d="M-330 0H-160M160 0H330M0 -240V-160M0 160V240M-250 63v12m-6 -6h12"/><circle r="175" stroke-dasharray="14 4 2 4"/></g></svg>"#;

/// The pen stroke under the chosen tab.
const TRACE: &str = r#"<svg class="trace" viewBox="0 0 100 9" preserveAspectRatio="none" aria-hidden="true"><path d="M0 6 Q25 5 54 6 T100 6"/><path class="fine" d="M2 3 Q34 2 72 3"/></svg>"#;

pub(crate) fn back(label: &str) -> String {
    button("back", "", "bk", &format!("{}{label}", icon(Icon::Back)))
}

pub(crate) fn field(name: &str, label: &str, hint: &str, value: &str) -> String {
    format!(
        r#"<label class="fld">{label}<span class="box"><input autocomplete="off" autocapitalize="off" spellcheck="false" data-f="{name}" placeholder="{hint}" value="{}"></span></label>"#,
        esc(value)
    )
}

/// Planet and name with these lines below.
pub(crate) fn sign(account: &Account, who: &Identity, lines: &str) -> String {
    format!(
        r#"<div class="id">{}<div class="nm">{}{lines}</div></div>"#,
        planet(account.chain, account.reading.is_some(), ""),
        who.name()
    )
}

/// What a balance file says about its time, after a word such as "Reported".
pub(crate) fn dated(word: &str, time: u64, now: u64) -> String {
    let future = if in_future(time, now) {
        " This file’s date is in the future."
    } else {
        ""
    };
    format!("{word} {}. This file isn’t verified.{future}", date(time))
}

/// It says that something is under way, so there is nothing to press now. It keeps the focus.
pub(crate) fn asleep(button: String) -> String {
    button.replacen('>', r#" aria-disabled="true">"#, 1)
}

/// Why a web page can't check this account, and what to do instead.
pub(crate) fn needs_file(chain: Chain, address: bool) -> String {
    match chain {
        Chain::Monero => "An address can’t show a Monero balance. Run <b>voyager snapshot monero</b> on the computer with your Monero wallet, then open the file here.".into(),
        _ if !address => "Voyager needs an address to check a balance. To update this account, open a newer balance file.".into(),
        _ => format!(
            "Voyager can’t check {} from a web page, because {} refuses requests from web pages. Run <b>voyager snapshot {} ADDRESS</b> on your computer, then open the file here.",
            chain.name(),
            chain.provider(),
            chain.id()
        ),
    }
}

fn plural(count: usize) -> String {
    format!("{count} account{}", if count == 1 { "" } else { "s" })
}

/// Amounts this long get smaller type and may break.
fn long(amount: &str) -> bool {
    amount.len() > 16
}

impl<D: Disk> App<D> {
    /// A page has a band with its edge, the text on the band and the content below as separate elements.
    pub fn page(&self) -> String {
        let route = self.route;
        let unreadable = !route.sample() && self.vault.trouble == Some(Trouble::Unreadable);
        let setup = self.needs_setup();
        let empty = route.top() && self.accounts().is_empty();
        let (lead, body) = match (route, self.here()) {
            _ if unreadable => (String::new(), unread()),
            _ if setup => ("<h1>Set up your wallet</h1>".into(), self.see_setup(false)),
            (Route::NewWallet, _) => (
                format!("{}<h1>New wallet</h1>", back("Back")),
                self.see_setup(true),
            ),
            (Route::Home | Route::Sample, _) if empty => (
                format!(r#"<div class="lab wl">{}</div>"#, self.picker()),
                first(self.online()),
            ),
            (Route::Home | Route::Sample, _) => (self.totals(), self.table()),
            (_, Some(account)) => (self.who(account), self.see_account(account)),
            (Route::Account(_) | Route::SampleAccount(_), None) => (String::new(), gone()),
            (Route::Add, _) => (
                format!("{}<h1>Add account</h1>", back("Back")),
                self.see_add(),
            ),
            (Route::Send, _) => (sample_lead("Send"), self.see_send()),
            (Route::Review, _) => (sample_lead("Review"), self.see_review()),
        };
        let sky = if route.top() && !lead.is_empty() && !empty && !setup {
            format!(
                r#"<div class="sky">{ORBITS}{}</div>"#,
                planet(Chain::Near, true, "hero")
            )
        } else {
            String::new()
        };
        let lead = match (lead.as_str(), route.account()) {
            ("", _) => lead,
            (_, Some(_)) => format!(r#"<div class="lead accounthead">{lead}</div>"#),
            _ => format!(r#"<div class="lead">{lead}</div>"#),
        };
        let page = if route.top() && !setup { "" } else { " page" };
        format!(
            r#"<header><div class="bg">{sky}{CUTS}</div><div class="bar"><div class="logo">{LOGO}Voyager Wallet</div></div>{lead}</header><section><div class="in{page}">{}{body}</div></section>"#,
            self.trouble()
        )
        .replacen("<h1>", r#"<h1 tabindex="-1">"#, 1)
    }

    /// Texts that change while somebody fills in a form, by their place on the page.
    pub fn hints(&self) -> Vec<(&'static str, String)> {
        let mut hints = match self.route {
            Route::Add => self.add_hints(),
            Route::Send => self.send_hints(),
            _ => Vec::new(),
        };
        let setting = self.sheet == Some(Sheet::Wallet);
        if setting || self.route == Route::NewWallet || self.needs_setup() {
            let facts = if self.wallet.online {
                leaves()
            } else {
                String::new()
            };
            hints.push(("online", facts));
            hints.push(("wallet", self.hint("wallet", wrong(&self.wallet.error))));
        }
        if self.sheet == Some(Sheet::Rename) {
            hints.push(("rename", self.hint("rename", wrong(&self.rename.error))));
        }
        hints
    }

    /// The text under a field, unless it just held a secret.
    pub(crate) fn hint(&self, field: &str, text: String) -> String {
        if self.secret == Some(field) {
            SECRET.into()
        } else {
            text
        }
    }

    fn trouble(&self) -> String {
        if self.route.sample() {
            return String::new();
        }
        let (text, more) = match self.vault.trouble {
            _ if !self.alert.is_empty() => (self.alert, String::new()),
            Some(Trouble::Blocked) => (
                "This browser doesn’t let Voyager save anything. Accounts you add are gone when you close or reload this page.",
                String::new(),
            ),
            Some(Trouble::Unsaved) => (
                if self.vault.held_back {
                    "This browser didn’t save your last change. A wallet stays offline until going online is saved."
                } else {
                    "This browser didn’t save your last change. It’s gone when you close or reload this page."
                },
                button("save", "", "txt", "Save again"),
            ),
            Some(Trouble::Unreadable) | None => return String::new(),
        };
        format!(r#"<div class="warnbox"><p>{text}</p>{more}</div>"#)
    }

    pub(crate) fn eye(&self) -> String {
        let (label, sign) = if self.hidden() {
            ("Show amounts", Icon::Hide)
        } else {
            ("Hide amounts", Icon::Eye)
        };
        named(label, "hide", "", "eye", &icon(sign))
    }

    pub(crate) fn money(&self, amount: &str, symbol: &str) -> String {
        coin(amount, symbol, self.hidden())
    }

    /// What this account holds at sample prices. Real accounts have no price.
    fn value(&self, account: &Account) -> String {
        let balances = account.reading.iter().flat_map(|reading| &reading.balances);
        let cents = balances.map(|balance| worth(&balance.symbol, &balance.amount));
        dollars(cents.sum(), self.hidden())
    }

    /// The text on the band above a list.
    fn totals(&self) -> String {
        let act = |act: &str, id: &str, sign: Icon, label: &str, main: bool| {
            let class = if main { "act main" } else { "act" };
            button(act, id, class, &format!("<i>{}</i>{label}", icon(sign)))
        };
        if self.route.sample() {
            let cents = self.accounts().iter().flat_map(|a| &a.reading);
            let cents = cents.flat_map(|reading| &reading.balances);
            let cents = cents
                .map(|balance| worth(&balance.symbol, &balance.amount))
                .sum();
            return format!(
                r#"{}<div class="lab">Sample wallet{}</div><h1 class="sum" tabindex="-1">{}</h1><small>Made-up money at sample prices</small><div class="acts">{}{}</div>"#,
                back("My accounts"),
                self.eye(),
                dollars(cents, self.hidden()),
                act("send", "1", Icon::Send, "Send", true),
                act("sheet", "receive", Icon::Receive, "Receive", false)
            );
        }
        let holdings = self.holdings(None);
        let mut lines: Vec<_> = holdings
            .coins
            .iter()
            .map(|coin| {
                let (class, amount) = if self.hidden() {
                    ("", HIDDEN.into())
                } else if long(&coin.total) {
                    (r#" class="long""#, esc(&voyager_core::grouped(&coin.total)))
                } else {
                    ("", esc(&voyager_core::grouped(&coin.total)))
                };
                format!("<span{class}>{amount}<i> {}</i></span>", coin.symbol)
            })
            .collect();
        if lines.is_empty() {
            lines.push("Not checked yet".into());
        }
        let oldest = holdings.oldest.map(|then| since(then, self.now));
        let oldest = oldest.map(|text| format!(" · Oldest {text}"));
        let counted = format!(
            "{} of {} included{}",
            holdings.counted,
            plural(self.accounts().len()),
            oldest.unwrap_or_default()
        );
        // The last known balances stay in the total, so it has to say that they weren't updated.
        let (above, last) = match self.accounts().iter().filter(|a| a.failed).count() {
            0 => (String::new(), counted),
            1 => (format!("<small>{counted}</small>"), "1 check failed".into()),
            several => (
                format!("<small>{counted}</small>"),
                format!("{several} checks failed"),
            ),
        };
        let all = if self.checkable().count() > 1 {
            button("sheet", "check-all", "", "Check all")
        } else {
            String::new()
        };
        let receive = self.receivers().next().is_some();
        format!(
            r#"<div class="lab wl">{}{}</div><h1 class="tot" tabindex="-1"><span class="sr">Total by coin: </span>{}</h1>{above}<small><span>{last}</span>{all}</small><div class="acts">{}{}{}</div>"#,
            self.picker(),
            self.eye(),
            lines.concat(),
            if receive {
                act("sheet", "receive", Icon::Receive, "Receive", true)
            } else {
                String::new()
            },
            act("go", "#/add", Icon::Add, "Add account", !receive),
            act("sheet", "file", Icon::File, "Balance file", false)
        )
    }

    /// The name of the open wallet, which opens the list of wallets.
    fn picker(&self) -> String {
        let Some(wallet) = self.opened() else {
            return String::new();
        };
        let (name, state) = (&wallet.name, state(wallet.online));
        let body = format!(
            r#"<b>{}{}</b><span class="state">{state}</span>"#,
            esc(name),
            icon(Icon::Down)
        );
        let label = format!("{name}, {state}, switch wallet");
        let pick = named(&label, "sheet", "wallets", "pick", &body);
        pick.replacen('>', r#" aria-haspopup="dialog">"#, 1)
    }

    /// Why an offline wallet has no button to check, and where to change that.
    fn offline_note(&self) -> String {
        let checkable = self.accounts().iter().any(Account::checkable);
        if self.route.sample() || self.online() || !checkable {
            return String::new();
        }
        format!(
            r#"<div class="offline">{}{}</div>"#,
            note("This wallet is offline."),
            button("sheet", "wallet", "txt", "Wallet settings")
        )
    }

    /// The choice between offline and online, for the first wallet or for a new one with a name.
    fn see_setup(&self, new: bool) -> String {
        let (form, name, go) = if new {
            let free = self.vault.store.free_wallet_name();
            let name = field(
                "wallet",
                "Wallet name <small>Optional</small>",
                &esc(&free),
                &self.wallet.name,
            );
            ("new-wallet", name, "Add wallet")
        } else {
            ("setup", String::new(), "Continue")
        };
        let sample = button("go", "#/sample", "txt", "Try the sample wallet");
        format!(
            r#"<form data-form="{form}" novalidate>{name}{}{}{}<div data-h="wallet" role="alert"></div><div class="foot"><button class="btn">{go}</button></div></form>{}"#,
            self.choice(),
            note(
                "You can change this later in Wallet settings. The page itself always comes from a server."
            ),
            if new { String::new() } else { note(NEVER) },
            if new { String::new() } else { sample }
        )
    }

    /// The two choices, and below them what leaves the device with the second one.
    pub(crate) fn choice(&self) -> String {
        let one = |value: &str, title: &str, about: &str, chosen: bool| {
            let checked = if chosen { " checked" } else { "" };
            format!(
                r#"<label><span>{title}<small>{about}</small></span><input type="radio" name="online" data-f="online" value="{value}"{checked}></label>"#
            )
        };
        let online = self.wallet.online;
        format!(
            r#"<div class="opt" role="radiogroup" aria-label="Offline or online">{}{}</div><div data-h="online" aria-live="polite"></div>"#,
            one(
                "no",
                "Offline",
                "Voyager contacts no service for this wallet. You open balance files instead.",
                !online
            ),
            one(
                "yes",
                "Online",
                "You can check balances here. Voyager asks before each check.",
                online
            )
        )
    }

    /// Accounts with an address that others can send to.
    pub(crate) fn receivers(&self) -> impl Iterator<Item = &Account> {
        self.accounts().iter().filter(|a| a.address.is_some())
    }

    fn table(&self) -> String {
        let tab = |list: List, id: &str, label: &str| {
            let (class, trace) = if self.list == list {
                ("on", TRACE)
            } else {
                ("", "")
            };
            let tab = button("list", id, class, &format!("{label}{trace}"));
            tab.replacen(
                '>',
                &format!(r#" aria-pressed="{}">"#, self.list == list),
                1,
            )
        };
        let filter = if self.networks().len() > 1 {
            let name = self.network().map_or("All networks", Chain::name);
            button(
                "sheet",
                "networks",
                "txt",
                &format!("{name}{}", icon(Icon::Down)),
            )
        } else {
            String::new()
        };
        let sample = self.route.sample();
        let known = self.identities();
        let (names, rows) = match self.list {
            List::Accounts => (
                [
                    "Account",
                    if sample { "Sample value" } else { "Last check" },
                ],
                self.on(self.network())
                    .map(|account| self.row(account, &known[&account.id]))
                    .collect(),
            ),
            List::Coins => (
                ["Coin", if sample { "Sample value" } else { "Held in" }],
                self.coin_rows(&known),
            ),
        };
        let more = if sample {
            String::new()
        } else {
            format!(
                r#"<div class="more">{}{}</div>"#,
                button("go", "#/sample", "txt", "Try the sample wallet"),
                button("sheet", "forget", "txt bad", "Forget everything")
            )
        };
        let offline = self.offline_note();
        format!(
            r#"{offline}<div class="lh"><div class="seg" role="group" aria-label="Show">{}{}</div>{filter}</div><div class="list"><div class="cols" aria-hidden="true"><span>{}</span><span>Balance</span><span>{}</span></div><ul class="rows">{rows}</ul>{more}</div>"#,
            tab(List::Accounts, "accounts", "Accounts"),
            tab(List::Coins, "coins", "Coins"),
            names[0],
            names[1]
        )
    }

    fn row(&self, account: &Account, who: &Identity) -> String {
        let (id, busy, failed) = (account.id, self.busy(account.id), account.failed);
        let (network, twin) = (who.network(), who.if_twin());
        // A failed check has a line of its own, because that must never be cut off.
        let lines = if failed {
            let state = if busy {
                format!(r#"<small id="state{id}">Checking…</small>"#)
            } else {
                format!(r#"<small id="state{id}" class="fail">Check failed</small>"#)
            };
            format!("{network}{twin}{state}")
        } else if busy && account.reading.is_some() {
            let network = account.chain.name();
            format!(r#"<small>{network}<span id="state{id}"> · Checking…</span></small>{twin}"#)
        } else {
            format!("{network}{twin}")
        };
        let (mut class, amounts, end) = match &account.reading {
            Some(reading) => {
                let amounts =
                    coins(&reading.balances).map(|(symbol, amount)| self.money(amount, symbol));
                let amounts: Vec<_> = amounts.collect();
                let spans = format!("<span>{}</span>", amounts.join("</span><span>"));
                if self.route.sample() {
                    let class = if amounts.len() > 1 {
                        " val multi"
                    } else {
                        " val"
                    };
                    let value = self.value(account);
                    let end = format!(
                        r#"<b id="more{id}">{value}</b><small class="sm">{}</small>"#,
                        amounts.join("<br>")
                    );
                    (class.to_owned(), spans, end)
                } else {
                    let when = since(reading.observed_at, self.now);
                    let known = if failed {
                        "<small>Last known</small>"
                    } else {
                        ""
                    };
                    let end = format!(r#"<small id="more{id}">{when}</small>"#);
                    (String::new(), format!("{known}{spans}"), end)
                }
            }
            None => {
                let (sheet, label, about) = if !account.checkable() || !self.online() {
                    ("file", "Balance file", "Open a balance file for")
                } else if busy {
                    ("check", "Checking…", "Checking")
                } else if failed {
                    ("check", "Try again", "Try again for")
                } else {
                    ("check", "Check balance", "Check balance for")
                };
                let about = format!("{about} {who}");
                let ask = named(&about, "sheet", format!("{sheet}/{id}"), "txt", label);
                let ask = if busy { asleep(ask) } else { ask };
                // Below the name it says already what happened.
                let [status, small] = if failed {
                    [String::new(), String::new()]
                } else {
                    let status = self.status(account);
                    [
                        format!(r#"<span class="no">{status}</span>"#),
                        format!(r#"<small class="sm">{status}</small>"#),
                    ]
                };
                (" has".to_owned(), status, small + &ask)
            }
        };
        if failed {
            class += " failed";
        } else if busy {
            class += " busy";
        }
        if who.twin() {
            class += " twin";
        }
        let hit = named(
            &format!("Open {who}"),
            "go",
            self.route.sibling(id).hash(),
            "hit",
            "",
        );
        let more = format!(r#" aria-describedby="state{id} held{id} more{id}">"#);
        format!(
            r#"<li class="row{class}" data-key="{id}">{}{}<div class="amt" id="held{id}">{amounts}</div><div class="end">{end}</div></li>"#,
            hit.replacen('>', &more, 1),
            sign(account, who, &lines)
        )
    }

    /// Every coin with the accounts that hold it.
    fn coin_rows(&self, known: &BTreeMap<u32, Identity>) -> String {
        let holdings = self.holdings(self.network());
        if holdings.coins.is_empty() {
            return format!("<li>{}</li>", note("No balances checked yet."));
        }
        let rows = holdings.coins.iter().map(|held| {
            let symbol = held.symbol;
            let open = self.unfolded.contains(symbol);
            let accounts: String = held
                .held
                .iter()
                .map(|(account, amount)| {
                    let who = &known[&account.id];
                    let (name, network) = (esc(&account.name), account.chain.name());
                    let name = format!("<span>{name} · {network}{}</span>", who.if_twin());
                    let to = self.route.sibling(account.id).hash();
                    format!(
                        "<li>{}{}<b>{}</b></li>",
                        planet(account.chain, true, ""),
                        named(&format!("Open {who}"), "go", to, "txt", &name),
                        self.money(amount, symbol)
                    )
                })
                .collect();
            let count = plural(held.held.len());
            let value = if self.route.sample() {
                dollars(worth(symbol, &held.total), self.hidden())
            } else {
                String::new()
            };
            let end = if value.is_empty() { &count } else { &value };
            let (sign, name) = token(symbol);
            let down = icon(Icon::Down);
            let label = format!("Show accounts holding {symbol}");
            let hit = named(&label, "coin", symbol, "hit", "");
            format!(
                r#"<li class="coin{}" data-key="{symbol}"><div class="row">{}<div class="id">{sign}<div class="nm"><b>{name}</b><small>{count}</small></div></div><div class="amt">{}<span class="sm">{value}{down}</span></div><div class="end">{end}{down}</div></div><div class="split"{}><ul>{accounts}</ul></div></li>"#,
                if open { " open" } else { "" },
                hit.replacen('>', &format!(r#" aria-expanded="{open}">"#), 1),
                self.money(&held.total, symbol),
                if open { "" } else { " inert" }
            )
        });
        rows.collect()
    }

    fn status(&self, account: &Account) -> &'static str {
        if self.busy(account.id) {
            "Checking…"
        } else if account.failed {
            r#"<span class="fail">Check failed</span>"#
        } else if account.checkable() {
            "Not checked yet"
        } else {
            "No balance yet"
        }
    }

    /// The text on the band above an account.
    fn who(&self, account: &Account) -> String {
        let name = format!("{}{}", esc(&account.name), icon(Icon::Down));
        let label = format!("{}, switch account", account.name);
        let pick = named(&label, "sheet", "accounts", "pick", &name);
        let pick = pick.replacen('>', r#" aria-haspopup="dialog">"#, 1);
        let copy = match &account.address {
            Some(_) => named("Copy address", "copy", account.id, "", &icon(Icon::Copy)),
            None => String::new(),
        };
        let sample = if self.route.sample() {
            " · Sample wallet"
        } else {
            ""
        };
        format!(
            r#"{}<div class="who"><h1>{pick}</h1>{copy}</div><div class="sub">{}{sample}</div>{}"#,
            back("Back"),
            account.chain.name(),
            planet(account.chain, account.reading.is_some(), "detail")
        )
    }

    fn see_account(&self, account: &Account) -> String {
        let (sample, provider) = (self.route.sample(), account.chain.provider());
        let balances = account.reading.as_ref().map(|r| r.balances.as_slice());
        let part = |symbol: &str| {
            let mut all = balances.unwrap_or_default().iter();
            all.find(|balance| balance.symbol == symbol)
        };
        let rows: String = symbols(account.chain)
            .iter()
            .map(|symbol| {
                let held = coins(balances.unwrap_or_default()).find(|(other, _)| other == symbol);
                let amount = match held {
                    None => format!("<small>{}</small>", self.status(account)),
                    Some((_, amount)) => {
                        let mut text = format!("<b>{}</b>", self.money(amount, symbol));
                        if sample {
                            let value = dollars(worth(symbol, amount), self.hidden());
                            text += &format!("<small>{value} at sample prices</small>");
                        }
                        for (other, what) in [
                            ("XMR unlocked", "ready to spend"),
                            ("NEAR locked", "locked for staking"),
                        ] {
                            if let Some(balance) = part(other).filter(|_| other.starts_with(symbol))
                            {
                                let amount = self.money(&balance.amount, symbol);
                                text += &format!("<small>{amount} {what}</small>");
                            }
                        }
                        text
                    }
                };
                let (sign, name) = token(symbol);
                format!(r#"<div class="kv">{sign}<span>{name}</span><div>{amount}</div></div>"#)
            })
            .collect();
        let state = if sample {
            String::new()
        } else if self.busy(account.id) {
            note(&format!("Checking with {provider}…"))
        } else {
            let known = account
                .reading
                .as_ref()
                .map(|reading| match &reading.source {
                    Source::File => dated("File dated", reading.observed_at, self.now),
                    Source::Provider(height) => format!(
                        "Checked {} with {provider} · {}",
                        since(reading.observed_at, self.now),
                        esc(height).replace(' ', "&nbsp;")
                    ),
                });
            let failed = if account.failed {
                let why = self.why(account.id).text(account.chain);
                wrong(&format!("We couldn’t check this account.{why}"))
            } else {
                String::new()
            };
            failed
                + &match known {
                    Some(known) => note(&known),
                    None if account.failed => String::new(),
                    None if account.checkable() && !self.online() => {
                        note("Not included in totals until it has a balance.")
                    }
                    None => note("Not included in totals until checked."),
                }
        };
        let id = account.id;
        let (why, first) = if sample {
            let send = account
                .address
                .as_ref()
                .map(|_| button("send", id, "btn", "Send"));
            (String::new(), send.unwrap_or_default())
        } else if account.checkable() && self.online() {
            let label = if self.busy(id) {
                "Checking…"
            } else if account.failed {
                "Try again"
            } else {
                "Check balance"
            };
            let ask = button("sheet", format!("check/{id}"), "btn", label);
            let ask = if self.busy(id) { asleep(ask) } else { ask };
            (String::new(), ask)
        } else {
            let why = if account.checkable() {
                let text = format!("This wallet is offline, so Voyager doesn’t ask {provider}.");
                note(&text) + &button("sheet", "wallet", "txt", "Wallet settings")
            } else {
                note(&needs_file(account.chain, account.address.is_some()))
            };
            let file = button("sheet", format!("file/{id}"), "btn", "Open a balance file");
            (why, file)
        };
        let (receive, place) = match &account.address {
            Some(address) => (
                button("sheet", format!("code/{id}"), "btn alt", "Receive"),
                format!(
                    r#"<div class="section-title address"><h2>Public address</h2>{}</div>{}"#,
                    button("copy", id, "txt", &format!("{}Copy", icon(Icon::Copy))),
                    addr(address)
                ),
            ),
            None => {
                let who = self.identity(id).map(|who| who.mark());
                (String::new(), note(&who.unwrap_or_default()))
            }
        };
        let last = if sample {
            note("Sample account · No real funds")
        } else {
            format!(
                r#"{}<div class="foot">{}{}</div>"#,
                note("You’re only watching this account. Voyager can’t send from it."),
                button("sheet", "rename", "txt", "Rename"),
                button("sheet", "remove", "txt bad", "Remove account")
            )
        };
        format!(
            r#"<div class="section-title"><h2>Balance</h2>{}</div>{rows}{state}{why}<div class="foot">{first}{receive}</div>{place}{}{last}"#,
            self.eye(),
            self.see_activity()
        )
    }

    fn see_add(&self) -> String {
        let form = &self.add;
        format!(
            r#"<form data-form="add" novalidate>{}<div data-h="address" aria-live="polite"></div>{}<div data-h="name" aria-live="polite"></div>{}<div data-h="error" role="alert"></div><div class="foot"><button class="btn">Add account</button></div></form>"#,
            field(
                "address",
                "Public address",
                "Paste an address",
                &form.address
            ),
            field(
                "name",
                "Account name <small>Optional</small>",
                "Use the network name",
                &form.name
            ),
            note(&format!(
                "{NEVER} Accounts are saved in this browser only, and anyone who uses it can see them."
            ))
        )
    }

    fn add_hints(&self) -> Vec<(&'static str, String)> {
        let form = &self.add;
        let found = form.found();
        let (options, chosen) = (self.options(), self.chosen());
        let one = |chain: Chain| {
            format!(
                r#"<div class="found">{}{}</div>"#,
                planet(chain, true, ""),
                chain.name()
            )
        };
        let address = match (found.chains.as_slice(), found.problem) {
            ([chain], _) if !checkable(*chain) => {
                let file = if *chain == Chain::Monero {
                    button("sheet", "file", "txt", "Open a balance file")
                } else {
                    String::new()
                };
                format!("{}{}{file}", one(*chain), note(&needs_file(*chain, true)))
            }
            ([chain], _) => one(*chain),
            ([], None) => String::new(),
            ([], _) if !form.tried => String::new(),
            ([], Some(Problem::Checksum(chain))) => wrong(&format!(
                "This looks like {} {} address, but its built-in check fails. It may be mistyped or cut off. Copy it again.",
                if chain == Chain::Ethereum { "an" } else { "a" },
                chain.name()
            )),
            // Any other ending is a name too, but nearly every text with a dot would be one.
            ([], Some(Problem::Unrecognized))
                if form.address.contains('.')
                    && normalize(Chain::Near, &form.address).is_some() =>
            {
                wrong("NEAR names need to end in .near or .tg.")
            }
            ([], Some(Problem::Unrecognized)) => {
                wrong("Check the address. It may be mistyped or cut off.")
            }
            ([first @ .., last], _) if options.iter().all(|(_, saved)| *saved) => {
                let mut wallets: Vec<_> = found
                    .chains
                    .iter()
                    .filter_map(|chain| self.elsewhere(*chain))
                    .collect();
                wallets.sort_unstable();
                wallets.dedup();
                let also = match wallets.as_slice() {
                    [] => String::new(),
                    [one] => format!(" See the wallet {}.", esc(one)),
                    several => format!(" See the wallets {}.", esc(&several.join(", "))),
                };
                let first: Vec<_> = first.iter().map(|chain| chain.name()).collect();
                wrong(&format!(
                    "You already added this address on {} and {}.{also}",
                    first.join(", "),
                    last.name()
                ))
            }
            _ => {
                let choices = options.into_iter().map(|(chain, saved)| {
                    let (state, more) = if saved {
                        let place = self.elsewhere(chain);
                        let place = place.map_or_else(String::new, |w| format!(" in {}", esc(w)));
                        (" disabled", format!("<small>Already added{place}</small>"))
                    } else if chosen == Some(chain) {
                        (" checked", String::new())
                    } else {
                        ("", String::new())
                    };
                    format!(
                        r#"<label>{}<span>{}{more}</span><input type="radio" name="chain" data-f="chain" value="{}"{state}></label>"#,
                        planet(chain, true, ""),
                        chain.name(),
                        chain.id()
                    )
                });
                format!(
                    r#"<h2 id="which">Which network?</h2><div class="opt" role="radiogroup" aria-labelledby="which">{}</div>"#,
                    choices.collect::<String>()
                )
            }
        };
        let name = if name_fits(&form.name) {
            String::new()
        } else {
            wrong(&explain(&Refused::BadName))
        };
        vec![
            ("address", self.hint("address", address)),
            ("name", self.hint("name", name)),
            ("error", wrong(&form.error)),
        ]
    }
}

pub(crate) fn state(online: bool) -> &'static str {
    if online { "Online" } else { "Offline" }
}

/// What a check sends, to whom and why. The services come from the code that asks them.
fn leaves() -> String {
    let services: String = Chain::ALL
        .into_iter()
        .filter(|chain| checkable(*chain))
        .map(|chain| line(chain.name(), chain.provider()))
        .collect();
    format!(
        r#"<div class="facts"><h3>What leaves your device</h3>{}<dl>{services}</dl>{}</div>"#,
        note(
            "When you check a balance, the service for its network gets the public address and your IP address. It needs them to read the balance, and for Bitcoin the transactions."
        ),
        note("Solana and Monero need a balance file.")
    )
}

fn sample_lead(title: &str) -> String {
    format!(
        r#"{}<h1>{title}</h1><div class="sub">Sample wallet</div>"#,
        back("Back")
    )
}

/// A page with nothing to list. `more` holds the texts and the buttons.
fn blank(title: &str, more: &str) -> String {
    let sketch = planet(Chain::Ethereum, false, "");
    format!(r#"<div class="empty">{sketch}<h1>{title}</h1>{more}</div>"#)
}

/// A wallet without accounts.
fn first(online: bool) -> String {
    let more = format!(
        r#"{}{}<div class="foot">{}{}</div><div class="more">{}{}</div>"#,
        note(if online {
            "Use a public address to see your balances here."
        } else {
            "Add a public address, then open a balance file for it. This wallet is offline."
        }),
        note(NEVER),
        button("go", "#/add", "btn", "Add account"),
        button("sheet", "file", "btn alt", "Open a balance file"),
        button("go", "#/sample", "txt", "Try the sample wallet"),
        button("sheet", "forget", "txt bad", "Forget everything")
    );
    blank("Add your first account", &more)
}

fn unread() -> String {
    let more = format!(
        r#"{}<div class="foot">{}{}</div>{}"#,
        note(
            "The data in this browser is damaged, or another version of Voyager wrote it. We haven’t changed it. Your money isn’t affected."
        ),
        button("reload", "", "btn", "Try again"),
        button("sheet", "forget", "btn alt", "Forget everything"),
        button("go", "#/sample", "txt", "Try the sample wallet")
    );
    blank("We can’t read your saved accounts", &more)
}

fn gone() -> String {
    let more = format!(
        r#"{}<div class="foot">{}</div>"#,
        note("It was removed from this browser, or the link is from another one."),
        button("go", "#/", "btn", "Go to My accounts")
    );
    blank("This account isn’t here", &more)
}

#[cfg(test)]
pub(crate) mod tests;
