//! One-shot, read-only requests. The renderer decides when the user consents.
mod history;
#[cfg(not(target_arch = "wasm32"))]
mod monero;
#[cfg(not(target_arch = "wasm32"))]
mod native;
mod public;
#[cfg(not(target_arch = "wasm32"))]
mod transport;

pub use history::{History, Kind, Transaction, history_public};
#[cfg(not(target_arch = "wasm32"))]
pub use native::lookup;
pub use serde_json::Value;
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

impl Reading {
    /// Nothing from a provider reaches the interface without the shared balance rules.
    fn checked(
        chain: Chain,
        (height, balances): (String, Vec<Balance>),
        observed_at: u64,
    ) -> Result<Self, Error> {
        validate(chain, &balances).map_err(|_| Error::Unavailable)?;
        if !(1..=253_402_300_799).contains(&observed_at) {
            return Err(Error::Unavailable);
        }
        Ok(Self {
            height,
            balances,
            observed_at,
        })
    }
}

/// Reads one public address. Monero has no public balance and is always `InvalidInput`.
///
/// `fetch` sends a GET, or a POST if there is a JSON body, and returns the JSON answer.
/// `observed_at` is the caller's clock in Unix seconds, because the browser has no system time here.
pub async fn lookup_public(
    chain: Chain,
    address: &str,
    observed_at: u64,
    fetch: &mut impl AsyncFnMut(&str, Option<Value>) -> Result<Value, Error>,
) -> Result<Reading, Error> {
    let answer = public::read(chain, address, fetch).await?;
    Reading::checked(chain, answer, observed_at)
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
