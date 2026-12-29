use num_bigint::BigUint;
use serde_json::{Value, json};
use voyager_core::{Balance, Chain};

use crate::{Error, format_amount};

#[cfg(test)]
mod tests;

pub(crate) fn read(
    chain: Chain,
    address: &str,
    request: &mut impl FnMut(&str, Option<Value>) -> Result<Value, Error>,
) -> Result<(String, Vec<Balance>), Error> {
    let url = format!("https://{}", chain.provider());
    match chain {
        Chain::Ethereum | Chain::Base if valid_evm(address) => {
            read_evm(chain, address, &url, request)
        }
        Chain::Bitcoin => {
            let address = bitcoin_address(address).ok_or(Error::InvalidInput)?;
            read_bitcoin(&address, &url, request)
        }
        Chain::Solana if valid_solana(address) => read_solana(address, &url, request),
        Chain::Near if valid_near(address) => read_near(address, &url, request),
        _ => Err(Error::InvalidInput),
    }
}

fn valid_evm(address: &str) -> bool {
    address
        .strip_prefix("0x")
        .is_some_and(|digits| digits.len() == 40 && digits.bytes().all(|b| b.is_ascii_hexdigit()))
}

fn bitcoin_address(address: &str) -> Option<String> {
    if (26..=35).contains(&address.len())
        && address.starts_with(['1', '3'])
        && let Ok(decoded) = bs58::decode(address).with_check(None).into_vec()
        && decoded.len() == 21
        && matches!(decoded[0], 0 | 5)
    {
        return Some(address.to_owned());
    }

    if !(14..=90).contains(&address.len()) || !address.is_ascii() {
        return None;
    }
    let canonical = address.to_ascii_lowercase();
    if !canonical.starts_with("bc1")
        || (address != canonical && address != address.to_ascii_uppercase())
    {
        return None;
    }
    let (hrp, _, _) = bech32::segwit::decode(&canonical).ok()?;
    (hrp == bech32::hrp::BC).then_some(canonical)
}

fn valid_solana(address: &str) -> bool {
    (32..=44).contains(&address.len())
        && bs58::decode(address)
            .onto(&mut [0_u8; 32])
            .is_ok_and(|size| size == 32)
}

fn valid_near(address: &str) -> bool {
    if !(2..=64).contains(&address.len()) {
        return false;
    }

    let implicit_hex = address.len() == 64 && address.bytes().all(|b| b.is_ascii_hexdigit());
    let implicit_evm = address
        .strip_prefix("0x")
        .is_some_and(|suffix| suffix.len() == 40 && suffix.bytes().all(|b| b.is_ascii_hexdigit()));
    !implicit_hex
        && !implicit_evm
        && address.split(['_', '.', '-']).all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        })
}

fn rpc(
    request: &mut impl FnMut(&str, Option<Value>) -> Result<Value, Error>,
    url: &str,
    id: u64,
    method: &str,
    params: Value,
) -> Result<Value, Error> {
    let mut response = request(
        url,
        Some(json!({"jsonrpc":"2.0","id":id,"method":method,"params":params})),
    )?;
    let fields = response.as_object_mut().ok_or(Error::Unavailable)?;
    if fields.get("jsonrpc").and_then(Value::as_str) != Some("2.0")
        || fields.get("id").and_then(Value::as_u64) != Some(id)
        || fields.contains_key("error")
    {
        return Err(Error::Unavailable);
    }
    fields.remove("result").ok_or(Error::Unavailable)
}

fn hex_uint256(value: &Value, abi_word: bool) -> Result<BigUint, Error> {
    let digits = value
        .as_str()
        .and_then(|s| s.strip_prefix("0x"))
        .ok_or(Error::Unavailable)?;
    let valid_length = if abi_word {
        digits.len() == 64
    } else {
        (1..=64).contains(&digits.len()) && (digits.len() == 1 || !digits.starts_with('0'))
    };
    if !valid_length || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(Error::Unavailable);
    }
    BigUint::parse_bytes(digits.as_bytes(), 16).ok_or(Error::Unavailable)
}

fn balance(symbol: &str, raw: &str, decimals: usize) -> Balance {
    Balance {
        symbol: symbol.into(),
        amount: format_amount(raw, decimals),
    }
}

