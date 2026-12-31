use serde_json::{Value, json};
use voyager_core::Chain::{self, *};
use voyager_review::{MAX_BYTES, inspect_request, review};

const EVM: &str = "0x0000000000000000000000000000000000000b0b";
const XMR: &str = "4AdUndXHHZ6cfufTMvppY6JwXNouMBzSkbLYfpAV5Usx3skxNgYeYTRj5UzqtReoS44qo9mtmXCqY45DJ852K5Jv2684Rge";

#[test]
fn native_transfer_matrix() {
    for (chain, id, to, asset, value, remaining) in [
        (Ethereum, "main", EVM, "ETH", "1", "0.24458"),
        (Base, "spending", EVM, "ETH", "0.00002", "0"),
        (
            Bitcoin,
            "savings",
            "bc1qsamplepayeeqqqqqqqqqqqqqqqqqqqqqrxurnq",
            "BTC",
            "0.084185",
            "0",
        ),
        (
            Solana,
            "trading",
            "FriendPayee11111111111111111111111111111111",
            "SOL",
            "1",
            "11.749995",
        ),
        (Near, "travel", "sample-friend.near", "NEAR", "1", "47.4999"),
        (Monero, "monero", XMR, "XMR", "2.49997", "0.12"),
    ] {
        let request = json!({"kind":"transfer","network":chain.id(),"account":id,"recipient":to,"asset":asset,"amount":value});
        let r = inspect_request(chain, id, request.to_string().as_bytes()).unwrap();
        assert_eq!(r.changes[0].after, remaining);
        assert_eq!(r.recipient, to);
        assert_eq!(r.account, id);
        if chain == Monero {
            assert_eq!(r.changes[1].before, "2.5");
            assert_eq!(r.changes[1].after, "0");
        }
        assert!(review(chain, "other", to, asset, value).is_err());
        assert!(review(chain, id, to, asset, "-1").is_err());
    }
    assert!(review(Monero, "monero", XMR, "XMR", "2.499970000001").is_err());
    assert!(review(Base, "spending", EVM, "USDC", "1").is_err());
}

fn evm_request() -> Value {
    json!({"kind":"evm","chain_id":1,"from":"0x00000000000000000000000000000000000a11ce",
        "to":Ethereum.evm().unwrap().1,"value":"0x0",
        "data":format!("0xa9059cbb{:064x}{:064x}",0xb0b,10_250_000)})
}

#[test]
fn exact_token_and_fee_deltas() {
    let req = evm_request();
    let r = inspect_request(Ethereum, "main", req.to_string().as_bytes()).unwrap();
    assert_eq!((r.recipient.as_str(), r.amount.as_str()), (EVM, "10.25"));
    assert_eq!(r.changes[0].after, "1230.5");
    assert_eq!(r.changes[1].asset, "ETH");
    assert_eq!(r.changes[1].after, "1.24374");
    let mut native = req.clone();
    native["to"] = json!(EVM);
    native["value"] = json!("0x1");
    native["data"] = json!("0x");
    assert_eq!(
        inspect_request(Ethereum, "main", native.to_string().as_bytes())
            .unwrap()
            .amount,
        "0.000000000000000001"
    );
}

#[test]
fn no_implicit_contract_or_approval() {
    let req = evm_request();
    let call = req["data"].as_str().unwrap();
    for (field, value) in [
        ("chain_id", json!(8453)),
        ("to", json!(Base.evm().unwrap().1)),
        ("value", json!("0x1")),
        ("from", json!(EVM)),
        ("data", json!(call.replace("a9059cbb", "095ea7b3"))),
        ("data", json!(call.replace("a9059cbb", "deadbeef"))),
        ("data", json!(call.replace("a9059cbb0", "a9059cbb1"))),
        ("data", json!(format!("{call}00"))),
        ("data", json!(&call[..134])),
        (
            "data",
            json!(format!("0xa9059cbb{:064x}{}", 0xb0b, "f".repeat(64))),
        ),
        ("extra", json!(true)),
    ] {
        let mut bad = req.clone();
        bad[field] = value;
        assert!(
            inspect_request(Ethereum, "main", bad.to_string().as_bytes()).is_err(),
            "{field}"
        );
    }
}

#[test]
fn near_is_bound_to_the_requested_scope() {
    let req = json!({"kind":"near","network_id":"mainnet","signer_id":"sample-voyager.near","receiver_id":"sample-friend.near","actions":[{"Transfer":{"deposit":"1"}}]});
    assert!(inspect_request(Near, "travel", req.to_string().as_bytes()).is_ok());
    for (key, v) in [
        ("actions", json!([])),
        (
            "actions",
            json!([{"Transfer":{"deposit":"1"}},{"Transfer":{"deposit":"1"}}]),
        ),
        (
            "actions",
            json!([{"FunctionCall":{"method_name":"transfer"}}]),
        ),
        ("actions", json!([{"AddKey":{}}])),
        ("actions", json!([{"Transfer":{"deposit":"01"}}])),
        ("signer_id", json!("other.near")),
        ("network_id", json!("testnet")),
        ("receiver_id", json!("sample-voyagex.near")),
        ("receiver_id", json!("bad name.near")),
    ] {
        let mut bad = req.clone();
        bad[key] = v;
        assert!(
            inspect_request(Near, "travel", bad.to_string().as_bytes()).is_err(),
            "{key}"
        );
    }
}

#[test]
fn reject_duplicates_hidden_data_and_malformed_inputs() {
    let s = evm_request().to_string();
    for bad in [
        s.replacen('{', "{\"chain_id\":1,", 1),
        format!("{s}{s}"),
        format!("{s}{}", " ".repeat(MAX_BYTES)),
    ] {
        assert!(inspect_request(Ethereum, "main", bad.as_bytes()).is_err());
    }
    for to in [
        "sample.near",
        "0x0000000000000000000000000000000000000000",
        Ethereum.evm().unwrap().1,
        "0x00000000000000000000000000000000000a11ce",
    ] {
        assert!(review(Chain::Ethereum, "main", to, "ETH", "1").is_err());
    }
}

#[test]
fn explicit_near_names_and_cross_network_inputs() {
    for to in ["alice", "example.test-wallet", "alice.near"] {
        assert_eq!(
            review(Near, "travel", to, "NEAR", "1").unwrap().recipient,
            to
        );
    }
    for to in [
        "alice.near ",
        "alice near",
        EVM,
        "11111111111111111111111111111111",
        "bc1qsamplepayeeqqqqqqqqqqqqqqqqqqqqqrxurnq",
    ] {
        assert!(review(Near, "travel", to, "NEAR", "1").is_err());
    }
}
