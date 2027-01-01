//! Synthetic, fixed-fee arithmetic only. No destination, key or transaction exists here.
use crate::{Chain, demo};

#[derive(Debug, PartialEq, Eq)]
pub struct Preview {
    pub amount: String,
    pub remaining: String,
    /// Native reserve after a token fee, or the unlocked amount left on Monero.
    pub reserve: Option<String>,
    pub fee: String,
    pub fee_symbol: &'static str,
}

fn units(input: &str, decimals: usize) -> Result<u128, String> {
    let input = input.trim();
    let format_error = "Enter a positive amount in decimal format.";
    if input.is_empty() || input.len() > 128 || input.ends_with(['.', ',']) {
        return Err(format_error.into());
    }
    let thousands = input.split_once(',').is_some_and(|(whole, rest)| {
        rest.contains(['.', ',']) || (rest.len() == 3 && !matches!(whole, "" | "0"))
    });
    if thousands
        && input
            .bytes()
            .all(|v| v.is_ascii_digit() || matches!(v, b',' | b'.'))
    {
        return Err("Write thousands without a comma, such as 1240.75.".into());
    }
    let (whole, fraction) = input.split_once(['.', ',']).unwrap_or((input, ""));
    if !whole
        .bytes()
        .chain(fraction.bytes())
        .all(|v| v.is_ascii_digit())
    {
        return Err(format_error.into());
    }
    if fraction.len() > decimals {
        return Err(format!("Use up to {decimals} decimal places."));
    }
    let value = format!("{whole}{fraction:0<decimals$}")
        .parse::<u128>()
        .map_err(|_| "Amount exceeds the demo balance.")?;
    if value == 0 {
        return Err("Amount must be greater than zero.".into());
    }
    Ok(value)
}

fn display(value: u128, decimals: usize) -> String {
    let scale = 10u128.pow(decimals as u32);
    format!("{}.{:0decimals$}", value / scale, value % scale)
        .trim_end_matches('0')
        .trim_end_matches('.')
        .to_owned()
}

/// Native coin, its decimals and the fixed fee for sending this coin.
fn network_fee(chain: Chain, symbol: &str) -> Option<(&'static str, usize, u128)> {
    Some(match (chain, symbol) {
        (Chain::Bitcoin, "BTC") => ("BTC", 8, 1_500),
        (Chain::Ethereum, "ETH") => ("ETH", 18, 420_000_000_000_000),
        (Chain::Ethereum, "USDC") => ("ETH", 18, 1_260_000_000_000_000),
        (Chain::Base, "ETH") => ("ETH", 18, 20_000_000_000_000),
        (Chain::Base, "USDC") => ("ETH", 18, 80_000_000_000_000),
        (Chain::Solana, "SOL") => ("SOL", 9, 5_000),
        (Chain::Near, "NEAR") => ("NEAR", 24, 100_000_000_000_000_000_000),
        (Chain::Monero, "XMR") => ("XMR", 12, 30_000_000),
        (Chain::Arbitrum, "ETH") => ("ETH", 18, 10_000_000_000_000),
        (Chain::Arbitrum, "USDC") => ("ETH", 18, 30_000_000_000_000),
        (Chain::Optimism, "ETH") => ("ETH", 18, 10_000_000_000_000),
        (Chain::Optimism, "USDC") => ("ETH", 18, 20_000_000_000_000),
        (Chain::Polygon, "POL") => ("POL", 18, 4_000_000_000_000_000),
        (Chain::Polygon, "USDC") => ("POL", 18, 10_000_000_000_000_000),
        _ => return None,
    })
}

pub fn preview(chain: Chain, symbol: &str, amount: &str) -> Result<Preview, String> {
    let (native, native_decimals, fee) = network_fee(chain, symbol).ok_or("Asset not found.")?;
    let token = symbol != native;
    let decimals = if token { 6 } else { native_decimals };
    let spend = units(amount, decimals)?;
    let positions = demo(chain);
    let balance = units(&positions[usize::from(token)].amount, decimals)?;
    let remaining = balance.checked_sub(spend).ok_or_else(|| {
        format!(
            "Your {symbol} balance on {} is too low for this amount.",
            chain.name()
        )
    })?;
    if chain == Chain::Monero {
        let unlocked = units(&positions[1].amount, native_decimals)?;
        if spend + fee > unlocked {
            return Err("Amount and fee exceed the unlocked XMR balance.".into());
        }
    }
    let available = if token {
        units(&positions[0].amount, native_decimals)?
    } else {
        remaining
    };
    if available < fee {
        return Err(format!(
            "Your {native} balance on {} is too low to cover the network fee. You need {} more {native}.",
            chain.name(),
            display(fee - available, native_decimals)
        ));
    }
    Ok(Preview {
        amount: display(spend, decimals),
        reserve: if token {
            Some(display(available - fee, native_decimals))
        } else if chain == Chain::Monero {
            Some(display(
                units(&positions[1].amount, native_decimals)? - spend - fee,
                native_decimals,
            ))
        } else {
            None
        },
        remaining: display(if token { remaining } else { remaining - fee }, decimals),
        fee: display(fee, native_decimals),
        fee_symbol: native,
    })
}

/// The fixed fee for sending this coin, also when the sample account cannot pay it, and the coin it is paid in.
pub fn fee(chain: Chain, symbol: &str) -> Option<(String, &'static str)> {
    let (native, decimals, fee) = network_fee(chain, symbol)?;
    Some((display(fee, decimals), native))
}

