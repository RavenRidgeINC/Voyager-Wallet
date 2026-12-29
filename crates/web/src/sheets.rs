//! What lies above a page: choices, questions, addresses and files. A sheet on phones, a dialog or menu on wide screens.
use voyager_core::{Balance, Chain};
use voyager_drawing::qr;

use crate::app::{App, Sheet};
use crate::pages::{dated, field, identity, needs_file};
use crate::store::{Account, Disk, Reading, in_future};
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

/// A question with the button that goes ahead and one that doesn't.
fn ask(text: &str, go: String) -> String {
    format!("{text}{go}{}", button("close", "", "btn alt", "Cancel"))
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
        let (title, body) = match sheet {
            Sheet::Accounts => {
                let here = self.here()?.id;
                let all = self.accounts().iter();
                let all = all.map(|a| item("pick", a.id, &identity(a), a.id == here));
                ("Choose account".into(), all.collect())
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
                let account = self.account(id).filter(|account| account.checkable())?;
                let text = format!(
                    "Voyager asks {} for the balance on {}. They see the public address and your IP address.",
                    account.chain.provider(),
                    account.chain.name()
                );
                let go = button("check", id, "btn", "Check balance");
                (
                    format!("Check {}?", esc(&account.name)),
                    ask(&note(&text), go),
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
                let again = match account.address {
                    Some(_) => "",
                    None => " To see it again, you need its balance file.",
                };
                let text = format!(
                    "This removes the account from Voyager. Your money stays where it is.{again}"
                );
                let go = button("remove", "", "btn red", "Remove account");
                (
                    format!("Remove {}?", esc(&account.name)),
                    ask(&note(&text), go),
                )
            }
            Sheet::Forget => {
                let text = "This removes all accounts and their balances from this browser. Your money stays where it is. To see it again, you have to add the accounts again.";
                let go = button("forget", "", "btn red", "Forget everything");
                ("Forget everything?".into(), ask(&note(text), go))
            }
            Sheet::Reveal(id) => {
                let text = "The sample fee calculator shows the amount, fee and remaining balance.";
                let go = button("send", id, "btn", "Show amounts and continue");
                ("Show amounts?".into(), ask(&note(text), go))
            }
            Sheet::From => {
                let all = self.receivers();
                let all = all.map(|a| item("from", a.id, &identity(a), a.id == self.send.id()));
                ("Send from".into(), all.collect())
            }
            Sheet::Coin => {
                let all = symbols(self.send.from.chain).iter();
                let all = all.map(|symbol| {
                    let text = self.send.balance(symbol);
                    item("symbol", symbol, &text, *symbol == self.send.symbol)
                });
                ("Choose coin".into(), all.collect::<String>())
            }
        };
        let back = if from.0.is_empty() {
            String::new()
        } else {
            named("Back", from.0, from.1, "bk2", &icon(Icon::Back))
        };
        let close = named("Close", "close", "", "", &icon(Icon::Close));
        Some(Panel {
            menu: sheet == Sheet::Networks,
            slides: matches!(sheet, Sheet::File(_) | Sheet::Older(_)),
            html: format!(
                r#"<div class="grab"></div><div class="hd">{back}<h2 id="sheet">{title}</h2>{close}</div><div class="sheetbody">{body}</div>"#
            ),
        })
    }

    fn see_receive(&self) -> String {
        let mut all: Vec<_> = self.receivers().collect();
        all.sort_by_key(|account| account.chain.name());
        let rows = all.into_iter().map(|account| {
            let (id, code) = (account.id, format!("code/{}", account.id));
            format!(
                r#"<div class="pair">{}{}{}</div>"#,
                item("sheet", &code, &identity(account), false),
                named(
                    &format!("Copy address of {}", account.name),
                    "copy",
                    id,
                    "",
                    &icon(Icon::Copy)
                ),
                named(
                    &format!("QR code of {}", account.name),
                    "sheet",
                    &code,
                    "",
                    &icon(Icon::Qr)
                )
            )
        });
        self.made_up().to_owned() + &rows.collect::<String>()
    }

    fn made_up(&self) -> &'static str {
        if self.route.sample() { MADE_UP } else { "" }
    }

    fn see_code(&self, account: &Account) -> Option<String> {
        let address = account.address.as_ref()?;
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
            button(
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
        let (mut services, mut linked) = (String::new(), "");
        for chain in Chain::ALL {
            let names = self.checkable().filter(|account| account.chain == chain);
            let names: Vec<_> = names.map(|account| esc(&account.name)).collect();
            if names.len() > 1 {
                linked = " A service that is asked about several accounts can tell that they belong together.";
            }
            if !names.is_empty() {
                services += &line(chain.provider(), &names.join(", "));
            }
        }
        let accounts = self.vault.store.accounts.iter();
        let left = accounts.filter(|account| !account.checkable());
        let left: Vec<_> = left.map(|account| esc(&account.name)).collect();
        let left = if left.is_empty() {
            String::new()
        } else {
            let names = left.join(", ");
            note(&format!(
                "Not included: {names}. Use a balance file for that."
            ))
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
            let label = format!("Use it for {}", esc(&account.name));
            note("Nothing in the file says whose balance it is.")
                + &button("attach", account.id, "btn", &label)
        } else {
            let fits = self.on(Some(file.chain));
            let fits = fits.map(|account| item("attach", account.id, &identity(account), false));
            let fits: String = fits.collect();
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
        let account = self.saved(id)?;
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
        let one = |label: &str, time: u64, balances: &[Balance]| {
            let mut lines: String = coins(balances)
                .map(|(symbol, amount)| format!("<div>{}</div>", self.money(amount, symbol)))
                .collect();
            if let Some(ready) = balances.iter().find(|b| b.symbol == "XMR unlocked") {
                let ready = self.money(&ready.amount, "XMR");
                lines += &format!("<div>{ready} ready to spend</div>");
            }
            let when = date(time);
            format!(r#"<div class="reading"><b>{label}</b><p>{when}</p>{lines}</div>"#)
        };
        let body = format!(
            "{}{}{}{}",
            one(&esc(&account.name), known.observed_at, &known.balances),
            one("Balance file", file.observed_at, &file.balances),
            button("close", "", "btn", keep),
            button("replace", id, "btn alt", take)
        );
        Some((title.into(), body))
    }
}

#[cfg(test)]
mod tests;
