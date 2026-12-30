mod bridge;

use serde_json::json;
use voyager_core::{Balance, Chain, SAMPLE_ACCOUNTS, demo};
use voyager_drawing::{Shape, qr};
use voyager_formats::{Inspection, Likeness, Problem, compare, inspect, read_snapshot};

/// Also the answer to text that is too long to be an address.
const UNRECOGNIZED: &str = r#"{"secret":false,"chains":[],"problem":"unrecognized"}"#;
const NO_PREVIEW: &str = r#"{"error":"Check the amount and try again."}"#;

fn demo_snapshot(chain: &str) -> Option<String> {
    let balances: Vec<_> = demo(Chain::parse(chain)?)
        .into_iter()
        .map(|Balance { symbol, amount }| json!({"symbol": symbol, "amount": amount}))
        .collect();
    // No import accepts this time, so sample balances cannot pass as real ones.
    let snapshot = json!({"version": 1, "chain": chain, "observed_at": 0, "balances": balances});
    Some(snapshot.to_string())
}

fn validate_snapshot(payload: &str) -> bool {
    read_snapshot(payload).is_some()
}

fn sample_accounts() -> String {
    let accounts = SAMPLE_ACCOUNTS.map(|account| {
        json!({
            "id": account.id,
            "name": account.name,
            "chain": account.chain.id(),
            "address": account.address,
        })
    });
    json!(accounts).to_string()
}

fn inspect_address(text: &str) -> String {
    let Inspection {
        secret,
        chains,
        problem,
    } = inspect(text);
    let chains: Vec<_> = chains.into_iter().map(Chain::id).collect();
    let problem = problem.map(|problem| match problem {
        Problem::Unrecognized => "unrecognized",
        Problem::Checksum(_) => "checksum",
    });
    json!({"secret": secret, "chains": chains, "problem": problem}).to_string()
}

fn normalize_address(chain: &str, text: &str) -> Option<String> {
    voyager_formats::normalize(Chain::parse(chain)?, text)
}

fn compare_addresses(chain: &str, first: &str, second: &str) -> i32 {
    match Chain::parse(chain).map(|chain| compare(chain, first, second)) {
        Some(Likeness::Same) => 1,
        Some(Likeness::Lookalike) => 2,
        Some(Likeness::Different) | None => 0,
    }
}

fn previews(addresses: &str) -> String {
    let addresses: Vec<_> = addresses.split_whitespace().collect();
    voyager_formats::previews(&addresses).join(" ")
}

fn preview(chain: &str, symbol: &str, amount: &str) -> Option<String> {
    let result = match voyager_core::preview(Chain::parse(chain)?, symbol, amount) {
        Ok(item) => json!({
            "amount": item.amount,
            "remaining": item.remaining,
            "fee": item.fee,
            "fee_symbol": item.fee_symbol,
        }),
        Err(error) => json!({"error": error}),
    };
    Some(result.to_string())
}

fn most(chain: &str, symbol: &str) -> Option<String> {
    voyager_core::most(Chain::parse(chain)?, symbol)
}

fn fee(chain: &str, symbol: &str) -> Option<String> {
    voyager_core::fee(Chain::parse(chain)?, symbol).map(|(amount, _)| amount)
}

fn sample_cents(symbol: &str, amount: &str) -> Option<i64> {
    voyager_core::sample_cents(symbol, amount)?.try_into().ok()
}

fn sum(amounts: &str) -> Option<String> {
    voyager_core::sum(amounts.split_whitespace())
}

fn qr_modules(text: &str) -> Option<String> {
    let modules = qr(text)?.dark.into_iter();
    Some(modules.map(|dark| if dark { '1' } else { '0' }).collect())
}

fn planet(chain: &str, [radius, spin, known]: [f32; 3], dark: bool, hand: i32) -> Option<Vec<f32>> {
    let shapes = voyager_drawing::planet(&voyager_drawing::Planet {
        chain: Chain::parse(chain)?,
        radius,
        spin,
        known,
        dark,
        hand: hand.cast_unsigned(),
    });
    Some(flatten(&shapes))
}

/// One array crosses the boundary faster than a Java object per shape. `NativeWallet.kt` describes the order.
fn flatten(shapes: &[Shape]) -> Vec<f32> {
    let length = shapes.iter().map(|shape| 4 + 2 * shape.points.len()).sum();
    let mut numbers = Vec::with_capacity(length);
    for shape in shapes {
        numbers.extend([
            shape.alpha,
            shape.width,
            f32::from(u8::from(shape.closed)),
            shape.points.len() as f32,
        ]);
        numbers.extend(shape.points.iter().flatten());
    }
    numbers
}

fn session_ready(fill: impl FnOnce(&mut [u8]) -> Result<(), getrandom::Error>) -> bool {
    // Sample fresh OS randomness for readiness and discard it at the boundary.
    let mut probe = [0_u8; 32];
    fill(&mut probe).is_ok()
}

#[cfg(test)]
mod tests;
