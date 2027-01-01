//! What several accounts hold together, coin by coin. An account without a balance is in no sum.
use voyager_core::sum;

use crate::store::Account;
use crate::text::{ahead, coins};

/// The order of the coins on the page.
const COINS: [&str; 8] = [
    "ETH",
    "USDC",
    "BTC",
    "SOL",
    "NEAR",
    "NEAR locked",
    "XMR",
    "POL",
];

#[derive(Debug, Eq, PartialEq)]
pub struct Coin<'a> {
    pub symbol: &'static str,
    pub total: String,
    /// The accounts that hold it, in the order of the list. Accounts with nothing of it are missing,
    /// unless nobody has any.
    pub held: Vec<(&'a Account, &'a str)>,
}

#[derive(Debug, Default, Eq, PartialEq)]
pub struct Holdings<'a> {
    pub coins: Vec<Coin<'a>>,
    /// How many accounts are in these sums, and when the oldest of their balances was read. A time that is still to come
    /// can't tell.
    pub counted: usize,
    pub oldest: Option<u64>,
}

impl<'a> Holdings<'a> {
    pub fn of(accounts: impl IntoIterator<Item = &'a Account>, now: u64) -> Self {
        let read = accounts
            .into_iter()
            .filter_map(|account| Some((account, account.reading.as_ref()?)));
        let read: Vec<_> = read.collect();
        let coin = |symbol| {
            let mut held: Vec<_> = read
                .iter()
                .flat_map(|(account, reading)| {
                    let amounts = coins(&reading.balances).filter(|(other, _)| *other == symbol);
                    amounts.map(|(_, amount)| (*account, amount))
                })
                .collect();
            if held.is_empty() {
                return None;
            }
            let total = sum(held.iter().map(|(_, amount)| *amount))?;
            if total != "0" {
                held.retain(|(_, amount)| *amount != "0");
            }
            Some(Coin {
                symbol,
                total,
                held,
            })
        };
        let mut found: Vec<_> = COINS.into_iter().filter_map(coin).collect();
        // A coin nobody has only matters if there is nothing else to show.
        if found.iter().any(|coin| coin.total != "0") {
            found.retain(|coin| coin.total != "0");
        }
        let times = read.iter().map(|(_, reading)| reading.observed_at);
        Self {
            coins: found,
            counted: read.len(),
            oldest: times.filter(|time| !ahead(*time, now)).min(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::tests::{BASE, BTC, EVM, account, failed, read};
    use voyager_core::Chain;

    fn totals<'a>(holdings: &'a Holdings) -> Vec<(&'a str, &'a str)> {
        let coins = holdings.coins.iter();
        coins
            .map(|coin| (coin.symbol, coin.total.as_str()))
            .collect()
    }

    #[test]
    fn sums_are_exact_and_name_who_holds_each_coin() {
        let accounts = [
            read(
                account(1, "Main", Chain::Ethereum, EVM),
                50,
                &["1.245", "1240.75"],
            ),
            read(
                account(2, "Spending", Chain::Base, BASE),
                40,
                &["0.000000000000000001", "356.4"],
            ),
            read(account(3, "Savings", Chain::Bitcoin, BTC), 60, &["0.0842"]),
        ];
        let holdings = Holdings::of(&accounts, 100);
        assert_eq!(
            totals(&holdings),
            [
                ("ETH", "1.245000000000000001"),
                ("USDC", "1597.15"),
                ("BTC", "0.0842")
            ]
        );
        let eth: Vec<_> = holdings.coins[0]
            .held
            .iter()
            .map(|(a, amount)| (a.id, *amount))
            .collect();
        assert_eq!(eth, [(1, "1.245"), (2, "0.000000000000000001")]);
        assert_eq!((holdings.counted, holdings.oldest), (3, Some(40)));
    }

    #[test]
    fn polygon_adds_pol_and_shares_usdc() {
        let accounts = [
            read(
                account(1, "Main", Chain::Polygon, EVM),
                1,
                &["82.000000000000000001", "35.5"],
            ),
            read(
                account(2, "Spending", Chain::Polygon, BASE),
                1,
                &["0.9", "0"],
            ),
            read(
                account(3, "Main", Chain::Arbitrum, EVM),
                1,
                &["0.08", "170"],
            ),
        ];
        let holdings = Holdings::of(&accounts, 100);
        let sums = [
            ("ETH", "0.08"),
            ("USDC", "205.5"),
            ("POL", "82.900000000000000001"),
        ];
        assert_eq!(totals(&holdings), sums);
    }

    #[test]
    fn accounts_without_a_balance_are_left_out() {
        let accounts = [
            read(account(1, "Main", Chain::Ethereum, EVM), 50, &["1", "2"]),
            account(2, "New", Chain::Base, BASE),
            // What was known before a failed check still counts, with its age.
            failed(read(account(3, "Savings", Chain::Bitcoin, BTC), 10, &["5"])),
        ];
        let holdings = Holdings::of(&accounts, 100);
        assert_eq!(
            totals(&holdings),
            [("ETH", "1"), ("USDC", "2"), ("BTC", "5")]
        );
        assert_eq!((holdings.counted, holdings.oldest), (2, Some(10)));
        assert_eq!(Holdings::of(&accounts[1..2], 100), Holdings::default());
        assert_eq!(Holdings::of(&[], 100), Holdings::default());
    }

    #[test]
    fn a_time_that_is_still_to_come_is_not_the_oldest() {
        let at = |id, time| read(account(id, "", Chain::Bitcoin, BTC), time, &["1"]);
        let accounts = [at(1, 900), at(2, 1_120), at(3, 1_121)];
        let oldest = |accounts| Holdings::of(accounts, 1_000).oldest;
        assert_eq!(oldest(&accounts[..]), Some(900));
        assert_eq!(oldest(&accounts[1..]), Some(1_120));
        assert_eq!(oldest(&accounts[2..]), None);
        assert_eq!(Holdings::of(&accounts[2..], 1_000).counted, 1);
    }

    #[test]
    fn seven_and_zero_usdc_are_held_by_one_account() {
        let accounts = [
            read(account(1, "Main", Chain::Ethereum, EVM), 1, &["1", "7"]),
            read(account(2, "Spending", Chain::Base, BASE), 1, &["1", "0"]),
        ];
        let holdings = Holdings::of(&accounts, 100);
        let usdc = &holdings.coins[1];
        assert_eq!((usdc.symbol, usdc.total.as_str()), ("USDC", "7"));
        assert_eq!(usdc.held, [(&accounts[0], "7")]);
    }

    #[test]
    fn an_empty_coin_only_shows_if_all_of_them_are_empty() {
        let mut accounts = vec![
            read(account(1, "Main", Chain::Ethereum, EVM), 1, &["0", "7"]),
            read(account(2, "Spending", Chain::Base, BASE), 1, &["0", "0"]),
        ];
        let holdings = Holdings::of(&accounts, 100);
        assert_eq!(totals(&holdings), [("USDC", "7")]);
        assert_eq!(holdings.coins[0].held.len(), 1);
        assert_eq!(holdings.counted, 2);

        accounts.remove(0);
        let holdings = Holdings::of(&accounts, 100);
        assert_eq!(totals(&holdings), [("ETH", "0"), ("USDC", "0")]);
        assert_eq!(holdings.coins[0].held.len(), 1);
    }

    #[test]
    fn locked_near_is_apart_and_monero_counts_its_total() {
        let accounts = [
            read(
                account(1, "Travel", Chain::Near, "sample.near"),
                1,
                &["48.5", "3"],
            ),
            read(account(2, "Monero", Chain::Monero, ""), 1, &["2.62", "2.5"]),
        ];
        let holdings = Holdings::of(&accounts, 100);
        assert_eq!(
            totals(&holdings),
            [("NEAR", "48.5"), ("NEAR locked", "3"), ("XMR", "2.62")]
        );
    }
}
