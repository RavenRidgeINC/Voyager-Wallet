//! The sample wallet. Names, addresses and prices are made up. Balances come from `demo`.
use crate::{Chain, amount::digits};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SampleAccount {
    pub id: &'static str,
    pub name: &'static str,
    pub chain: Chain,
    /// Not a real account. Empty for Monero.
    pub address: &'static str,
}

const EVM: &str = "0x00000000000000000000000000000000000a11ce";

pub const SAMPLE_ACCOUNTS: [SampleAccount; 6] = [
    SampleAccount {
        id: "main",
        name: "Main",
        chain: Chain::Ethereum,
        address: EVM,
    },
    SampleAccount {
        id: "spending",
        name: "Spending",
        chain: Chain::Base,
        address: EVM,
    },
    SampleAccount {
        id: "savings",
        name: "Savings",
        chain: Chain::Bitcoin,
        address: "bc1qsamplesavingsaddressxxxxxxxxxxxxxxxxxx",
    },
    SampleAccount {
        id: "trading",
        name: "Trading",
        chain: Chain::Solana,
        address: "SampLeSo1anaAccount1111111111111111",
    },
    SampleAccount {
        id: "travel",
        name: "Travel fund",
        chain: Chain::Near,
        address: "sample-voyager.near",
    },
    SampleAccount {
        id: "monero",
        name: "Monero wallet",
        chain: Chain::Monero,
        address: "",
    },
];

/// Value of an exact amount in US cents at a fixed sample price, rounded down. `None` for an unknown coin or bad amount.
pub fn sample_cents(symbol: &str, amount: &str) -> Option<u128> {
    let (decimals, price): (usize, u128) = match symbol {
        "ETH" => (18, 300_000),
        "USDC" => (6, 100),
        "BTC" => (8, 9_000_000),
        "SOL" => (9, 15_000),
        "NEAR" => (24, 400),
        // "XMR unlocked" is part of the total. Counting it would add it twice.
        "XMR" | "XMR total" => (12, 30_000),
        _ => return None,
    };
    let (whole, fraction) = digits(amount)?;
    if fraction.len() > decimals {
        return None;
    }
    let units: u128 = format!("{fraction:0<decimals$}").parse().ok()?;
    let part = units * price / 10_u128.pow(decimals as u32);
    whole
        .parse::<u128>()
        .ok()?
        .checked_mul(price)?
        .checked_add(part)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo;

    #[test]
    fn sample_values_are_exact_and_rounded_down() {
        for (symbol, amount, cents) in [
            ("ETH", "1.245", 373_500),
            ("ETH", "0.00004", 12),
            ("ETH", "0.000003333333333333", 0),
            ("ETH", "0.000003333333333334", 1),
            ("USDC", "1240.75", 124_075),
            ("USDC", "0.019999", 1),
            ("BTC", "0.0842", 757_800),
            ("BTC", "0.00000001", 0),
            ("SOL", "12.75", 191_250),
            ("NEAR", "48.5", 19_400),
            ("NEAR", "0.999999999999999999999999", 399),
            ("XMR", "2.62", 78_600),
            ("XMR total", "2.62", 78_600),
            ("USDC", "0", 0),
        ] {
            assert_eq!(
                sample_cents(symbol, amount),
                Some(cents),
                "{amount} {symbol}"
            );
        }
    }

    #[test]
    fn unknown_coins_bad_amounts_and_overflow_have_no_value() {
        for (symbol, amount) in [
            ("XMR unlocked", "2.5"),
            ("eth", "1"),
            ("", "1"),
            ("ETH", ""),
            ("ETH", "1.0"),
            ("ETH", "-1"),
            ("ETH", "1,5"),
            ("USDC", "0.0000001"),
            ("USDC", "340282366920938463463374607431768211455"),
        ] {
            assert_eq!(sample_cents(symbol, amount), None, "{amount} {symbol}");
        }
    }

    #[test]
    fn every_sample_account_is_named_once_and_worth_something() {
        let mut total = 0;
        for (index, account) in SAMPLE_ACCOUNTS.iter().enumerate() {
            assert_eq!(account.address.is_empty(), account.chain == Chain::Monero);
            assert!(
                SAMPLE_ACCOUNTS[..index]
                    .iter()
                    .all(|other| other.id != account.id && other.name != account.name)
            );
            total += demo(account.chain)
                .iter()
                .filter_map(|balance| sample_cents(&balance.symbol, &balance.amount))
                .sum::<u128>();
        }
        assert_eq!(total, 1_580_277);
    }
}
