//! The desktop app and the command line wait for one answer at a time.
use crate::{Error, Reading, monero, public, transport};
use std::{
    pin::pin,
    task::{Context, Poll, Waker},
    time::{SystemTime, UNIX_EPOCH},
};
use voyager_core::Chain;

pub fn lookup(chain: Chain, address: &str) -> Result<Reading, Error> {
    if address.len() > 96 || address.is_empty() != (chain == Chain::Monero) {
        return Err(Error::InvalidInput);
    }
    let answer = if chain == Chain::Monero {
        monero::read()?
    } else {
        let agent = transport::agent(true);
        finish(public::read(chain, address, &mut async |url, body| {
            transport::request(&agent, url, body)
        }))?
    };
    let observed_at = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| Error::Unavailable)?
        .as_secs();
    Reading::checked(chain, answer, observed_at)
}

/// The native transport blocks until it has an answer, so one poll completes the readers.
pub(crate) fn finish<T>(work: impl Future<Output = Result<T, Error>>) -> Result<T, Error> {
    match pin!(work).poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(result) => result,
        Poll::Pending => Err(Error::Unavailable),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unusable_input_stops_before_any_request() {
        for (chain, address) in [
            (Chain::Ethereum, ""),
            (Chain::Solana, &*"1".repeat(97)),
            (Chain::Monero, "anything"),
            (Chain::Base, "0xAB0123456789abcdef0123456789abcdef012345"),
            (
                Chain::Bitcoin,
                " bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4",
            ),
        ] {
            assert!(matches!(lookup(chain, address), Err(Error::InvalidInput)));
        }
    }
}
