use super::*;
use crate::{lookup_public, native::finish};
use std::collections::VecDeque;

const EVM_ADDRESS: &str = "0xaB0123456789AbcdEF0123456789abCDEf012345";
const BLOCK_TAG: &str = "0x20000000000001";
const BTC_ADDRESSES: [&str; 4] = [
    "1111111111111111111114oLvT2",
    "31h1vYVSYuKP6AhS86fbRdMw9XHieotbST",
    "bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4",
    "BC1PQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQQPQQENM",
];
const SOL_ADDRESS: &str = "11111111111111111111111111111111";
const NEAR_ACCOUNT: &str = "example.test-wallet.near";

fn reply(id: u64, result: Value) -> Value {
    json!({"jsonrpc":"2.0","id":id,"result":result})
}

type BalanceResult = Result<(String, Vec<Balance>), Error>;

fn read(
    chain: Chain,
    address: &str,
    respond: &mut impl FnMut(&str, Option<Value>) -> Result<Value, Error>,
) -> BalanceResult {
    finish(super::read(chain, address, &mut async |url, body| {
        respond(url, body)
    }))
}

fn evm_read(
    chain: Chain,
    responses: impl IntoIterator<Item = Value>,
) -> (BalanceResult, Vec<Value>) {
    let mut responses = VecDeque::from_iter(responses);
    let mut requests = Vec::new();

    let result = read(chain, EVM_ADDRESS, &mut |url, body| {
        assert_eq!(url, format!("https://{}", chain.provider()));
        requests.push(body.expect("EVM uses JSON-RPC POST"));
        Ok(responses.pop_front().expect("unexpected EVM request"))
    });

    assert!(responses.is_empty(), "not all EVM responses were consumed");
    (result, requests)
}

fn raw_balance(symbol: &str, amount: &str) -> Balance {
    Balance {
        symbol: symbol.into(),
        amount: amount.into(),
    }
}

#[test]
fn evm_uses_the_expected_chain_and_one_block_for_both_balances() {
    for (chain, chain_id, token, coin) in [
        (
            Chain::Ethereum,
            "0x1",
            "0xA0b86991c6218b36c1d19D4a2e9Eb0cE3606eB48",
            "ETH",
        ),
        (
            Chain::Base,
            "0x2105",
            "0x833589fCD6eDb6E08f4c7C32D4f71b54bdA02913",
            "ETH",
        ),
        (
            Chain::Arbitrum,
            "0xa4b1",
            "0xaf88d065e77c8cC2239327C5EDb3A432268e5831",
            "ETH",
        ),
        (
            Chain::Optimism,
            "0xa",
            "0x0b2C639c533813f4Aa9D7837CAf62653d097Ff85",
            "ETH",
        ),
        (
            Chain::Polygon,
            "0x89",
            "0x3c499c542cEF5E3811e1192ce70d8cC03d5c3359",
            "POL",
        ),
    ] {
        let (result, requests) = evm_read(
            chain,
            [
                reply(1, json!(chain_id)),
                reply(2, json!(BLOCK_TAG)),
                reply(3, json!("0x5ce0e9a56015fec5aadfa328ae398115")),
                reply(
                    4,
                    json!("0x000000000000000000000000000000000000000000001a249b1f10a06c96aff2"),
                ),
            ],
        );
        assert_eq!(
            requests,
            [
                json!({"jsonrpc":"2.0","id":1,"method":"eth_chainId","params":[]}),
                json!({"jsonrpc":"2.0","id":2,"method":"eth_blockNumber","params":[]}),
                json!({"jsonrpc":"2.0","id":3,"method":"eth_getBalance","params":[EVM_ADDRESS, BLOCK_TAG]}),
                json!({"jsonrpc":"2.0","id":4,"method":"eth_call","params":[{
                    "to":token,
                    "data":"0x70a08231000000000000000000000000ab0123456789abcdef0123456789abcdef012345"
                },BLOCK_TAG]}),
            ]
        );
        assert_eq!(
            result.unwrap(),
            (
                "Block 9007199254740993".into(),
                vec![
                    raw_balance(coin, "123456789012345678901.234567890123456789"),
                    raw_balance("USDC", "123456789012345678.901234"),
                ],
            )
        );
    }
}

