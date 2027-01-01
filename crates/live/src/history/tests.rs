use super::*;
use crate::native::finish;
use serde_json::json;

const OWN: &str = "bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4";
const OTHER: &str = "1111111111111111111114oLvT2";
const TIME: u64 = 1_700_000_000;

fn id(number: u64) -> String {
    format!("{number:064x}")
}

fn coin(address: &str, value: u64) -> Value {
    json!({"scriptpubkey_address": address, "value": value})
}

/// The fields of Esplora that count here, and two that don't.
fn entry(number: u64, block: Option<u64>, from: &[Value], to: &[Value], fee: u64) -> Value {
    let from: Vec<_> = from
        .iter()
        .map(|coin| json!({"txid": id(0), "is_coinbase": false, "prevout": coin}))
        .collect();
    let status = match block {
        Some(height) => json!({"confirmed": true, "block_height": height, "block_time": TIME}),
        None => json!({"confirmed": false}),
    };
    json!({"txid": id(number), "version": 2, "vin": from, "vout": to, "fee": fee, "status": status})
}

fn gift(number: u64, block: Option<u64>) -> Value {
    entry(
        number,
        block,
        &[coin(OTHER, 1_500)],
        &[coin(OWN, 1_000)],
        500,
    )
}

fn ask(after: Option<&str>, answers: &[Value]) -> (Result<History, Error>, Vec<String>) {
    let mut asked = Vec::new();
    let result = finish(history_public(
        Chain::Bitcoin,
        OWN,
        after,
        &mut async |url: &str, body| {
            assert_eq!(body, None);
            asked.push(url.to_owned());
            Ok(answers[asked.len() - 1].clone())
        },
    ));
    (result, asked)
}

fn read(list: &[Value]) -> Result<History, Error> {
    ask(None, &[json!(900), json!(list)]).0
}

#[test]
fn amounts_count_this_address_only() {
    let all = [
        (
            [coin(OTHER, 9_000)].to_vec(),
            [coin(OWN, 5_000), coin(OTHER, 3_000), coin(OWN, 1)].to_vec(),
            (Kind::Received, "0.00005001", "0.00000999", false),
        ),
        (
            // The change comes back to this address.
            [coin(OWN, 100_000_000), coin(OWN, 5)].to_vec(),
            [coin(OTHER, 30_000_000), coin(OWN, 69_999_000)].to_vec(),
            (Kind::Sent, "0.30001005", "0.00001005", true),
        ),
        (
            // Somebody else pays as well, so nobody knows whose fee it is.
            [coin(OWN, 2_000), coin(OTHER, 2_000)].to_vec(),
            [json!({"value": 3_000})].to_vec(),
            (Kind::Sent, "0.00002", "0.00001", false),
        ),
        (
            [coin(OWN, 2_000), coin(OTHER, 2_000)].to_vec(),
            [coin(OWN, 3_500)].to_vec(),
            (Kind::Received, "0.000015", "0.000005", false),
        ),
        (
            [coin(OWN, 2_000), coin(OWN, 3_000)].to_vec(),
            [coin(OWN, 4_800), json!({"value": 0})].to_vec(),
            (Kind::Internal, "0.000002", "0.000002", true),
        ),
    ];
    for (from, to, expected) in all {
        let sum = |side: &[Value]| {
            side.iter()
                .map(|c| c["value"].as_u64().unwrap())
                .sum::<u64>()
        };
        let fee = sum(&from) - sum(&to);
        let history = read(&[entry(1, Some(900), &from, &to, fee)]).unwrap();
        let [one] = history.transactions.as_slice() else {
            panic!("one transaction")
        };
        let seen = (one.kind, &*one.amount, &*one.fee, one.paid);
        assert_eq!(seen, expected);
        assert_eq!(one.id, id(1));
    }
}

#[test]
fn new_coins_have_no_sender() {
    let mut mined = gift(1, Some(900));
    mined["vin"] = json!([{"is_coinbase": true, "prevout": null}]);
    mined["fee"] = json!(0);
    let history = read(&[mined.clone()]).unwrap();
    let one = &history.transactions[0];
    assert_eq!((one.kind, &*one.amount), (Kind::Received, "0.00001"));
    assert!(!one.paid);
    // Not next to other inputs, and not without saying so.
    for vin in [
        json!([{"is_coinbase": true, "prevout": null}, {"is_coinbase": false, "prevout": coin(OTHER, 1)}]),
        json!([{"is_coinbase": false, "prevout": null}]),
        json!([{"prevout": null}]),
        json!([]),
    ] {
        mined["vin"] = vin;
        assert_eq!(read(&[mined.clone()]), Err(Error::Unavailable));
    }
}

