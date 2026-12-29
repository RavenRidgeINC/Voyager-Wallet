mod bridge;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use voyager_core::{Balance, Chain, demo, validate};

const SNAPSHOT_VERSION: u8 = 1;
const MAX_SNAPSHOT_BYTES: usize = 4096;
// The latest Unix timestamp representable as an ISO 8601 four-digit year.
const MAX_OBSERVED_AT: u64 = 253_402_300_799;

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    symbol: String,
    amount: String,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Snapshot {
    version: u8,
    chain: String,
    observed_at: u64,
    balances: Vec<Entry>,
}

fn demo_snapshot(chain: &str) -> Option<String> {
    let network = Chain::parse(chain)?;
    let balances = demo(network)
        .into_iter()
        .map(|Balance { symbol, amount }| Entry { symbol, amount })
        .collect();
    serde_json::to_string(&Snapshot {
        version: SNAPSHOT_VERSION,
        chain: chain.to_owned(),
        observed_at: 0,
        balances,
    })
    .ok()
}

fn validate_snapshot(payload: &str) -> bool {
    if payload.len() > MAX_SNAPSHOT_BYTES {
        return false;
    }

    // Serde accepts positional structs. Check the JSON shape, then deserialize
    // the original input so duplicate keys are also rejected.
    let Ok(Value::Object(shape)) = serde_json::from_str(payload) else {
        return false;
    };
    if !shape
        .get("balances")
        .and_then(Value::as_array)
        .is_some_and(|entries| entries.iter().all(Value::is_object))
    {
        return false;
    }
    let Ok(snapshot) = serde_json::from_str::<Snapshot>(payload) else {
        return false;
    };
    if snapshot.version != SNAPSHOT_VERSION
        || !(1..=MAX_OBSERVED_AT).contains(&snapshot.observed_at)
    {
        return false;
    }
    let Some(chain) = Chain::parse(&snapshot.chain) else {
        return false;
    };
    let balances: Vec<_> = snapshot
        .balances
        .into_iter()
        .map(|Entry { symbol, amount }| Balance { symbol, amount })
        .collect();
    validate(chain, &balances).is_ok()
}

fn session_ready(fill: impl FnOnce(&mut [u8]) -> Result<(), getrandom::Error>) -> bool {
    // Sample fresh OS randomness for readiness and discard it at the boundary.
    let mut probe = [0_u8; 32];
    fill(&mut probe).is_ok()
}

#[cfg(test)]
mod tests;