#[test]
fn evm_withholds_address_when_chain_or_block_cannot_be_verified() {
    for responses in [
        vec![reply(1, json!("0x2105"))],
        vec![reply(1, json!("0x01"))],
        vec![reply(2, json!("0x1"))],
        vec![json!({"jsonrpc":"2.0","id":1})],
        vec![reply(1, json!("0x1")), reply(2, json!("latest"))],
        vec![reply(1, json!("0x1")), reply(2, Value::Null)],
    ] {
        let (result, requests) = evm_read(Chain::Ethereum, responses);
        assert!(matches!(result, Err(Error::Unavailable)));
        assert!(
            requests
                .iter()
                .all(|r| r["params"].as_array().is_some_and(Vec::is_empty))
        );
    }
}

#[test]
fn evm_rejects_malformed_values_and_partial_results() {
    for native in [
        json!("0x00"),
        json!(0),
        json!(format!("0x{}", "f".repeat(65))),
    ] {
        let (result, _) = evm_read(
            Chain::Ethereum,
            [
                reply(1, json!("0x1")),
                reply(2, json!(BLOCK_TAG)),
                reply(3, native),
            ],
        );
        assert!(matches!(result, Err(Error::Unavailable)));
    }
    for token in [
        reply(4, json!("0x0")),
        reply(4, json!(format!("0x{}", "00".repeat(64)))),
        json!({"jsonrpc":"2.0","id":4,"error":{"message":EVM_ADDRESS}}),
    ] {
        let (result, _) = evm_read(
            Chain::Ethereum,
            [
                reply(1, json!("0x1")),
                reply(2, json!(BLOCK_TAG)),
                reply(3, json!("0x0")),
                token,
            ],
        );
        assert!(matches!(result, Err(Error::Unavailable)));
    }
}

#[test]
fn evm_preserves_zero_and_one_token_base_unit() {
    let (result, _) = evm_read(
        Chain::Base,
        [
            reply(1, json!("0x2105")),
            reply(2, json!("0x1")),
            reply(3, json!("0x0")),
            reply(4, json!(format!("0x{:064x}", 1))),
        ],
    );
    assert_eq!(
        result.unwrap().1,
        [raw_balance("ETH", "0"), raw_balance("USDC", "0.000001")]
    );
}

#[test]
fn bitcoin_reads_confirmed_sums_for_mainnet_legacy_and_segwit_addresses() {
    for address in BTC_ADDRESSES {
        let canonical = if address.starts_with("BC1") {
            address.to_ascii_lowercase()
        } else {
            address.to_owned()
        };
        let mut requests = 0;
        let result = read(Chain::Bitcoin, address, &mut |url, body| {
            requests += 1;
            assert_eq!(
                url,
                format!("https://blockstream.info/api/address/{canonical}")
            );
            assert!(body.is_none());
            Ok(json!({
                "address": canonical,
                "chain_stats": {"funded_txo_sum":9007199254740993_u64,"spent_txo_sum":9007199254740992_u64},
                "mempool_stats": {"funded_txo_sum":987654321,"spent_txo_sum":0},
            }))
        });
        assert_eq!(requests, 1);
        assert_eq!(
            result.unwrap(),
            ("Confirmed".into(), vec![raw_balance("BTC", "0.00000001")])
        );
    }
}

#[test]
fn bitcoin_rejects_address_mismatch_malformed_stats_and_overspending() {
    let address = BTC_ADDRESSES[0];
    for response in [
        json!({"address":BTC_ADDRESSES[1],"chain_stats":{"funded_txo_sum":5,"spent_txo_sum":0}}),
        json!({"address":address,"chain_stats":{"funded_txo_sum":0,"spent_txo_sum":1}}),
        json!({"address":address,"chain_stats":{"funded_txo_sum":"5","spent_txo_sum":0}}),
        json!({"address":address,"mempool_stats":{"funded_txo_sum":5,"spent_txo_sum":0}}),
    ] {
        assert!(matches!(
            read(Chain::Bitcoin, address, &mut |_, _| Ok(response.clone())),
            Err(Error::Unavailable)
        ));
    }
}