/// The most the sample account can send after keeping back its own fee. `None` for a coin it does not hold.
///
/// A token is returned in full even when the native coin cannot pay its fee, so `preview` can name what is missing.
pub fn most(chain: Chain, symbol: &str) -> Option<String> {
    let (native, decimals, fee) = network_fee(chain, symbol)?;
    let token = symbol != native;
    // Monero lists its total first. Only the unlocked part can be sent.
    let limit = usize::from(token || chain == Chain::Monero);
    let balance = demo(chain).into_iter().nth(limit)?.amount;
    if token {
        return Some(balance);
    }
    let sendable = units(&balance, decimals).ok()?.saturating_sub(fee);
    Some(display(sendable, decimals))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preserves_smallest_units_and_charges_native_fees() {
        assert_eq!(
            preview(Chain::Bitcoin, "BTC", "0.08418499")
                .unwrap()
                .remaining,
            "0.00000001"
        );
        assert_eq!(
            preview(Chain::Bitcoin, "BTC", ".084185").unwrap().remaining,
            "0"
        );
        assert!(
            preview(Chain::Bitcoin, "BTC", "0.08418501")
                .unwrap_err()
                .contains("network fee")
        );
        assert_eq!(
            preview(Chain::Near, "NEAR", "48.499899999999999999999999")
                .unwrap()
                .remaining,
            "0.000000000000000000000001"
        );
        assert_eq!(preview(Chain::Solana, "SOL", "1").unwrap().fee, "0.000005");
        assert_eq!(preview(Chain::Monero, "XMR", "1").unwrap().fee, "0.00003");
    }
    #[test]
    fn locked_xmr_cannot_cover_the_amount_or_fee() {
        assert!(preview(Chain::Monero, "XMR", "2.6").is_err());
        assert!(preview(Chain::Monero, "XMR", "2.499970000001").is_err());
        assert_eq!(
            preview(Chain::Monero, "XMR", "2.49997").unwrap().remaining,
            "0.12"
        );
    }

    #[test]
    fn reserves_gas_only_on_the_selected_network() {
        assert_eq!(
            preview(Chain::Ethereum, "USDC", "10,25").unwrap(),
            Preview {
                amount: "10.25".into(),
                remaining: "1230.5".into(),
                reserve: Some("1.24374".into()),
                fee: "0.00126".into(),
                fee_symbol: "ETH"
            }
        );
        assert_eq!(
            preview(Chain::Ethereum, "USDC", "1240.75")
                .unwrap()
                .remaining,
            "0"
        );
        assert!(
            preview(Chain::Base, "USDC", "10.25")
                .unwrap_err()
                .contains("0.00004 more ETH")
        );
        assert!(preview(Chain::Bitcoin, "USDC", "1").is_err());
        // Three digits after a comma are thousands, unless nothing stands before it.
        assert_eq!(
            preview(Chain::Ethereum, "USDC", "0,125").unwrap().amount,
            "0.125"
        );
        assert_eq!(
            preview(Chain::Ethereum, "USDC", "1.240").unwrap().amount,
            "1.24"
        );
    }
    #[test]
    fn fee_is_known_even_when_it_cannot_be_paid() {
        assert!(preview(Chain::Base, "USDC", "1").is_err());
        assert_eq!(fee(Chain::Base, "USDC"), Some(("0.00008".into(), "ETH")));
        assert_eq!(fee(Chain::Bitcoin, "BTC"), Some(("0.000015".into(), "BTC")));
        assert_eq!(fee(Chain::Bitcoin, "ETH"), None);
    }
    #[test]
    fn most_is_the_largest_amount_that_still_covers_its_own_fee() {
        for (chain, symbol, amount, one_more) in [
            (Chain::Ethereum, "ETH", "1.24458", "1.244580000000000001"),
            (Chain::Ethereum, "USDC", "1240.75", "1240.750001"),
            (Chain::Base, "ETH", "0.00002", "0.000020000000000001"),
            (Chain::Bitcoin, "BTC", "0.084185", "0.08418501"),
            (Chain::Solana, "SOL", "12.749995", "12.749995001"),
            (
                Chain::Near,
                "NEAR",
                "48.4999",
                "48.499900000000000000000001",
            ),
            (Chain::Monero, "XMR", "2.49997", "2.499970000001"),
        ] {
            assert_eq!(most(chain, symbol).as_deref(), Some(amount));
            assert_eq!(preview(chain, symbol, amount).unwrap().amount, amount);
            assert!(preview(chain, symbol, one_more).is_err(), "{chain:?}");
        }
        // The fee error, not a zero, tells people what this account is missing.
        assert_eq!(most(Chain::Base, "USDC").as_deref(), Some("356.4"));
        assert!(
            preview(Chain::Base, "USDC", "356.4")
                .unwrap_err()
                .contains("0.00004 more ETH")
        );
        for (chain, symbol) in [
            (Chain::Bitcoin, "USDC"),
            (Chain::Monero, "XMR total"),
            (Chain::Ethereum, "eth"),
            (Chain::Near, ""),
        ] {
            assert_eq!(most(chain, symbol), None);
        }
    }

    #[test]
    fn rejects_ambiguous_invalid_and_excess_amounts() {
        for grouped in ["1,240", "1,240.75", "1,240,000"] {
            assert!(
                preview(Chain::Ethereum, "USDC", grouped)
                    .unwrap_err()
                    .contains("without a comma")
            );
        }
        for bad in [
            "",
            "-1",
            "1e2",
            "1.000,00",
            "NaN",
            "0.000000",
            "0.0000001",
            "1240.750001",
            "1.",
            "0x12",
            "+",
            &"9".repeat(129),
        ] {
            assert!(preview(Chain::Ethereum, "USDC", bad).is_err());
        }
    }
}