#[test]
fn the_first_page_asks_for_the_latest_block_and_older_ones_do_not() {
    let base = "https://blockstream.info/api";
    let (history, asked) = ask(None, &[json!(900), json!([])]);
    let empty = History {
        transactions: vec![],
        tip: Some(900),
        more: false,
    };
    assert_eq!(history, Ok(empty));
    let first = [
        format!("{base}/blocks/tip/height"),
        format!("{base}/address/{OWN}/txs"),
    ];
    assert_eq!(asked, first);

    let page: Vec<_> = (10..35).map(|n| gift(n, Some(900 - n))).collect();
    let (history, asked) = ask(Some(&id(9)), &[json!(page)]);
    let history = history.unwrap();
    assert_eq!((history.transactions.len(), history.tip), (25, None));
    assert!(history.more);
    assert_eq!(asked, [format!("{base}/address/{OWN}/txs/chain/{}", id(9))]);
    let (history, _) = ask(Some(&id(9)), &[json!(page[..24])]);
    assert!(!history.unwrap().more);
}

#[test]
fn an_empty_page_is_the_end_only_if_the_last_transaction_still_counts() {
    let last = id(9);
    for (status, end) in [
        (json!({"confirmed": true, "block_height": 800}), true),
        (json!({"confirmed": false}), false),
        (json!({}), false),
        (Value::Null, false),
    ] {
        let (history, asked) = ask(Some(&last), &[json!([]), status]);
        let empty = History {
            transactions: vec![],
            tip: None,
            more: false,
        };
        assert_eq!(
            history,
            if end {
                Ok(empty)
            } else {
                Err(Error::Unavailable)
            }
        );
        let status = format!("https://blockstream.info/api/tx/{last}/status");
        assert_eq!(asked[1..], [status]);
    }
}

#[test]
fn waiting_transactions_come_first_and_a_new_block_counts() {
    let history = read(&[
        gift(1, None),
        gift(2, None),
        gift(3, Some(901)),
        gift(4, Some(901)),
    ]);
    let history = history.unwrap();
    let blocks: Vec<_> = history.transactions.iter().map(|one| one.block).collect();
    assert_eq!(blocks, [None, None, Some((901, TIME)), Some((901, TIME))]);
    assert_eq!(history.tip, Some(901));
    for wrong in [
        vec![gift(1, Some(900)), gift(2, None)],
        vec![gift(1, Some(800)), gift(2, Some(801))],
        vec![gift(1, Some(800)), gift(1, Some(800))],
        (0..26).map(|n| gift(n, Some(800))).collect(),
        (0..51).map(|n| gift(n, None)).collect(),
    ] {
        assert_eq!(read(&wrong), Err(Error::Unavailable));
    }
    // An older page has neither waiting ones nor the one it starts after.
    for wrong in [gift(2, None), gift(1, Some(800))] {
        let (history, _) = ask(Some(&id(1)), &[json!([wrong])]);
        assert_eq!(history, Err(Error::Unavailable));
    }
}

#[test]
fn an_answer_that_does_not_add_up_is_refused() {
    let good = gift(1, Some(900));
    assert!(read(std::slice::from_ref(&good)).is_ok());
    let changes: [(&str, Value); 17] = [
        ("/txid", json!(id(1).to_uppercase().replace('0', "A"))),
        ("/txid", json!("1")),
        ("/txid", Value::Null),
        ("/fee", json!(499)),
        ("/fee", json!(-500)),
        ("/fee", json!("500")),
        ("/vin", Value::Null),
        ("/vin/0/prevout/value", json!(1_501)),
        ("/vin/0/prevout/value", json!(1.5)),
        ("/vin/0/is_coinbase", Value::Null),
        ("/vout/0/value", json!(SUPPLY + 1)),
        ("/vout/0/value", json!(u64::MAX)),
        ("/vout/0/scriptpubkey_address", json!(OTHER)),
        ("/vout/0/scriptpubkey_address", json!(OWN.to_uppercase())),
        ("/status/confirmed", json!("true")),
        ("/status/block_height", Value::Null),
        ("/status/block_time", json!(1_231_006_504)),
    ];
    for (path, value) in changes {
        let mut bad = good.clone();
        *bad.pointer_mut(path).unwrap() = value;
        assert_eq!(read(&[bad]), Err(Error::Unavailable), "{path}");
    }
    for answers in [
        [json!("900"), json!([])],
        [json!(900), json!({})],
        [json!(900), Value::Null],
    ] {
        assert_eq!(ask(None, &answers).0, Err(Error::Unavailable));
    }
}

#[test]
fn nothing_is_asked_for_unusable_input() {
    let long = format!("{}0", id(1));
    let upper = "A".repeat(64);
    for (chain, address, after) in [
        (Chain::Bitcoin, "", None),
        (
            Chain::Bitcoin,
            " bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4",
            None,
        ),
        (Chain::Bitcoin, OWN, Some("")),
        (Chain::Bitcoin, OWN, Some("../tip")),
        (Chain::Bitcoin, OWN, Some(&*long)),
        (Chain::Bitcoin, OWN, Some(&*upper)),
        (Chain::Ethereum, OWN, None),
        (Chain::Solana, "11111111111111111111111111111111", None),
        (Chain::Monero, "", None),
    ] {
        let mut nobody = async |_: &str, _| panic!("nothing may be sent");
        let work = history_public(chain, address, after, &mut nobody);
        assert_eq!(finish(work), Err(Error::InvalidInput));
    }
}
