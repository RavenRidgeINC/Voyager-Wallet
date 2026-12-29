use serde::Deserialize;
use std::io::Read;
use voyager_core::{Balance, Chain, validate};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    symbol: String,
    amount: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    version: u8,
    chain: String,
    balances: Vec<Entry>,
    observed_at: u64,
}

pub struct Snapshot {
    pub chain: Chain,
    pub balances: Vec<Balance>,
    pub observed_at: u64,
}

impl Snapshot {
    pub fn read(input: impl Read) -> Result<Self, &'static str> {
        const LIMIT: u64 = 4096;
        let mut bytes = Vec::new();
        input
            .take(LIMIT + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| "Cannot read snapshot")?;
        if bytes.len() > LIMIT as usize {
            return Err("Snapshot too large");
        }
        // Serde also accepts positional arrays for structs. Only named fields
        // belong on this wire, and the typed pass must still catch duplicate keys.
        let shape: serde_json::Value =
            serde_json::from_slice(&bytes).map_err(|_| "Invalid snapshot format")?;
        if !shape
            .get("balances")
            .and_then(|b| b.as_array())
            .is_some_and(|entries| entries.iter().all(serde_json::Value::is_object))
        {
            return Err("Expected named snapshot fields");
        }
        let raw: Input = serde_json::from_slice(&bytes).map_err(|_| "Invalid snapshot format")?;
        if raw.version != 1 || !(1..=253_402_300_799).contains(&raw.observed_at) {
            return Err("Invalid snapshot metadata");
        }
        let chain = Chain::parse(&raw.chain).ok_or("Unknown network")?;
        let balances: Vec<_> = raw
            .balances
            .into_iter()
            .map(|entry| Balance {
                symbol: entry.symbol,
                amount: entry.amount,
            })
            .collect();
        validate(chain, &balances)?;
        Ok(Self {
            chain,
            balances,
            observed_at: raw.observed_at,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"{"version":1,"chain":"bitcoin","observed_at":1700000000,"balances":[{"symbol":"BTC","amount":"0.00000001"}]}"#;

    #[test]
    fn accepts_one_exact_satoshi() {
        let data = Snapshot::read(SAMPLE.as_bytes()).unwrap();
        assert_eq!(data.chain, Chain::Bitcoin);
        assert_eq!(data.balances[0].amount, "0.00000001");
    }

    #[test]
    fn rejects_extra_data_and_mismatched_assets() {
        for bad in [
            r#"[1,"bitcoin",[["BTC","1"]],1700000000]"#.to_owned(),
            r#"{"version":1,"chain":"bitcoin","observed_at":1,"balances":[["BTC","1"]]}"#.to_owned(),
            r#"{"version":1,"version":1,"chain":"bitcoin","observed_at":1,"balances":[{"symbol":"BTC","amount":"1"}]}"#.to_owned(),
            SAMPLE.replace("bitcoin", "solana"),
            SAMPLE.replace("BTC", "XMR"),
            SAMPLE.replace("0.00000001", "1e8"),
            SAMPLE.replace("1700000000", "0"),
            SAMPLE.replace("1700000000", "253402300800"),
            SAMPLE.replace("\"version\":1", "\"version\":2"),
            SAMPLE.replace("\"version\":1", "\"extra\":1,\"version\":1"),
            SAMPLE.to_owned() + &" ".repeat(4096),
        ] {
            assert!(Snapshot::read(bad.as_bytes()).is_err());
        }
    }
}
