//! The transactions of a Bitcoin account. Nobody is asked before somebody agreed, and they are never saved.
use std::collections::BTreeMap;
use voyager_core::Chain;
use voyager_live::{History, Kind, Transaction};

use crate::app::{App, Effect, Job, Sheet};
use crate::identity::Identity;
use crate::pages::asleep;
use crate::reason::Reason;
use crate::store::{Account, Disk};
use crate::text::{
    DAY, Icon, addr, button, clock, date, day, esc, icon, line, named, note, since, symbols, wrong,
};

/// One page of transactions, asked for by one click.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Load {
    pub job: Job,
    /// The last transaction in the list. None asks for the newest ones.
    pub after: Option<String>,
}

/// What is known about one address since somebody agreed to ask for its transactions.
#[derive(Debug, Default)]
pub(crate) struct Activity {
    address: String,
    /// The page on its way, and whether it takes long enough to be mentioned.
    pub(crate) load: Option<(Load, bool)>,
    /// Whether older ones were asked for when it last failed, and why it did.
    failed: Option<(bool, Reason)>,
    /// All pages together. None before the first answer.
    known: Option<History>,
    /// When the newest page came.
    at: u64,
    /// The transaction in the sheet. It stays there if a refresh takes it out of the list.
    shown: Option<Transaction>,
}

impl Activity {
    /// Whether this is about what the account is now. Another tab can forget everything and start again.
    pub(crate) fn fits(&self, account: Option<&Account>) -> bool {
        account.is_some_and(|account| account.address.as_ref() == Some(&self.address))
    }

    /// Gives up what is on its way. False if nothing is left to show, so the question comes again.
    pub(crate) fn stop(&mut self) -> bool {
        self.load = None;
        self.known.is_some() || self.failed.is_some()
    }

    /// Whether this page can go below the list. Nothing may be in it twice.
    fn continues(&self, page: &History) -> bool {
        let known = self.known.iter().flat_map(|known| &known.transactions);
        let mut known = known.map(|one| &one.id);
        !known.any(|id| page.transactions.iter().any(|one| one.id == *id))
    }

    /// The list starts anew with this page.
    fn renew(&mut self, page: History, now: u64) {
        let new = |old: &Transaction| page.transactions.iter().find(|one| one.id == old.id);
        if let Some(new) = self.shown.as_ref().and_then(new) {
            self.shown = Some(new.clone());
        }
        (self.known, self.at) = (Some(page), now);
    }
}

fn word(kind: Kind) -> &'static str {
    match kind {
        Kind::Received => "Received",
        Kind::Sent => "Sent",
        Kind::Internal => "Moved within this address",
    }
}

fn transactions(count: usize, older: &str) -> String {
    let s = if count == 1 { "" } else { "s" };
    format!("{count} {older}transaction{s}")
}

impl<D: Disk> App<D> {
    /// The account on this page, if its transactions can be asked for. Only Bitcoin has them for now.
    fn listed(&self) -> Option<&Account> {
        let account = self.here().filter(|_| !self.route.sample())?;
        (account.chain == Chain::Bitcoin && account.address.is_some()).then_some(account)
    }

    fn activity(&self) -> Option<(&Account, Option<&Activity>)> {
        let account = self.listed()?;
        let activity = self.activities.get(&account.id);
        Some((account, activity.filter(|one| one.fits(Some(account)))))
    }

    /// Whether the question was answered for the account on this page. It comes once until the page is loaded again.
    pub(crate) fn agreed(&self) -> bool {
        self.activity()
            .is_some_and(|(_, activity)| activity.is_some())
    }

    /// The answer to the question is yes.
    pub(crate) fn agree(&mut self) -> Vec<Effect> {
        self.sheet = None;
        self.vault.reload();
        let account = self.listed().filter(|_| self.online());
        let account = account.and_then(|account| Some((account.id, account.address.clone()?)));
        let mut effects = vec![Effect::Draw];
        if let Some((id, address)) = account {
            let activity = Activity {
                address,
                ..Activity::default()
            };
            self.activities.insert(id, activity);
            effects.extend(self.load(false));
        }
        effects
    }

