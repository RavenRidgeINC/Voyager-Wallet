//! What tells the accounts of a wallet apart, also those with one name on one network. The rows and the names for
//! screen readers both come from here, so they can't say different things.
use std::collections::BTreeMap;
use std::fmt;
use voyager_core::Chain;
use voyager_formats::previews;

use crate::store::Account;
use crate::text::esc;

/// Name, network and the ends of the address. An account without an address has its number instead, which it keeps.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Identity {
    name: String,
    network: &'static str,
    mark: Result<String, u32>,
    /// Another account looks the same up to here.
    twin: bool,
}

/// All of them together, because what an address has to show depends on the others.
pub fn identities(accounts: &[Account]) -> BTreeMap<u32, Identity> {
    let addresses = accounts.iter().filter_map(|a| a.address.as_deref());
    let mut previews = previews(&addresses.collect::<Vec<_>>()).into_iter();
    let looks = accounts.iter().map(|a| (a.name.to_lowercase(), a.chain));
    let looks: Vec<_> = looks.collect();
    let one = |(account, look): (&Account, &(String, Chain))| {
        let preview = account.address.as_ref().and_then(|_| previews.next());
        let identity = Identity {
            name: account.name.clone(),
            network: account.chain.name(),
            mark: preview.ok_or(account.id),
            twin: looks.iter().filter(|other| *other == look).count() > 1,
        };
        (account.id, identity)
    };
    accounts.iter().zip(&looks).map(one).collect()
}

/// All three parts as plain text: `Main, Ethereum, 0x5290…9EE7`.
impl fmt::Display for Identity {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}, {}, ", self.name, self.network)?;
        match &self.mark {
            Ok(preview) => f.write_str(preview),
            Err(number) => write!(f, "No address, Account {number}"),
        }
    }
}

impl Identity {
    pub fn name(&self) -> String {
        format!("<b>{}</b>", esc(&self.name))
    }

    pub fn network(&self) -> String {
        format!("<small>{}</small>", self.network)
    }

    pub fn mark(&self) -> String {
        match &self.mark {
            Ok(preview) => format!(r#"<span class="mark">{}</span>"#, esc(preview)),
            Err(number) => {
                format!(r#"<span class="mark none">No address · Account {number}</span>"#)
            }
        }
    }

    /// The last part, where the first two are enough to know most accounts.
    pub fn if_twin(&self) -> String {
        if self.twin {
            self.mark()
        } else {
            String::new()
        }
    }

    pub fn twin(&self) -> bool {
        self.twin
    }

    /// The network and the last part, for places that always show them.
    pub fn place(&self) -> String {
        self.network() + &self.mark()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::tests::{BASE, EVM, account};

    #[test]
    fn three_parts_tell_every_account_apart() {
        let accounts = [
            account(1, "Main", Chain::Ethereum, EVM),
            account(2, "MAIN", Chain::Ethereum, BASE),
            account(3, "Main", Chain::Base, EVM),
            account(7, "Main", Chain::Monero, ""),
            account(12, "Main", Chain::Monero, ""),
        ];
        let shown = |accounts: &[Account]| -> Vec<_> {
            let all = identities(accounts).into_values();
            all.map(|who| (who.to_string(), who.twin())).collect()
        };
        let expected = [
            ("Main, Ethereum, 0x5290…9EE7", true),
            ("MAIN, Ethereum, 0xde70…fb77", true),
            ("Main, Base, 0x5290…9EE7", false),
            ("Main, Monero, No address, Account 7", true),
            ("Main, Monero, No address, Account 12", true),
        ];
        assert_eq!(
            shown(&accounts),
            expected.map(|(who, twin)| (who.into(), twin))
        );
        // Another account that goes away changes neither the number nor the address.
        let rest = shown(&accounts[4..]);
        assert_eq!(
            rest,
            [("Main, Monero, No address, Account 12".into(), false)]
        );
    }

    #[test]
    fn a_lookalike_shows_more_of_both_addresses() {
        let twin = "0x52908400098527886E0F70300698570000009EE7";
        let accounts = [
            account(1, "Main", Chain::Ethereum, EVM),
            account(2, "Main", Chain::Ethereum, twin),
        ];
        let all = identities(&accounts);
        assert_ne!(all[&1].mark(), all[&2].mark());
        assert!(all[&1].mark().len() > r#"<span class="mark">0x5290…9EE7</span>"#.len());
    }
}
