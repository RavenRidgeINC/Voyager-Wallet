//! The sample wallet. Accounts, amounts and prices are made up, and Send only works out the fee.
use voyager_core::{Chain, Preview, SAMPLE_ACCOUNTS, SampleAccount, demo, fee, most, preview};
use voyager_formats::{Likeness, Problem, compare, inspect, normalize};

use crate::app::{App, compact};
use crate::pages::field;
use crate::store::{Account, Disk, Reading, Source};
use crate::text::{
    Icon, addr, addr_marked, button, coin, coins, esc, icon, line, note, planet, symbols, wrong,
};

/// Numbered from one. Their balances have no time, because nobody ever read them.
pub fn accounts() -> Vec<Account> {
    let numbered = (1..).zip(&SAMPLE_ACCOUNTS);
    let account = |(id, account): (u32, &SampleAccount)| Account {
        id,
        name: account.name.into(),
        chain: account.chain,
        address: (!account.address.is_empty()).then(|| account.address.into()),
        reading: Some(Reading {
            source: Source::File,
            observed_at: 0,
            balances: demo(account.chain),
        }),
        failed: false,
    };
    numbered.map(account).collect()
}

/// Addresses that pass the checks and belong to nobody we know of. Only for trying things out.
fn sample_payee(chain: Chain) -> &'static str {
    match chain {
        Chain::Bitcoin => "bc1qsamplepayeeqqqqqqqqqqqqqqqqqqqqqrxurnq",
        Chain::Solana => "FriendSampLe1111111111111111111111111111111",
        Chain::Near => "sample-friend.near",
        _ => "0x0000000000000000000000000000000000000b0b",
    }
}

/// What a scammer would make of it: the same ends with another middle.
fn fake_payee(chain: Chain) -> String {
    let real = sample_payee(chain);
    if chain == Chain::Near {
        return real.replacen('i', "l", 1);
    }
    let middle = real.len() / 2;
    format!("{}a7{}", &real[..middle], &real[middle + 2..])
}

#[derive(Clone, Debug)]
pub struct SendForm {
    pub from: &'static SampleAccount,
    pub symbol: &'static str,
    pub to: String,
    pub amount: String,
    /// The one address the person vouched for. Any other address has to be confirmed again.
    sure: String,
    tried_to: bool,
    tried_amount: bool,
}

impl Default for SendForm {
    fn default() -> Self {
        Self::new(1)
    }
}

/// What the text in the To field turned out to be.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Recipient {
    Missing,
    /// The account the transfer would come from.
    Own,
    Wrong(String),
    Fine(String),
    /// Looks like the second address, which the person knows, and isn't.
    Lookalike(String, &'static str),
}

/// Everything the review page shows.
#[derive(Debug)]
pub struct Review {
    pub to: String,
    pub preview: Preview,
}

impl SendForm {
    /// From this account, or the first one if it can't send.
    pub fn new(id: u32) -> Self {
        let from = (1..).zip(&SAMPLE_ACCOUNTS).find(|(other, _)| *other == id);
        let from = from.map(|(_, account)| account);
        let from = from.filter(|account| !account.address.is_empty());
        let from = from.unwrap_or(&SAMPLE_ACCOUNTS[0]);
        let coins = symbols(from.chain);
        // Spending is short of ETH for this fee. That is the case worth seeing.
        let coin = if from.chain == Chain::Base {
            coins.last()
        } else {
            coins.first()
        };
        Self {
            from,
            symbol: coin.copied().unwrap_or_default(),
            to: String::new(),
            amount: String::new(),
            sure: String::new(),
            tried_to: false,
            tried_amount: false,
        }
    }

    /// The number of the account in this wallet.
    pub fn id(&self) -> u32 {
        let at = SAMPLE_ACCOUNTS.iter().zip(1..);
        at.filter(|(account, _)| *account == self.from)
            .map(|(_, id)| id)
            .sum()
    }

    pub fn enter_to(&mut self, text: String, pasted: bool) {
        self.to = text;
        self.tried_to = pasted;
    }

    pub fn enter_amount(&mut self, text: String) {
        self.amount = text;
        self.tried_amount = false;
    }

    /// Mistakes are named once somebody has left the field.
    pub fn leave(&mut self, field: &str) {
        match field {
            "to" => self.tried_to = !self.to.trim().is_empty(),
            _ => self.tried_amount = !self.amount.is_empty(),
        }
    }