    /// Asks for the newest transactions or for the next older ones, one page at a time.
    pub(crate) fn load(&mut self, older: bool) -> Vec<Effect> {
        // Another tab may have switched the wallet to offline.
        self.vault.reload();
        if !self.online() {
            return Vec::new();
        }
        let Some((account, Some(activity))) = self.activity() else {
            return Vec::new();
        };
        let known = activity.known.as_ref().filter(|known| known.more);
        let last = known.and_then(|known| known.transactions.last());
        let after = last.filter(|_| older).map(|last| last.id.clone());
        if activity.load.is_some() || after.is_some() != older {
            return Vec::new();
        }
        let load = Load {
            job: Job {
                run: self.runs + 1,
                id: account.id,
                chain: account.chain,
                address: activity.address.clone(),
            },
            after,
        };
        self.runs += 1;
        if let Some(activity) = self.activities.get_mut(&load.job.id) {
            activity.load = Some((load.clone(), false));
        }
        vec![Effect::Load(load)]
    }

    /// This page takes a moment, so the section says that it is waiting.
    pub fn loading(&mut self, load: &Load) -> Vec<Effect> {
        if !self.wanted(&load.job) {
            return Vec::new();
        }
        if let Some(activity) = self.activities.get_mut(&load.job.id) {
            activity.load = Some((load.clone(), true));
        }
        if !self.here_in_wallet(load.job.id) {
            return Vec::new();
        }
        let said = format!("Loading transactions of {}", self.name(load.job.id));
        vec![Effect::Progress, Effect::Say(said)]
    }

    pub fn loaded(&mut self, load: &Load, answer: Result<History, Reason>) -> Vec<Effect> {
        if !self.wanted(&load.job) {
            return self.dropped();
        }
        let shown = self.here_in_wallet(load.job.id);
        let (name, now) = (self.name(load.job.id).to_owned(), self.now);
        let Some(activity) = self.activities.get_mut(&load.job.id) else {
            return Vec::new();
        };
        let (older, first) = (load.after.is_some(), activity.known.is_none());
        activity.load = None;
        let answer = answer.and_then(|page| {
            let fits = !older || activity.continues(&page);
            fits.then_some(page).ok_or(Reason::Unknown)
        });
        activity.failed = answer.as_ref().err().map(|why| (older, *why));
        let mut next = None;
        let said = match answer {
            Ok(page) => {
                let count = page.transactions.len();
                next = page.transactions.first().map(|one| one.id.clone());
                match &mut activity.known {
                    Some(known) if older => {
                        known.transactions.extend(page.transactions);
                        known.more = page.more;
                    }
                    _ => activity.renew(page, now),
                }
                match (count, older) {
                    (0, true) => format!("{name} has no older transactions"),
                    (0, false) => format!("{name} has no transactions yet"),
                    (_, true) => format!("{} of {name} loaded", transactions(count, "older ")),
                    (_, false) => format!("{} of {name} loaded", transactions(count, "")),
                }
            }
            Err(_) => format!("We couldn’t load transactions of {name}"),
        };
        if !shown {
            return vec![Effect::Progress];
        }
        // The button that asked is gone or far below now, so the focus goes on to what it brought.
        let asked = if older && activity.failed.is_none() {
            r#"[data-act="older"]"#
        } else if first {
            r#"[data-id="activity"],[data-act="latest"]"#
        } else {
            return vec![Effect::Progress, Effect::Say(said)];
        };
        let next = next.map_or(r#"[data-act="latest"]"#.into(), |id| {
            format!(r#"[data-act="transaction"][data-id="{id}"]"#)
        });
        vec![Effect::Onward(asked, next), Effect::Say(said)]
    }

    /// Opens one transaction of the list.
    pub(crate) fn show(&mut self, id: &str) -> Vec<Effect> {
        let Some((account, Some(activity))) = self.activity() else {
            return Vec::new();
        };
        let (account, known) = (account.id, activity.known.iter());
        let mut all = known.flat_map(|known| &known.transactions);
        let shown = all.find(|one| one.id == id).cloned();
        if shown.is_none() {
            return Vec::new();
        }
        if let Some(activity) = self.activities.get_mut(&account) {
            activity.shown = shown;
        }
        self.open(Sheet::Transaction)
    }

