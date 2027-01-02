//! What lies above a page: choices, questions, addresses and files. A sheet on phones, a dialog or menu on wide screens.
use std::collections::BTreeMap;
use voyager_core::{Balance, Chain};
use voyager_drawing::qr;

use crate::app::{App, Sheet};
use crate::identity::Identity;
use crate::pages::{dated, field, needs_file, sign, state};
use crate::store::{Account, Disk, MAX_WALLETS, Reading, Refused, in_future};
use crate::text::{
    Icon, addr, button, coin, coins, date, esc, icon, line, named, note, planet, symbols, wrong,
};

pub struct Panel {
    /// A menu that hangs from its button on wide screens.
    pub menu: bool,
    /// The panel for balance files moves. All others fade.
    pub slides: bool,
    pub html: String,
}

/// One line of a list to choose from.
fn item(act: &str, id: impl std::fmt::Display, body: &str, chosen: bool) -> String {
    let tick = if chosen {
        icon(Icon::Ok)
    } else {
        String::new()
    };
    let item = button(act, id, "item", &format!("{body}{tick}"));
    if chosen {
        item.replacen('>', r#" aria-current="true">"#, 1)
    } else {
        item
    }
}

/// The names of accounts below each other. A screen reader hears all three parts of each.
fn names<'a>(all: impl Iterator<Item = &'a Identity>) -> String {
    let one = |who: &Identity| {
        let (whole, twin) = (esc(&who.to_string()), who.if_twin());
        format!(
            r#"<li><span aria-hidden="true">{}{twin}</span><span class="sr">{whole}</span></li>"#,
            who.name()
        )
    };
    format!("<ul>{}</ul>", all.map(one).collect::<String>())
}

/// A question with the button that goes ahead and one that doesn't.
fn ask(text: &str, go: String) -> String {
    format!("{text}{go}{}", button("close", "", "btn alt", "Cancel"))
}

/// Who runs a service. `ethereum-rpc.publicnode.com` and `polygon-bor-rpc.publicnode.com` are one.
fn owner(service: &str) -> &str {
    let dot = service.rmatch_indices('.').nth(1);
    dot.map_or(service, |(at, _)| &service[at + 1..])
}

