//! Synthetic, fixed-fee arithmetic only. No destination, key or transaction exists here.
use crate::{Chain, demo};

#[derive(Debug, PartialEq, Eq)]
pub struct Preview {
    pub amount: String,
    pub remaining: String,
    pub fee: String,
    pub fee_symbol: &'static str,
}

fn units(input: &str, decimals: usize) -> Result<u128, String> {
    let input = input.trim();
    let format_error = "Enter a positive amount in decimal format.";
    if input.is_empty() || input.len() > 128 || input.ends_with(['.', ',']) {
        return Err(format_error.into());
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

pub fn preview(chain: Chain, symbol: &str, amount: &str) -> Result<Preview, String> {
    let (native, native_decimals, fee) = match (chain, symbol) {
        (Chain::Bitcoin, "BTC") => ("BTC", 8, 1_500),
        (Chain::Ethereum, "ETH") => ("ETH", 18, 420_000_000_000_000),
        (Chain::Ethereum, "USDC") => ("ETH", 18, 1_260_000_000_000_000),
        (Chain::Base, "ETH") => ("ETH", 18, 20_000_000_000_000),
        (Chain::Base, "USDC") => ("ETH", 18, 80_000_000_000_000),
        (Chain::Solana, "SOL") => ("SOL", 9, 5_000),
        (Chain::Near, "NEAR") => ("NEAR", 24, 100_000_000_000_000_000_000),
        (Chain::Monero, "XMR") => ("XMR", 12, 30_000_000),
        _ => return Err("Asset not found.".into()),
    };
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
        remaining: display(if token { remaining } else { remaining - fee }, decimals),
        fee: display(fee, native_decimals),
        fee_symbol: native,
    })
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
    }
    #[test]
    fn rejects_ambiguous_invalid_and_excess_amounts() {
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
