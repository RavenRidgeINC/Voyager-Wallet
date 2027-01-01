//! Restricted input profiles, deliberately smaller than a general dApp RPC.
use super::{Chain, Review, review, sample};
use serde::Deserialize;
use voyager_formats::normalize;

pub const MAX_BYTES: usize = 4096;
const INVALID: &str = "Unsupported or malformed review request.";
const SCOPE: &str = "Request does not match the selected account or network.";

#[derive(Deserialize)]
#[serde(tag = "kind", deny_unknown_fields)]
enum Request {
    #[serde(rename = "transfer")]
    Transfer {
        network: String,
        account: String,
        recipient: String,
        asset: String,
        amount: String,
    },
    #[serde(rename = "evm")]
    Evm {
        chain_id: u32,
        from: String,
        to: String,
        value: String,
        data: String,
    },
    #[serde(rename = "near")]
    Near {
        network_id: String,
        signer_id: String,
        receiver_id: String,
        actions: [Action; 1],
    },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Action {
    #[serde(rename = "Transfer")]
    transfer: Transfer,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Transfer {
    deposit: String,
}

fn decimal(raw: u128, places: usize) -> String {
    let scale = 10u128.pow(places as u32);
    format!("{}.{:0places$}", raw / scale, raw % scale)
}

fn hex(value: &str) -> Result<&str, &'static str> {
    value
        .strip_prefix("0x")
        .filter(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or(INVALID)
}

pub fn inspect_request(chain: Chain, account: &str, bytes: &[u8]) -> Result<Review, String> {
    if bytes.len() > MAX_BYTES {
        return Err(INVALID.into());
    }
    let sender = sample(chain).filter(|a| a.id == account).ok_or(SCOPE)?;
    // Deserialize directly into structs so duplicates are never silently overwritten.
    match serde_json::from_slice(bytes).map_err(|_| INVALID)? {
        Request::Transfer {
            network,
            account: requested,
            recipient,
            asset,
            amount,
        } => {
            if network != chain.id() || requested != account {
                return Err(SCOPE.into());
            }
            review(chain, account, &recipient, &asset, &amount)
        }
        Request::Near {
            network_id,
            signer_id,
            receiver_id,
            actions: [action],
        } => {
            if chain != Chain::Near || network_id != "mainnet" || sender.address != signer_id {
                return Err(SCOPE.into());
            }
            // No key management, batches or function calls, even with zero deposit.
            let raw = action.transfer.deposit;
            if raw.starts_with('0') || !raw.bytes().all(|c| c.is_ascii_digit()) {
                return Err(INVALID.into());
            }
            let amount = decimal(raw.parse().map_err(|_| INVALID)?, 24);
            review(chain, account, &receiver_id, "NEAR", &amount)
        }
        Request::Evm {
            chain_id,
            from,
            to,
            value,
            data,
        } => {
            let (expected, usdc) = chain.evm().ok_or(SCOPE)?;
            if chain_id != expected
                || normalize(chain, &from).is_none()
                || !from.eq_ignore_ascii_case(sender.address)
            {
                return Err(SCOPE.into());
            }
            if data == "0x" {
                let raw = hex(&value)?;
                if raw.starts_with('0') {
                    return Err(INVALID.into());
                }
                let amount = decimal(u128::from_str_radix(raw, 16).map_err(|_| INVALID)?, 18);
                return review(chain, account, &to, chain.native(), &amount);
            }
            if normalize(chain, &to).is_none() || !to.eq_ignore_ascii_case(usdc) || value != "0x0" {
                return Err(
                    "Only the selected network's USDC contract with zero ETH is supported.".into(),
                );
            }
            let call = hex(&data)?;
            if call
                .get(..8)
                .is_some_and(|s| s.eq_ignore_ascii_case("095ea7b3"))
            {
                return Err("Token approvals are blocked. A spender could move tokens.".into());
            }
            // transfer(address,uint256), exactly two ABI words with canonical address padding.
            if call.len() != 136
                || !call[..8].eq_ignore_ascii_case("a9059cbb")
                || !call[8..32].bytes().all(|b| b == b'0')
            {
                return Err(INVALID.into());
            }
            let recipient = format!("0x{}", call[32..72].to_ascii_lowercase());
            let amount = decimal(
                u128::from_str_radix(&call[72..], 16).map_err(|_| INVALID)?,
                6,
            );
            review(chain, account, &recipient, "USDC", &amount)
        }
    }
}