/// Below a heading that names an account: which one it is.
fn place(who: &Identity) -> String {
    format!(r#"<div class="nm">{}</div>"#, who.place())
}

/// Below the heading wherever the sample wallet offers its addresses.
const MADE_UP: &str = r#"<p class="note made">These addresses are made up.</p>"#;

fn code(address: &str) -> String {
    let Some(code) = qr(address) else {
        return String::new();
    };
    let mut path = String::new();
    for (row, modules) in code.dark.chunks(code.size).enumerate() {
        for (column, _) in modules.iter().enumerate().filter(|(_, dark)| **dark) {
            path += &format!("M{column} {row}h1v1h-1z");
        }
    }
    let side = code.size + 8;
    format!(
        r##"<svg class="qr" role="img" aria-label="QR code of the address below" viewBox="-4 -4 {side} {side}" shape-rendering="crispEdges"><path fill="#fff" d="M-4 -4h{side}v{side}h-{side}z"/><path d="{path}"/></svg>"##
    )
}

impl<D: Disk> App<D> {
    /// The open sheet, or nothing if there is none or what it was about is gone.
    pub fn panel(&self) -> Option<Panel> {
        let sheet = self.sheet?;
        // The button that leads to the step before.
        let mut from = ("", "");
        // What the heading is about in full, if it doesn't say enough itself.
        let mut about = String::new();
        let (title, body) = match sheet {
            Sheet::Accounts => {
                let (here, all) = (self.here()?.id, self.accounts().iter());
                let all = self.choices(all, "pick", "", "Choose", Some(here));
                ("Choose account".into(), all)
            }
            Sheet::Networks => {
                let one = |chain: Option<Chain>| {
                    let id = chain.map_or("", Chain::id);
                    let name = chain.map_or("All networks", Chain::name);
                    let sign = chain
                        .map(|chain| planet(chain, true, ""))
                        .unwrap_or_default();
                    item(
                        "network",
                        id,
                        &format!("{sign}{name}"),
                        self.network() == chain,
                    )
                };
                let networks = self.networks().into_iter().map(Some);
                let all = std::iter::once(None).chain(networks).map(one).collect();
                ("Filter by network".into(), all)
            }
            Sheet::Receive => ("Receive".into(), self.see_receive()),
            Sheet::Code(id) => {
                let account = self.account(id)?;
                if self.route.top() {
                    from = ("sheet", "receive");
                }
                let title = format!("Receive on {}", account.chain.name());
                (title, self.see_code(account)?)
            }
            Sheet::Check(id) => {
                let account = self.account(id);
                let account = account.filter(|account| self.online() && account.checkable())?;
                let who = self.identity(id)?;
                let which = if who.twin() {
                    place(&who)
                } else {
                    String::new()
                };
                about = format!("Check {who}?");
                let text = format!(
                    "Voyager asks {} for the balance on {}. They see the public address and your IP address.",
                    account.chain.provider(),
                    account.chain.name()
                );
                let label = format!("Check balance for {who}");
                let go = named(&label, "check", id, "btn", "Check balance");
                (
                    format!("Check {}?", esc(&account.name)),
                    ask(&(which + &note(&text)), go),
                )
            }
            Sheet::CheckAll => self.ask_all()?,
            Sheet::File(origin) => self.see_file(origin)?,
            Sheet::Older(id) => {
                from = ("preview", "");
                self.see_older(id)?
            }
            Sheet::Rename => {
                self.here()?;
                let field = field("rename", "Account name", "", &self.rename.name);
                let body = format!(
                    r#"<form data-form="rename" novalidate>{field}<div data-h="rename" aria-live="polite"></div><button class="btn">Save name</button></form>"#
                );
                ("Rename account".into(), body)
            }
            Sheet::Remove => {
                let account = self.here()?;
                let who = self.identity(account.id)?;
                about = format!("Remove {who}?");
                let again = match account.address {
                    Some(_) => "",
                    None => " To see it again, you need its balance file.",
                };
                let text = format!(
                    "This removes the account from Voyager. Your money stays where it is.{again}"
                );
                let label = format!("Remove account, {who}");
                let go = named(&label, "remove", "", "btn red", "Remove account");
                (
                    format!("Remove {}?", esc(&account.name)),
                    ask(&(place(&who) + &note(&text)), go),
                )
            }
            Sheet::Activity => {
                let (account, who, text) = self.ask_activity()?;
                let which = if who.twin() {
                    place(&who)
                } else {
                    String::new()
                };
                let label = format!("Show transactions of {who}");
                about = format!("{label}?");
                let go = named(&label, "activity", "", "btn", "Show transactions");
                (
                    format!("Show transactions of {}?", esc(&account.name)),
                    ask(&(which + &note(&text)), go),
                )
            }
            Sheet::Transaction => self.see_transaction()?,
            Sheet::Forget => {
                let text = "This removes all wallets with their accounts and balances from this browser. Your money stays where it is. To see it again, you have to add the accounts again.";
                let go = button("forget", "", "btn red", "Forget everything");
                ("Forget everything?".into(), ask(&note(text), go))
            }
            Sheet::Reveal(id) => {
                let text = "The sample fee calculator shows the amount, fee and remaining balance.";
                let go = button("send", id, "btn", "Show amounts and continue");
                ("Show amounts?".into(), ask(&note(text), go))
            }
            Sheet::From => {
                let (all, now) = (self.receivers(), self.send.id());
                let all = self.choices(all, "from", "", "Send from", Some(now));
                ("Send from".into(), all)
            }
            Sheet::Coin => {
                let all = symbols(self.send.from.chain).iter();
                let all = all.map(|symbol| {
                    let text = self.send.balance(symbol);
                    item("symbol", symbol, &text, *symbol == self.send.symbol)
                });
                ("Choose coin".into(), all.collect::<String>())
            }
            Sheet::Wallets => ("Wallets".into(), self.see_wallets()),
            Sheet::Wallet => {
                if self.route.top() {
                    from = ("sheet", "wallets");
                }
                ("Wallet settings".into(), self.see_settings()?)
            }
            Sheet::RemoveWallet => {
                from = ("sheet", "wallet");
                let wallet = self.opened()?;
                let about = match wallet.accounts.len() {
                    0 => "This removes the wallet from Voyager. It has no accounts.".into(),
                    1 => "This removes the wallet and its 1 account from Voyager.".into(),
                    count => {
                        format!("This removes the wallet and its {count} accounts from Voyager.")
                    }
                };
                let files = wallet.accounts.iter().any(|a| a.address.is_none());
                let files = if files {
                    " To see an account without an address again, you need its balance file."
                } else {
                    ""
                };
                let text = format!("{about} Your money stays where it is.{files}");
                let go = button("remove-wallet", "", "btn red", "Remove wallet");
                (
                    format!("Remove {}?", esc(&wallet.name)),
                    ask(&note(&text), go),
                )
            }
        };
        let back = if from.0.is_empty() {
            String::new()
        } else {
            named("Back", from.0, from.1, "bk2", &icon(Icon::Back))
        };
        let close = named("Close", "close", "", "", &icon(Icon::Close));
        if !about.is_empty() {
            about = format!(r#" aria-label="{}""#, esc(&about));
        }
        Some(Panel {
            menu: sheet == Sheet::Networks,
            slides: matches!(sheet, Sheet::File(_) | Sheet::Older(_)),
            html: format!(
                r#"<div class="grab"></div><div class="hd">{back}<h2 id="sheet"{about}>{title}</h2>{close}</div><div class="sheetbody">{body}</div>"#
            ),
        })
    }

    fn see_wallets(&self) -> String {
        let one = |wallet: &crate::store::Wallet| {
            let count = wallet.accounts.len();
            let s = if count == 1 { "" } else { "s" };
            let body = format!(
                r#"<div class="nm"><b>{}</b><small>{count} account{s} · {}</small></div>"#,
                esc(&wallet.name),
                state(wallet.online)
            );
            item("wallet", wallet.id, &body, wallet.id == self.vault.open)
        };
        let wallets = &self.vault.store.wallets;
        let all: String = wallets.iter().map(one).collect();
        let new = if wallets.len() < MAX_WALLETS {
            button("go", "#/new-wallet", "btn", "New wallet")
        } else {
            note(&crate::app::explain(&Refused::ManyWallets))
        };
        let settings = button("sheet", "wallet", "btn alt", "Wallet settings");
        format!("{all}{new}{settings}")
    }

    fn see_settings(&self) -> Option<String> {
        self.opened()?;
        let field = field("wallet", "Wallet name", "", &self.wallet.name);
        let remove = if self.vault.store.wallets.len() > 1 {
            button("sheet", "remove-wallet", "txt bad", "Remove wallet")
        } else {
            note("This is your only wallet. Forget everything removes it.")
                + &button("sheet", "forget", "txt bad", "Forget everything")
        };
        Some(format!(
            r#"<form data-form="wallet" novalidate>{field}{}<div data-h="wallet" role="alert"></div><button class="btn">Save</button></form>{remove}"#,
            self.choice()
        ))
    }

    /// Accounts to choose from, always with all three parts. `what` starts their names for screen readers.
    fn choices<'a>(
        &self,
        all: impl IntoIterator<Item = &'a Account>,
        act: &str,
        to: &str,
        what: &str,
        now: Option<u32>,
    ) -> String {
        let known = self.identities();
        let one = |account: &Account| {
            let (id, who) = (account.id, &known[&account.id]);
            let row = sign(account, who, &who.place());
            let label = format!(r#" aria-label="{}">"#, esc(&format!("{what} {who}")));
            item(act, format!("{to}{id}"), &row, now == Some(id)).replacen('>', &label, 1)
        };
        all.into_iter().map(one).collect()
    }

    fn see_receive(&self) -> String {
        let mut all: Vec<_> = self.receivers().collect();
        all.sort_by_key(|account| account.chain.name());
        let what = "Show address and QR code for";
        self.made_up().to_owned() + &self.choices(all, "sheet", "code/", what, None)
    }

    fn made_up(&self) -> &'static str {
        if self.route.sample() { MADE_UP } else { "" }
    }

    fn see_code(&self, account: &Account) -> Option<String> {
        let address = account.address.as_ref()?;
        let label = format!("Copy address for {}", self.identity(account.id)?);
        // Nobody should pay into a made-up address, so there it doesn't say what to send.
        let warning = if self.route.sample() {
            String::new()
        } else {
            let (coins, chain) = (symbols(account.chain).join(" or "), account.chain.name());
            let on = if coins == chain {
                String::new()
            } else {
                format!(" on {chain}")
            };
            format!("Only send {coins}{on} to this address. Anything else could be lost.")
        };
        Some(format!(
            r#"{}<div class="c"><b>{}</b>{}{}</div>{}{}"#,
            self.made_up(),
            esc(&account.name),
            code(address),
            addr(address),
            wrong(&warning),
            named(
                &label,
                "copy",
                account.id,
                "btn",
                &format!("{}Copy address", icon(Icon::Copy))
            )
        ))
    }

    /// Names every service and what it will learn before anything is sent.
    fn ask_all(&self) -> Option<(String, String)> {
        let count = self.checkable().count();
        if count == 0 {
            return None;
        }
        // Not what is on screen: only the open wallet is ever checked.
        let wallet = self.opened()?;
        let known = crate::identity::identities(&wallet.accounts);
        let (mut services, mut owners) = (String::new(), BTreeMap::new());
        for chain in Chain::ALL {
            let asked = self.checkable().filter(|account| account.chain == chain);
            let asked: Vec<_> = asked.map(|account| &known[&account.id]).collect();
            if !asked.is_empty() {
                let counts: &mut Vec<_> = owners.entry(owner(chain.provider())).or_default();
                counts.push(asked.len());
                services += &line(chain.provider(), &names(asked.into_iter()));
            }
        }
        let mut linked = String::new();
        if owners
            .values()
            .any(|counts| counts.iter().sum::<usize>() > 1)
        {
            linked += " A service that is asked about several accounts can tell that they belong together.";
        }
        for (owner, _) in owners.iter().filter(|(_, counts)| counts.len() > 1) {
            linked += &format!(" All names ending in {owner} belong to one service.");
        }
        let accounts = wallet.accounts.iter();
        let left = accounts.filter(|account| !account.checkable());
        let mut left = left.map(|account| &known[&account.id]).peekable();
        let left = if left.peek().is_none() {
            String::new()
        } else {
            let left = line("Not included", &names(left));
            format!("<dl>{left}</dl>{}", note("Use a balance file for these."))
        };
        let text = format!(
            "<dl>{services}</dl>{}{left}",
            note(&format!(
                "Voyager asks these services for the balances. Each one sees the addresses it’s asked about and your IP address.{linked}"
            ))
        );
        let label = if count == 1 {
            "Check 1 account".into()
        } else {
            format!("Check {count} accounts")
        };
        let go = button("check-all", "", "btn", &label);
        Some((format!("{label}?"), ask(&text, go)))
    }

    fn see_file(&self, origin: Option<u32>) -> Option<(String, String)> {
        let origin = match origin {
            Some(id) => Some(self.account(id)?),
            None => None,
        };
        let choose = |class: &str, label: &str| button("pick-file", "", class, label);
        let form = &self.file;
        let Some(file) = &form.snapshot else {
            let what = match origin {
                Some(account) => needs_file(account.chain, account.address.is_some()),
                None => "Run <b>voyager snapshot</b> on your computer to get a balance file. It holds a network, amounts and a time, but no address. Voyager reads it in this browser and doesn’t upload it.".into(),
            };
            return Some(if form.error.is_empty() {
                let body = note(&what) + &choose("btn", "Choose a file");
                ("Open a balance file".into(), body)
            } else {
                let body = wrong(&form.error) + &choose("btn", "Choose another file");
                ("Cannot open this file".into(), body)
            });
        };
        let mut lines: String = coins(&file.balances)
            .map(|(symbol, amount)| line(symbol, &self.money(amount, symbol)))
            .collect();
        if let Some(ready) = file.balances.iter().find(|b| b.symbol == "XMR unlocked") {
            lines += &line("Ready to spend", &coin(&ready.amount, "XMR", self.hidden()));
        }
        let facts = note(&dated("Reported", file.observed_at, self.now));
        let choice = if let Some(account) = origin {
            let who = self.identity(account.id)?;
            let go = format!("Use it for {}", esc(&account.name));
            format!(
                "{}{}{}",
                note("Nothing in the file says whose balance it is."),
                sign(account, &who, &who.place()),
                named(
                    &format!("Use it for {who}"),
                    "attach",
                    account.id,
                    "btn",
                    &go
                )
            )
        } else {
            let (fits, what) = (self.on(Some(file.chain)), "Use balance file for");
            let fits = self.choices(fits, "attach", "", what, None);
            let text = if fits.is_empty() {
                String::new()
            } else {
                note("Open as a new account or update a matching account.")
            };
            let new = button("attach", "", "btn", "New account without an address");
            format!("{text}{new}{fits}")
        };
        let again = if form.error.is_empty() {
            String::new()
        } else {
            wrong(&form.error)
        };
        let title = format!("{} balance", file.chain.name());
        Some((title, format!("<dl>{lines}</dl>{facts}{again}{choice}")))
    }

    /// Both balances with their dates, before a file that is older or has a wrong date takes the place of what is known.
    fn see_older(&self, id: u32) -> Option<(String, String)> {
        let account = self.account(id)?;
        let file = Reading::from(self.file.snapshot.clone()?);
        let known = account.reading.as_ref();
        let known = known.filter(|known| file.doubtful(known, self.now))?;
        let [title, keep, take] = if in_future(file.observed_at, self.now) {
            [
                "Date in the future",
                "Keep current balance",
                "Use this file",
            ]
        } else {
            ["This file is older", "Keep newer balance", "Use older file"]
        };
        let who = self.identity(id)?;
        let one = |what: String, time: u64, balances: &[Balance]| {
            let mut lines: String = coins(balances)
                .map(|(symbol, amount)| format!("<div>{}</div>", self.money(amount, symbol)))
                .collect();
            if let Some(ready) = balances.iter().find(|b| b.symbol == "XMR unlocked") {
                let ready = self.money(&ready.amount, "XMR");
                lines += &format!("<div>{ready} ready to spend</div>");
            }
            let when = date(time);
            format!(
                r#"<div class="reading"><div class="nm">{what}</div><p>{when}</p>{lines}</div>"#
            )
        };
        let body = format!(
            "{}{}{}{}",
            one(
                who.name() + &who.place(),
                known.observed_at,
                &known.balances
            ),
            one(
                "<b>Balance file</b>".into(),
                file.observed_at,
                &file.balances
            ),
            named(&format!("{keep} for {who}"), "close", "", "btn", keep),
            named(&format!("{take} for {who}"), "replace", id, "btn alt", take)
        );
        Some((title.into(), body))
    }
}

#[cfg(test)]
mod tests;
