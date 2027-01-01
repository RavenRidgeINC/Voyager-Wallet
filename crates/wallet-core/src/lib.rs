mod amount;
mod preview;
mod sample;
pub use amount::{grouped, sum};
pub use preview::{Preview, fee, most, preview};
pub use sample::{SAMPLE_ACCOUNTS, SampleAccount, sample_cents};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Chain {
    Ethereum,
    Base,
    Bitcoin,
    Solana,
    Near,
    Monero,
    Arbitrum,
    Optimism,
    Polygon,
}

impl Chain {
    pub const ALL: [Self; 9] = [
        Self::Ethereum,
        Self::Base,
        Self::Bitcoin,
        Self::Solana,
        Self::Near,
        Self::Monero,
        Self::Arbitrum,
        Self::Optimism,
        Self::Polygon,
    ];

    pub fn parse(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|chain| chain.id() == id)
    }

    /// The name used in files and commands. `parse` reads it back.
    pub fn id(self) -> &'static str {
        match self {
            Self::Ethereum => "ethereum",
            Self::Base => "base",
            Self::Bitcoin => "bitcoin",
            Self::Solana => "solana",
            Self::Near => "near",
            Self::Monero => "monero",
            Self::Arbitrum => "arbitrum",
            Self::Optimism => "optimism",
            Self::Polygon => "polygon",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Ethereum => "Ethereum",
            Self::Base => "Base",
            Self::Bitcoin => "Bitcoin",
            Self::Solana => "Solana",
            Self::Near => "NEAR",
            Self::Monero => "Monero",
            Self::Arbitrum => "Arbitrum",
            Self::Optimism => "Optimism",
            Self::Polygon => "Polygon",
        }
    }

    /// The coin that pays the fees.
    pub fn native(self) -> &'static str {
        match self {
            Self::Ethereum | Self::Base | Self::Arbitrum | Self::Optimism => "ETH",
            Self::Bitcoin => "BTC",
            Self::Solana => "SOL",
            Self::Near => "NEAR",
            Self::Monero => "XMR",
            Self::Polygon => "POL",
        }
    }

    /// Mainnet identity shared by balance reads and offline transaction review: the chain ID and the USDC contract
    /// that [Circle](https://developers.circle.com/stablecoins/usdc-contract-addresses) issues there.
    pub fn evm(self) -> Option<(u32, &'static str)> {
        match self {
            Self::Ethereum => Some((1, "0xA0b86991c6218b36c1d19D4a2e9Eb0cE3606eB48")),
            Self::Base => Some((8453, "0x833589fCD6eDb6E08f4c7C32D4f71b54bdA02913")),
            Self::Arbitrum => Some((42161, "0xaf88d065e77c8cC2239327C5EDb3A432268e5831")),
            Self::Optimism => Some((10, "0x0b2C639c533813f4Aa9D7837CAf62653d097Ff85")),
            Self::Polygon => Some((137, "0x3c499c542cEF5E3811e1192ce70d8cC03d5c3359")),
            _ => None,
        }
    }

    pub fn provider(self) -> &'static str {
        match self {
            Self::Ethereum => "ethereum-rpc.publicnode.com",
            Self::Base => "mainnet.base.org",
            Self::Bitcoin => "blockstream.info",
            Self::Solana => "api.mainnet-beta.solana.com",
            Self::Near => "rpc.mainnet.fastnear.com",
            Self::Monero => "127.0.0.1:18082",
            Self::Arbitrum => "arbitrum-one-rpc.publicnode.com",
            Self::Optimism => "optimism-rpc.publicnode.com",
            Self::Polygon => "polygon-bor-rpc.publicnode.com",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Balance {
    pub symbol: String,
    pub amount: String,
}

const MAX_U64: &str = "18446744073709551615";
const MAX_U128: &str = "340282366920938463463374607431768211455";
const MAX_U256: &str =
    "115792089237316195423570985008687907853269984665640564039457584007913129639935";

pub fn validate(chain: Chain, balances: &[Balance]) -> Result<(), &'static str> {
    let assets: &[(&str, usize, &str)] = match chain {
        Chain::Ethereum | Chain::Base | Chain::Arbitrum | Chain::Optimism => {
            &[("ETH", 18, MAX_U256), ("USDC", 6, MAX_U256)]
        }
        Chain::Polygon => &[("POL", 18, MAX_U256), ("USDC", 6, MAX_U256)],
        Chain::Bitcoin => &[("BTC", 8, MAX_U64)],
        Chain::Solana => &[("SOL", 9, MAX_U64)],
        Chain::Near if balances.len() == 2 => {
            &[("NEAR", 24, MAX_U128), ("NEAR locked", 24, MAX_U128)]
        }
        Chain::Near => &[("NEAR", 24, MAX_U128)],
        Chain::Monero => &[("XMR total", 12, MAX_U64), ("XMR unlocked", 12, MAX_U64)],
    };
    if balances.len() != assets.len() {
        return Err("Unexpected number of balances");
    }

    let mut monero_total = String::new();
    for (balance, &(symbol, decimals, max_units)) in balances.iter().zip(assets) {
        if balance.symbol != symbol {
            return Err("Unexpected balance symbol");
        }
        let units = raw_units(&balance.amount, decimals, max_units)?;
        match symbol {
            "XMR total" => monero_total = units,
            "XMR unlocked" if exceeds_units(&units, &monero_total) => {
                return Err("Unlocked XMR exceeds total XMR");
            }
            _ => {}
        }
    }
    Ok(())
}