#[test]
fn solana_requests_finalized_balance_and_keeps_u64_precision() {
    let result = read(Chain::Solana, SOL_ADDRESS, &mut |url, body| {
        assert_eq!(url, "https://api.mainnet-beta.solana.com");
        assert_eq!(
            body.unwrap(),
            json!({"jsonrpc":"2.0","id":1,"method":"getBalance","params":[SOL_ADDRESS,{"commitment":"finalized"}]})
        );
        Ok(serde_json::from_str(
            r#"{"jsonrpc":"2.0","id":1,"result":{"context":{"slot":9007199254740993},"value":18446744073709551615}}"#,
        )
        .unwrap())
    });
    assert_eq!(
        result.unwrap(),
        (
            "Slot 9007199254740993".into(),
            vec![raw_balance("SOL", "18446744073.709551615")],
        )
    );
}

#[test]
fn near_uses_final_view_account_and_keeps_both_amounts_exact() {
    let result = read(Chain::Near, NEAR_ACCOUNT, &mut |url, body| {
        assert_eq!(url, "https://rpc.mainnet.fastnear.com");
        assert_eq!(
            body.unwrap(),
            json!({"jsonrpc":"2.0","id":1,"method":"query","params":{
                "request_type":"view_account","finality":"final","account_id":NEAR_ACCOUNT
            }})
        );
        Ok(reply(
            1,
            json!({
                "block_height":9007199254740993_u64,
                "amount":"1234567890123456789012345",
                "locked":"100000000000000000000000",
            }),
        ))
    });
    assert_eq!(
        result.unwrap(),
        (
            "Block 9007199254740993".into(),
            vec![
                raw_balance("NEAR", "1.234567890123456789012345"),
                raw_balance("NEAR locked", "0.1"),
            ],
        )
    );

    let without_locked = read(Chain::Near, NEAR_ACCOUNT, &mut |_, _| {
        Ok(reply(
            1,
            json!({"block_height":25,"amount":"0","locked":"0"}),
        ))
    });
    assert_eq!(without_locked.unwrap().1, [raw_balance("NEAR", "0")]);
}

#[test]
fn rejects_invalid_or_ambiguous_inputs_before_egress() {
    let mut reject_input = |url: &str, _: Option<Value>| panic!("unexpected request to {url}");
    for (chain, invalid) in [
        (
            Chain::Ethereum,
            vec![
                String::new(),
                EVM_ADDRESS[..41].into(),
                format!("{EVM_ADDRESS}\n"),
                EVM_ADDRESS.replace("aB", "gz"),
                EVM_ADDRESS.replace("aB", "AB"),
                format!(" {EVM_ADDRESS}"),
            ],
        ),
        (
            Chain::Bitcoin,
            vec![
                "1111111111111111111114oLvT3".into(),
                "tb1qw508d6qejxtdg4y5r3zarvary0c5xw7kxpjzsx".into(),
                "BC1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4".into(),
                "bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t5".into(),
                format!("K{}", "1".repeat(51)),
                format!("{}/extra", BTC_ADDRESSES[0]),
                format!("{}\n", BTC_ADDRESSES[0]),
            ],
        ),
        (
            Chain::Solana,
            vec![
                SOL_ADDRESS[1..].into(),
                "1".repeat(33),
                "z".repeat(44),
                format!("0{}", &SOL_ADDRESS[1..]),
                format!("ed25519:{SOL_ADDRESS}"),
                "1".repeat(64),
                "[1,2,3]".into(),
                format!("{SOL_ADDRESS} "),
            ],
        ),
        (
            Chain::Near,
            vec![
                "a".into(),
                "Example.near".into(),
                "example..near".into(),
                "-example.near".into(),
                "example.near\n".into(),
                format!("ed25519:{SOL_ADDRESS}"),
                "a".repeat(64),
                format!("0x{}", "a".repeat(40)),
                "word another word".into(),
            ],
        ),
        (Chain::Monero, vec![String::new()]),
    ] {
        for address in invalid {
            assert!(matches!(
                read(chain, &address, &mut reject_input),
                Err(Error::InvalidInput)
            ));
        }
    }
}