    /// The transaction in the sheet and the list it is from.
    fn shown(&self) -> Option<(&Account, &Transaction, &History)> {
        let (account, activity) = self.activity()?;
        let activity = activity?;
        Some((account, activity.shown.as_ref()?, activity.known.as_ref()?))
    }

    pub(crate) fn copy_id(&self) -> Vec<Effect> {
        let id = self.shown().map(|(_, one, _)| one.id.clone());
        let said = [
            "Transaction ID copied",
            "Select the transaction ID to copy it",
        ];
        id.map(|id| Effect::Copy(id, said)).into_iter().collect()
    }

    /// What it did to the balance, with its sign.
    fn change_of(&self, one: &Transaction, symbol: &str) -> String {
        let sign = match one.kind {
            _ if one.amount == "0" => "",
            Kind::Received => "+",
            Kind::Sent | Kind::Internal => "−",
        };
        sign.to_owned() + &self.money(&one.amount, symbol)
    }

    fn see_row(&self, one: &Transaction, symbol: &str) -> String {
        let (sign, when) = match one.block {
            None => (Icon::Wait, "Waiting for confirmation".into()),
            Some((_, time)) => {
                let sign = match one.kind {
                    Kind::Received => Icon::Receive,
                    Kind::Sent => Icon::Send,
                    Kind::Internal => Icon::Within,
                };
                // The heading above says the day. Whoever goes from button to button doesn't hear it.
                let day = format!(r#"<span class="sr">{}, </span>"#, day(time));
                (sign, day + &clock(time))
            }
        };
        let body = format!(
            r#"<span class="token" aria-hidden="true">{}</span><span><b>{}</b><small>{when}</small></span><b>{}</b>"#,
            icon(sign),
            word(one.kind),
            self.change_of(one, symbol)
        );
        format!("<li>{}</li>", button("transaction", &one.id, "tx", &body))
    }

    /// The ones that wait for a block, and then day by day.
    fn see_list(&self, all: &[Transaction], symbol: &str) -> String {
        let (mut waiting, mut days) = (String::new(), BTreeMap::<u64, String>::new());
        for one in all {
            // Blocks follow each other, but their clocks can be a little off. A day is there once all the same.
            let rows = match one.block {
                None => &mut waiting,
                Some((_, time)) => days.entry(time / DAY).or_default(),
            };
            *rows += &self.see_row(one, symbol);
        }
        let mut list = String::new();
        if !waiting.is_empty() {
            list += &format!("<ul>{waiting}</ul>");
        }
        for (number, rows) in days.iter().rev() {
            let day = day(number * DAY);
            list += &format!(r#"<h3 class="day">{day}</h3><ul>{rows}</ul>"#);
        }
        list
    }

    /// The section on the page of an account, or nothing if it has none.
    pub(crate) fn see_activity(&self) -> String {
        let Some((account, activity)) = self.activity() else {
            return String::new();
        };
        let provider = account.chain.provider();
        let foot = |button: String| format!(r#"<div class="foot">{button}</div>"#);
        let show = |label: &str| button("sheet", "activity", "btn alt", label);
        if !self.online() {
            let text = note("This wallet is offline, so transactions can’t be loaded.");
            return format!("<h2>Activity</h2>{text}");
        }
        let Some(activity) = activity else {
            return format!("<h2>Activity</h2>{}", foot(show("Show transactions")));
        };
        // Whether the page that takes a while has older ones.
        let slow = activity.load.as_ref().filter(|(_, slow)| *slow);
        let slow = slow.map(|(load, _)| load.after.is_some());
        // What went wrong, and the button that asks for the newest or for older ones. A refresh starts the list anew, so
        // neither can be pressed while the other is on its way.
        let ask = |older: bool, class: &str, label: &str, what: &str| {
            let act = if older { "older" } else { "latest" };
            let failed = activity.failed.filter(|(which, _)| *which == older);
            let (why, button) = match failed.filter(|_| slow != Some(older)) {
                Some((_, why)) => (
                    wrong(&format!(
                        "We couldn’t load the {what}.{}",
                        why.text(account.chain)
                    )),
                    named(&format!("Try again, {what}"), act, "", class, "Try again"),
                ),
                None => (String::new(), button(act, "", class, label)),
            };
            let button = if slow.is_some() {
                asleep(button)
            } else {
                button
            };
            (why, button)
        };
        let Some(known) = &activity.known else {
            let body = if slow.is_some() {
                note(&format!("Loading from {provider}…")) + &foot(asleep(show("Loading…")))
            } else if activity.failed.is_some() {
                let (why, again) = ask(false, "btn alt", "", "transactions");
                why + &foot(again)
            } else {
                foot(show("Show transactions"))
            };
            return format!("<h2>Activity</h2>{body}");
        };
        let all = &known.transactions;
        let end = if known.more {
            let label = match slow {
                Some(true) => "Loading…",
                _ => "Load older transactions",
            };
            let (why, older) = ask(true, "btn alt", label, "older transactions");
            why + &foot(older)
        } else if all.is_empty() {
            note("No transactions yet.")
        } else {
            note("No older transactions.")
        };
        let label = match slow {
            Some(false) => "Refreshing…",
            _ => "Refresh",
        };
        let (why, refresh) = ask(false, "txt", label, "latest transactions");
        let time = since(activity.at, self.now);
        let only = if all.is_empty() {
            String::new()
        } else {
            note("Only this address. Change that went to another address counts as sent.")
        };
        format!(
            r#"<div class="section-title"><h2>Activity</h2>{refresh}</div>{}{why}{}{end}{only}"#,
            note(&format!("Loaded {time} from {provider}")),
            self.see_list(all, symbols(account.chain)[0])
        )
    }

    /// The question before the first request: who it is about, and its text.
    pub(crate) fn ask_activity(&self) -> Option<(&Account, Identity, String)> {
        let account = self.listed().filter(|_| self.online())?;
        let text = format!(
            "Voyager asks {} for the transactions of this address. They see the public address and your IP address, now and when you load older ones or refresh.",
            account.chain.provider()
        );
        Some((account, self.identity(account.id)?, text))
    }

    pub(crate) fn see_transaction(&self) -> Option<(String, String)> {
        let (account, one, known) = self.shown()?;
        let (symbol, provider) = (symbols(account.chain)[0], account.chain.provider());
        let (time, confirmations) = match one.block {
            Some((height, time)) => {
                let tip = known.tip.unwrap_or(height).max(height);
                (date(time), (tip - height + 1).to_string())
            }
            None => ("Waiting for confirmation".into(), "None yet".into()),
        };
        let payer = match one.kind {
            // New coins have no sender and pay no fee.
            _ if one.fee == "0" => "",
            _ if one.paid => "Included in the amount",
            Kind::Received => "Paid by the sender",
            Kind::Sent | Kind::Internal => "For the whole transaction",
        };
        let fee = format!("{}<small>{payer}</small>", self.money(&one.fee, symbol));
        let id = esc(&one.id);
        let body = format!(
            r#"<p class="big">{}</p><dl>{}{}{}</dl><h3>Transaction ID</h3>{}{}<a class="btn alt" target="_blank" rel="noopener noreferrer" href="https://{provider}/tx/{id}">Open on {provider}</a>{}"#,
            self.change_of(one, symbol),
            line("Time", &time),
            line("Confirmations when loaded", &confirmations),
            line("Network fee", &fee),
            addr(&one.id),
            button(
                "copy-id",
                "",
                "btn",
                &format!("{}Copy transaction ID", icon(Icon::Copy))
            ),
            note(&format!(
                "It opens in a new tab. {provider} then sees your IP address and which transaction you look at."
            ))
        );
        Some((word(one.kind).into(), body))
    }
}

#[cfg(test)]
pub(crate) mod tests;