fn read_evm(
    chain: Chain,
    address: &str,
    url: &str,
    request: &mut impl FnMut(&str, Option<Value>) -> Result<Value, Error>,
) -> Result<(String, Vec<Balance>), Error> {
    let (chain_id, usdc) = match chain {
        Chain::Ethereum => (1_u32, "0xA0b86991c6218b36c1d19D4a2e9Eb0cE3606eB48"),
        Chain::Base => (8453_u32, "0x833589fCD6eDb6E08f4c7C32D4f71b54bdA02913"),
        _ => return Err(Error::InvalidInput),
    };
    let actual_chain = rpc(request, url, 1, "eth_chainId", json!([]))?;
    if hex_uint256(&actual_chain, false)? != BigUint::from(chain_id) {
        return Err(Error::Unavailable);
    }
    let block_tag = rpc(request, url, 2, "eth_blockNumber", json!([]))?;
    let block = hex_uint256(&block_tag, false)?;
    let native = rpc(
        request,
        url,
        3,
        "eth_getBalance",
        json!([address, block_tag]),
    )?;
    let native = hex_uint256(&native, false)?;
    let calldata = format!("0x70a08231{:0>64}", address[2..].to_ascii_lowercase());
    let token = rpc(
        request,
        url,
        4,
        "eth_call",
        json!([{"to": usdc, "data": calldata}, block_tag]),
    )?;
    let token = hex_uint256(&token, true)?;
    Ok((
        format!("Block {block}"),
        vec![
            balance("ETH", &native.to_string(), 18),
            balance("USDC", &token.to_string(), 6),
        ],
    ))
}

fn read_bitcoin(
    address: &str,
    url: &str,
    request: &mut impl FnMut(&str, Option<Value>) -> Result<Value, Error>,
) -> Result<(String, Vec<Balance>), Error> {
    let response = request(&format!("{url}/api/address/{address}"), None)?;
    if response["address"].as_str() != Some(address) {
        return Err(Error::Unavailable);
    }
    let stats = &response["chain_stats"];
    let funded = unsigned(&stats["funded_txo_sum"])?;
    let spent = unsigned(&stats["spent_txo_sum"])?;
    let units = funded.checked_sub(spent).ok_or(Error::Unavailable)?;
    Ok((
        "Confirmed".into(),
        vec![balance("BTC", &units.to_string(), 8)],
    ))
}

fn read_solana(
    address: &str,
    url: &str,
    request: &mut impl FnMut(&str, Option<Value>) -> Result<Value, Error>,
) -> Result<(String, Vec<Balance>), Error> {
    let result = rpc(
        request,
        url,
        1,
        "getBalance",
        json!([address, {"commitment":"finalized"}]),
    )?;
    let slot = unsigned(&result["context"]["slot"])?;
    let units = unsigned(&result["value"])?;
    Ok((
        format!("Slot {slot}"),
        vec![balance("SOL", &units.to_string(), 9)],
    ))
}

fn unsigned(value: &Value) -> Result<u64, Error> {
    value.as_u64().ok_or(Error::Unavailable)
}

fn near_units(value: &Value) -> Result<&str, Error> {
    let digits = value.as_str().ok_or(Error::Unavailable)?;
    if !(1..=39).contains(&digits.len())
        || (digits.len() > 1 && digits.starts_with('0'))
        || !digits.bytes().all(|b| b.is_ascii_digit())
        || digits.parse::<u128>().is_err()
    {
        return Err(Error::Unavailable);
    }
    Ok(digits)
}

fn read_near(
    address: &str,
    url: &str,
    request: &mut impl FnMut(&str, Option<Value>) -> Result<Value, Error>,
) -> Result<(String, Vec<Balance>), Error> {
    let result = rpc(
        request,
        url,
        1,
        "query",
        json!({"request_type":"view_account","finality":"final","account_id":address}),
    )?;
    let block = unsigned(&result["block_height"])?;
    let units = near_units(&result["amount"])?;
    let locked = near_units(&result["locked"])?;
    let mut balances = vec![balance("NEAR", units, 24)];
    if locked != "0" {
        balances.push(balance("NEAR locked", locked, 24));
    }
    Ok((format!("Block {block}"), balances))
}