#[test]
fn rejects_rpc_errors_and_non_integer_numbers() {
    for malicious_response in [
        r#"{"jsonrpc":"2.0","id":"1","result":{"context":{"slot":1},"value":0}}"#,
        r#"{"jsonrpc":"2.0","id":1,"error":null,"result":{"context":{"slot":1},"value":0}}"#,
        r#"{"jsonrpc":"2.0","id":1,"result":{"context":{"slot":1},"value":18446744073709551616}}"#,
        r#"{"jsonrpc":"2.0","id":1,"result":{"context":{"slot":-1},"value":0}}"#,
        r#"{"jsonrpc":"2.0","id":1,"result":{"context":{"slot":1},"value":0.5}}"#,
        r#"{"jsonrpc":"2.0","id":1,"result":{"context":{"slot":1},"value":1e3}}"#,
        r#"{"jsonrpc":"2.0","id":1,"result":{"value":1}}"#,
    ] {
        let result = read(Chain::Solana, SOL_ADDRESS, &mut |_, _| {
            Ok(serde_json::from_str(malicious_response).unwrap())
        });
        assert!(matches!(result, Err(Error::Unavailable)));
    }
}

#[test]
fn rejects_invalid_near_amounts() {
    for result in [
        json!({"block_height":25,"amount":"-1","locked":"0"}),
        json!({"block_height":25,"amount":"0"}),
        json!({"block_height":25,"amount":"340282366920938463463374607431768211456","locked":"0"}),
        json!({"block_height":25,"amount":"01","locked":"0"}),
    ] {
        assert!(matches!(
            read(Chain::Near, NEAR_ACCOUNT, &mut |_, _| Ok(reply(
                1,
                result.clone()
            ))),
            Err(Error::Unavailable)
        ));
    }
}

#[test]
fn browser_lookup_checks_input_answer_and_clock() {
    let run = |chain, address, observed_at, answer: Value| {
        let mut requests = 0;
        let result = finish(lookup_public(
            chain,
            address,
            observed_at,
            &mut async |url: &str, body| {
                requests += 1;
                assert_eq!(url, format!("https://{}", chain.provider()));
                assert_eq!(body.unwrap()["method"], "getBalance");
                Ok(answer.clone())
            },
        ));
        (result, requests)
    };
    let answer = |lamports: u64| reply(1, json!({"context":{"slot":7},"value":lamports}));

    let (result, requests) = run(Chain::Solana, SOL_ADDRESS, 1_700_000_000, answer(1));
    let reading = result.unwrap();
    assert_eq!(requests, 1);
    assert_eq!(reading.height, "Slot 7");
    assert_eq!(reading.balances, [raw_balance("SOL", "0.000000001")]);
    assert_eq!(reading.observed_at, 1_700_000_000);

    for observed_at in [0, 253_402_300_800] {
        let (result, _) = run(Chain::Solana, SOL_ADDRESS, observed_at, answer(1));
        assert!(matches!(result, Err(Error::Unavailable)));
    }
    let (result, _) = run(Chain::Solana, SOL_ADDRESS, 1, Value::Null);
    assert!(matches!(result, Err(Error::Unavailable)));
    for (chain, address) in [
        (Chain::Monero, ""),
        (Chain::Monero, SOL_ADDRESS),
        (Chain::Solana, ""),
        (Chain::Base, "0xAB0123456789abcdef0123456789abcdef012345"),
    ] {
        let (result, requests) = run(chain, address, 1, Value::Null);
        assert!(matches!(result, Err(Error::InvalidInput)));
        assert_eq!(requests, 0);
    }
}

#[test]
fn native_lookup_never_waits_for_a_stalled_answer() {
    assert_eq!(finish(async { Ok(1) }), Ok(1));
    assert_eq!(
        finish(std::future::pending::<Result<(), Error>>()),
        Err(Error::Unavailable)
    );
}