fn raw_units(amount: &str, decimals: usize, max_units: &str) -> Result<String, &'static str> {
    let max_whole_digits = max_units.len().saturating_sub(decimals).max(1);
    let (whole, fraction) = amount::digits(amount)
        .filter(|(whole, fraction)| whole.len() <= max_whole_digits && fraction.len() <= decimals)
        .ok_or("Invalid balance amount")?;

    let units = format!("{whole}{fraction:0<decimals$}");
    if exceeds_units(&units, max_units) {
        return Err("Balance amount exceeds the raw-unit limit");
    }
    Ok(units)
}

fn exceeds_units(amount: &str, limit: &str) -> bool {
    let amount = amount.trim_start_matches('0');
    let limit = limit.trim_start_matches('0');
    (amount.len(), amount) > (limit.len(), limit)
}

pub fn demo(chain: Chain) -> Vec<Balance> {
    let balances: &[(&str, &str)] = match chain {
        Chain::Ethereum => &[("ETH", "1.245"), ("USDC", "1240.75")],
        Chain::Base => &[("ETH", "0.00004"), ("USDC", "356.4")],
        Chain::Bitcoin => &[("BTC", "0.0842")],
        Chain::Solana => &[("SOL", "12.75")],
        Chain::Near => &[("NEAR", "48.5")],
        Chain::Monero => &[("XMR total", "2.62"), ("XMR unlocked", "2.5")],
        Chain::Arbitrum => &[("ETH", "0.08"), ("USDC", "170")],
        Chain::Optimism => &[("ETH", "0.02"), ("USDC", "64.2")],
        Chain::Polygon => &[("POL", "82"), ("USDC", "35.5")],
    };
    balances
        .iter()
        .map(|&(symbol, amount)| Balance {
            symbol: symbol.into(),
            amount: amount.into(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chain_metadata_matches_dashboard() {
        let metadata = [
            ("ethereum", "Ethereum", "ethereum-rpc.publicnode.com"),
            ("base", "Base", "mainnet.base.org"),
            ("bitcoin", "Bitcoin", "blockstream.info"),
            ("solana", "Solana", "api.mainnet-beta.solana.com"),
            ("near", "NEAR", "rpc.mainnet.fastnear.com"),
            ("monero", "Monero", "127.0.0.1:18082"),
            ("arbitrum", "Arbitrum", "arbitrum-one-rpc.publicnode.com"),
            ("optimism", "Optimism", "optimism-rpc.publicnode.com"),
            ("polygon", "Polygon", "polygon-bor-rpc.publicnode.com"),
        ];
        assert_eq!(metadata.len(), Chain::ALL.len());
        for (chain, (id, name, provider)) in Chain::ALL.into_iter().zip(metadata) {
            assert_eq!(Chain::parse(id), Some(chain));
            assert_eq!(chain.id(), id);
            assert_eq!(chain.name(), name);
            assert_eq!(chain.provider(), provider);
        }
        for id in ["", "ETH", "Bitcoin", "NEAR", " near", "monero\n", "zcash"] {
            assert_eq!(Chain::parse(id), None, "{id:?}");
        }
    }

    #[test]
    fn the_first_balance_is_the_coin_that_pays_the_fees() {
        for chain in Chain::ALL {
            let first = &demo(chain)[0].symbol;
            assert_eq!(first.split(' ').next(), Some(chain.native()), "{chain:?}");
        }
    }

    #[test]
    fn evm_networks_have_their_own_chain_id_and_contract() {
        let networks: Vec<_> = Chain::ALL.into_iter().filter_map(Chain::evm).collect();
        assert_eq!(
            networks.iter().map(|(id, _)| *id).collect::<Vec<_>>(),
            [1, 8453, 42161, 10, 137]
        );
        for (index, (_, contract)) in networks.iter().enumerate() {
            assert_eq!(contract.len(), 42);
            assert!(networks[..index].iter().all(|(_, other)| other != contract));
        }
    }

    #[test]
    fn demos_validate_for_every_chain() {
        for chain in Chain::ALL {
            assert_eq!(validate(chain, &demo(chain)), Ok(()), "{chain:?}");
        }
    }

    #[test]
    fn balance_shapes_are_chain_specific_and_ordered() {
        for chain in Chain::ALL {
            assert!(validate(chain, &[]).is_err());
            let mut balances = demo(chain);
            balances.push(balances[0].clone());
            assert!(validate(chain, &balances).is_err());
        }
        for chain in [Chain::Ethereum, Chain::Polygon, Chain::Monero] {
            let mut balances = demo(chain);
            assert!(validate(chain, &balances[..1]).is_err());
            balances.swap(0, 1);
            assert!(validate(chain, &balances).is_err());
        }

        let mut near = demo(Chain::Near);
        near.push(Balance {
            symbol: "NEAR locked".into(),
            amount: "0.000000000000000000000001".into(),
        });
        assert_eq!(validate(Chain::Near, &near), Ok(()));
        near.swap(0, 1);
        assert!(validate(Chain::Near, &near).is_err());
    }

    #[test]
    fn amount_must_be_canonical_and_in_range_for_precision() {
        let mut balances = demo(Chain::Bitcoin);
        for amount in ["0", "1", "10", "0.00000001", "10.00000001"] {
            balances[0].amount = amount.into();
            assert_eq!(validate(Chain::Bitcoin, &balances), Ok(()), "{amount}");
        }
        for amount in [
            "",
            "00",
            "01",
            "00.1",
            "-0",
            "-1",
            "+1",
            " 1",
            "1 ",
            "1\n",
            "1e0",
            ".1",
            "1.",
            "1.0",
            "0.0",
            "1.10",
            "1.1.1",
            "1,1",
            "1_000",
            "١",
            "0.000000001",
        ] {
            balances[0].amount = amount.into();
            assert!(validate(Chain::Bitcoin, &balances).is_err(), "{amount:?}");
        }
    }

    #[test]
    fn raw_unit_limits_are_inclusive_for_each_asset_precision() {
        let cases = [
            (
                Chain::Bitcoin,
                0,
                "184467440737.09551615",
                "184467440737.09551616",
            ),
            (
                Chain::Solana,
                0,
                "18446744073.709551615",
                "18446744073.709551616",
            ),
            (
                Chain::Monero,
                0,
                "18446744.073709551615",
                "18446744.073709551616",
            ),
            (
                Chain::Near,
                0,
                "340282366920938.463463374607431768211455",
                "340282366920938.463463374607431768211456",
            ),
            (
                Chain::Ethereum,
                0,
                "115792089237316195423570985008687907853269984665640564039457.584007913129639935",
                "115792089237316195423570985008687907853269984665640564039457.584007913129639936",
            ),
            (
                Chain::Base,
                1,
                "115792089237316195423570985008687907853269984665640564039457584007913129.639935",
                "115792089237316195423570985008687907853269984665640564039457584007913129.639936",
            ),
        ];
        for (chain, index, max, overflowing) in cases {
            let mut balances = demo(chain);
            balances[index].amount = max.into();
            assert_eq!(validate(chain, &balances), Ok(()), "{chain:?}");
            balances[index].amount = overflowing.into();
            assert!(validate(chain, &balances).is_err(), "{chain:?}");
        }
    }

    #[test]
    fn monero_unlock_comparison_is_exact_to_the_smallest_unit() {
        let mut balances = demo(Chain::Monero);
        for (total, unlocked, valid) in [
            ("0", "0", true),
            ("0", "0.000000000001", false),
            ("0.5", "0.05", true),
            ("10", "9.999999999999", true),
            ("18446744.073709551615", "18446744.073709551615", true),
            ("18446744.073709551614", "18446744.073709551615", false),
        ] {
            balances[0].amount = total.into();
            balances[1].amount = unlocked.into();
            assert_eq!(
                validate(Chain::Monero, &balances).is_ok(),
                valid,
                "{total} vs {unlocked}"
            );
        }
    }
}
