//! One-shot, read-only balance requests. The renderer decides when the user consents.
mod monero;
mod public;
mod transport;

use std::time::{SystemTime, UNIX_EPOCH};
use voyager_core::{Balance, Chain, validate};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    InvalidInput,
    Unavailable,
}

#[derive(Debug)]
pub struct Reading {
    pub height: String,
    pub balances: Vec<Balance>,
    pub observed_at: u64,
}

fn format_amount(raw: &str, decimals: usize) -> String {
    let digits = format!("{raw:0>width$}", width = decimals + 1);
    let (whole, fraction) = digits.split_at(digits.len() - decimals);
    let fraction = fraction.trim_end_matches('0');
    if fraction.is_empty() {
        whole.into()
    } else {
        format!("{whole}.{fraction}")
    }
}

pub fn lookup(chain: Chain, address: &str) -> Result<Reading, Error> {
    if address.len() > 96 || address.is_empty() != (chain == Chain::Monero) {
        return Err(Error::InvalidInput);
    }
    let (height, balances) = if chain == Chain::Monero {
        monero::read()?
    } else {
        let agent = transport::agent(true);
        public::read(chain, address, &mut |url, body| {
            transport::request(&agent, url, body)
        })?
    };
    validate(chain, &balances).map_err(|_| Error::Unavailable)?;
    let observed_at = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| Error::Unavailable)?
        .as_secs();
    if !(1..=253_402_300_799).contains(&observed_at) {
        return Err(Error::Unavailable);
    }
    Ok(Reading {
        height,
        balances,
        observed_at,
    })
}
