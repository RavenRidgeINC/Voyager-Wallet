use serde::{Deserialize, Serialize};
use serde_json::Value;
use voyager_core::{Balance, Chain, validate};

pub const MAX_SNAPSHOT_BYTES: usize = 4096;
const VERSION: u8 = 1;
// The latest Unix timestamp representable as an ISO 8601 four-digit year.
const MAX_OBSERVED_AT: u64 = 253_402_300_799;

/// One balance reading without an address. The file reports its own time and nothing proves its origin.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Snapshot {
    pub chain: Chain,
    pub observed_at: u64,
    pub balances: Vec<Balance>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    symbol: String,
    amount: String,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Envelope {
    version: u8,
    chain: String,
    observed_at: u64,
    balances: Vec<Entry>,
}

pub fn read_snapshot(payload: &str) -> Option<Snapshot> {
    if payload.len() > MAX_SNAPSHOT_BYTES {
        return None;
    }
    // Serde accepts positional structs. Check the JSON shape, then deserialize
    // the original input so duplicate keys are also rejected.
    let shape: Value = serde_json::from_str(payload).ok()?;
    let entries = shape.as_object()?.get("balances")?.as_array()?;
    if !entries.iter().all(Value::is_object) {
        return None;
    }
    let envelope: Envelope = serde_json::from_str(payload).ok()?;
    if envelope.version != VERSION || !(1..=MAX_OBSERVED_AT).contains(&envelope.observed_at) {
        return None;
    }
    let chain = Chain::parse(&envelope.chain)?;
    let balances: Vec<_> = envelope
        .balances
        .into_iter()
        .map(|Entry { symbol, amount }| Balance { symbol, amount })
        .collect();
    validate(chain, &balances).ok()?;
    Some(Snapshot {
        chain,
        observed_at: envelope.observed_at,
        balances,
    })
}

/// The same fields as `voyager snapshot`. `None` for a value that `read_snapshot` would refuse.
pub fn write_snapshot(snapshot: &Snapshot) -> Option<String> {
    let payload = serde_json::to_string(&Envelope {
        version: VERSION,
        chain: snapshot.chain.id().to_owned(),
        observed_at: snapshot.observed_at,
        balances: snapshot
            .balances
            .iter()
            .cloned()
            .map(|Balance { symbol, amount }| Entry { symbol, amount })
            .collect(),
    })
    .ok()?;
    (read_snapshot(&payload).as_ref() == Some(snapshot)).then_some(payload)
}

#[cfg(test)]
mod tests;