    pub fn pick(&mut self, symbol: &str) {
        let known = symbols(self.from.chain);
        if let Some(symbol) = known.iter().find(|known| **known == symbol) {
            self.symbol = symbol;
            self.amount.clear();
            self.tried_amount = false;
        }
    }

    pub fn confirm(&mut self, checked: bool) {
        self.sure = if checked {
            self.address()
        } else {
            String::new()
        };
    }

    pub fn fill(&mut self, fake: bool) -> String {
        self.to = if fake {
            fake_payee(self.from.chain)
        } else {
            sample_payee(self.from.chain).to_owned()
        };
        self.tried_to = true;
        self.to.clone()
    }

    pub fn send_all(&mut self) -> String {
        self.amount = most(self.from.chain, self.symbol).unwrap_or_default();
        self.tried_amount = true;
        self.amount.clone()
    }

    fn address(&self) -> String {
        compact(self.from.chain, &self.to)
    }

    pub fn recipient(&self) -> Recipient {
        let (chain, own, to) = (self.from.chain, self.from.address, self.address());
        if to.is_empty() {
            return Recipient::Missing;
        }
        if compare(chain, own, &to) == Likeness::Same {
            return Recipient::Own;
        }
        // The made-up lookalike of a Bitcoin address has no valid checksum.
        let made_up = || (fake_payee(chain) == to).then(|| to.clone());
        let Some(to) = normalize(chain, &to).or_else(made_up) else {
            let found = inspect(&self.to);
            let network = chain.name();
            return Recipient::Wrong(match (found.chains.first(), found.problem) {
                (Some(other), _) => format!(
                    "This address is on {}. {} is on {network}.",
                    other.name(),
                    self.from.name
                ),
                (None, Some(Problem::Checksum(_))) => {
                    "This address may be mistyped or cut off. Copy it again.".into()
                }
                _ => format!("This isn’t an address on {network}."),
            });
        };
        let mut known = [sample_payee(chain), own].into_iter();
        match known.find(|known| compare(chain, known, &to) == Likeness::Lookalike) {
            Some(twin) => Recipient::Lookalike(to, twin),
            None => Recipient::Fine(to),
        }
    }

    fn quote(&self) -> Result<Preview, String> {
        preview(self.from.chain, self.symbol, &self.amount)
    }

    /// Complete only if the amount and its fee fit and a lookalike has been confirmed.
    pub fn review(&self) -> Option<Review> {
        let to = match self.recipient() {
            Recipient::Fine(to) => to,
            Recipient::Lookalike(to, _) if self.sure == self.address() => to,
            _ => return None,
        };
        let preview = self.quote().ok()?;
        Some(Review { to, preview })
    }

