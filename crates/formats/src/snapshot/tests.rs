use super::*;
use voyager_core::demo;

const SATOSHI: &str = r#"{"version":1,"chain":"bitcoin","observed_at":1700000000,"balances":[{"symbol":"BTC","amount":"0.00000001"}]}"#;

#[test]
fn reads_and_writes_the_same_snapshot_on_every_network() {
    for chain in Chain::ALL {
        for observed_at in [1, 1_700_000_000, MAX_OBSERVED_AT] {
            let snapshot = Snapshot {
                chain,
                observed_at,
                balances: demo(chain),
            };
            let payload = write_snapshot(&snapshot).unwrap();
            assert_eq!(read_snapshot(&payload), Some(snapshot));
        }
    }
    let snapshot = read_snapshot(SATOSHI).unwrap();
    assert_eq!(snapshot.chain, Chain::Bitcoin);
    assert_eq!(snapshot.observed_at, 1_700_000_000);
    assert_eq!(snapshot.balances[0].amount, "0.00000001");
    assert_eq!(write_snapshot(&snapshot).as_deref(), Some(SATOSHI));
}

#[test]
fn refuses_to_write_what_it_would_not_read() {
    let good = read_snapshot(SATOSHI).unwrap();
    let mut late = good.clone();
    late.observed_at = MAX_OBSERVED_AT + 1;
    let mut never = good.clone();
    never.observed_at = 0;
    let mut other_chain = good.clone();
    other_chain.chain = Chain::Solana;
    let mut rounded = good.clone();
    rounded.balances[0].amount = "1.0".into();
    let mut empty = good;
    empty.balances.clear();
    for bad in [late, never, other_chain, rounded, empty] {
        assert_eq!(write_snapshot(&bad), None, "{bad:?}");
    }
}

#[test]
fn rejects_positional_duplicate_unknown_and_missing_fields() {
    for invalid in [
        r#"[1,"bitcoin",1700000000,[{"symbol":"BTC","amount":"1"}]]"#.to_owned(),
        SATOSHI.replace(
            r#"{"symbol":"BTC","amount":"0.00000001"}"#,
            r#"["BTC","1"]"#,
        ),
        SATOSHI.replace(r#""version":1"#, r#""version":1,"version":1"#),
        SATOSHI.replace(r#""version":1"#, r#""version":1,"address":"x""#),
        SATOSHI.replace(r#""version":1"#, r#""version":2"#),
        SATOSHI.replace("1700000000", "0"),
        SATOSHI.replace("1700000000", "253402300800"),
        SATOSHI.replace(r#""chain":"bitcoin","#, ""),
        SATOSHI[1..].to_owned(),
        String::new(),
    ] {
        assert_eq!(read_snapshot(&invalid), None, "{invalid}");
    }
}

#[test]
fn accepts_exactly_4096_bytes() {
    let at_limit = format!("{SATOSHI:<MAX_SNAPSHOT_BYTES$}");
    assert!(read_snapshot(&at_limit).is_some());
    assert!(read_snapshot(&(at_limit + " ")).is_none());
}