    /// Nothing if the form is complete, otherwise the field to fix first.
    pub fn submit(&mut self) -> Option<&'static str> {
        self.tried_to = true;
        self.tried_amount = true;
        if self.review().is_some() {
            return None;
        }
        Some(match self.recipient() {
            Recipient::Fine(_) => "amount",
            Recipient::Lookalike(..) if self.quote().is_err() => "amount",
            Recipient::Lookalike(..) => "sure",
            _ => "to",
        })
    }

    /// The texts around the fields and the last button. They change while somebody types, the fields don't.
    fn hints(&self) -> [(&'static str, String); 3] {
        let to = match self.recipient() {
            Recipient::Lookalike(to, twin) => self.warning(&to, twin),
            _ if !self.tried_to => String::new(),
            Recipient::Fine(_) => String::new(),
            Recipient::Missing => wrong("Enter the address you’re sending to."),
            Recipient::Own => wrong("Use a different address from the sending account."),
            Recipient::Wrong(text) => wrong(&text),
        };
        let quote = self.quote();
        // The fee is fixed, so sending everything names it too, or what is missing for it.
        let most = most(self.from.chain, self.symbol).unwrap_or_default();
        let usual = preview(self.from.chain, self.symbol, &most);
        // "0." is on its way to being an amount.
        let bare = self.amount.trim().trim_matches(['0', '.', ',']);
        let unfinished = bare.is_empty() || self.amount.trim_end().ends_with(['.', ',']);
        let error = match (&quote, &usual) {
            (Ok(_), _) => "",
            (_, Err(short)) if self.amount.is_empty() => short,
            (Err(_), _) if self.amount.is_empty() && self.tried_amount => "Enter an amount.",
            (Err(text), _) if self.tried_amount || !unfinished => text,
            _ => "",
        };
        let left = quote
            .as_ref()
            .map(|quote| coin(&quote.remaining, self.symbol, false));
        let fee =
            fee(self.from.chain, self.symbol).map(|(fee, paid_in)| coin(&fee, paid_in, false));
        let quote = format!(
            "<dl>{}{}</dl>{}",
            line("Sample fee", &fee.unwrap_or_default()),
            line(
                &format!("Left in {}", self.from.name),
                left.as_deref().unwrap_or("—")
            ),
            wrong(&esc(error))
        );
        let review = format!(
            r#"<button class="btn" aria-disabled="{}">Review</button>"#,
            self.review().is_none()
        );
        [("to", to), ("quote", quote), ("review", review)]
    }

    /// What the account holds of this coin.
    pub fn balance(&self, symbol: &str) -> String {
        let balances = demo(self.from.chain);
        let mut all = coins(&balances);
        let held = all.find(|(other, _)| *other == symbol);
        held.map(|(symbol, amount)| coin(amount, symbol, false))
            .unwrap_or_default()
    }

    fn warning(&self, to: &str, twin: &str) -> String {
        let known = if twin == self.from.address {
            format!("Your account {}", self.from.name)
        } else {
            "Example address".into()
        };
        format!(
            r#"<div class="warnbox"><b>This address looks like another one</b><p>Someone may have copied the ends. Check the middle.</p><p class="lbl">{known}</p>{}<p class="lbl">Address entered</p>{}<label class="ck"><input type="checkbox" data-f="sure"{}>I checked the full address</label></div>"#,
            addr_marked(twin, to),
            addr_marked(to, twin),
            if self.sure == self.address() {
                " checked"
            } else {
                ""
            },
        )
    }
}

impl<D: Disk> App<D> {
    pub(crate) fn see_send(&self) -> String {
        let form = &self.send;
        let from = format!(
            "{}{} · {}{}",
            planet(form.from.chain, true, ""),
            form.from.name,
            form.from.chain.name(),
            icon(Icon::Down)
        );
        format!(
            r#"<form data-form="send" novalidate><h2>From</h2>{}{}<div class="helper"><span>Fill in an address for you</span>{}{}</div><div data-h="to" aria-live="polite"></div><div class="fld"><label for="amount">Amount</label><span class="box"><input id="amount" inputmode="decimal" autocomplete="off" spellcheck="false" data-f="amount" placeholder="0" value="{}">{}</span></div><div class="available">{} available{}</div><div data-h="quote" aria-live="polite"></div><div class="foot" data-h="review"></div></form>"#,
            button("sheet", "from", "box", &from),
            field("to", "To", "Public address", &form.to),
            button("fill", "payee", "txt", "Example"),
            button("fill", "fake", "txt", "Lookalike"),
            esc(&form.amount),
            button(
                "sheet",
                "coin",
                "currency",
                &format!("{}{}", form.symbol, icon(Icon::Down))
            ),
            form.balance(form.symbol),
            button("max", "", "txt", "Send all")
        )
    }

    pub(crate) fn send_hints(&self) -> Vec<(&'static str, String)> {
        let hints = self.send.hints().into_iter();
        let hints = hints.map(|(place, text)| (place, self.hint(place, text)));
        let mut hints: Vec<_> = hints.collect();
        // The amount shares its place with the fee.
        if self.secret == Some("amount") {
            hints[1].1 = self.hint("amount", String::new());
        }
        hints
    }

    pub(crate) fn see_review(&self) -> String {
        let form = &self.send;
        let Some(Review { to, preview }) = form.review() else {
            return String::new();
        };
        format!(
            r#"<dl>{}{}{}{}</dl><h2>To</h2>{}{}<div class="foot">{}</div>"#,
            line(
                "From",
                &format!("{} · {}", form.from.name, form.from.chain.name())
            ),
            line("Amount", &coin(&preview.amount, form.symbol, false)),
            line("Fee", &coin(&preview.fee, preview.fee_symbol, false)),
            line("Left", &coin(&preview.remaining, form.symbol, false)),
            addr(&to),
            note("Voyager can’t send yet. Nothing left the sample wallet."),
            button("done", "", "btn", "Done")
        )
    }
}

#[cfg(test)]
mod tests;
