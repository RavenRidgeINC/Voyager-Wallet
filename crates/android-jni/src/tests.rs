use super::*;

const SATOSHI: &str = r#"{"version":1,"chain":"bitcoin","observed_at":1700000000,"balances":[{"symbol":"BTC","amount":"0.00000001"}]}"#;

#[test]
fn demo_uses_the_core_balances_and_cannot_be_imported_as_real() {
    for id in ["ethereum", "base", "bitcoin", "solana", "near", "monero"] {
        let payload = demo_snapshot(id).expect("known chain");
        let value: Value = serde_json::from_str(&payload).unwrap();
        let chain = Chain::parse(id).unwrap();
        let expected: Vec<_> = demo(chain)
            .into_iter()
            .map(|Balance { symbol, amount }| serde_json::json!({"symbol": symbol, "amount": amount}))
            .collect();
        assert_eq!(
            value,
            serde_json::json!({"version": 1, "chain": id, "observed_at": 0, "balances": expected})
        );
        assert!(!validate_snapshot(&payload));
        assert!(validate_snapshot(
            &payload.replace("\"observed_at\":0", "\"observed_at\":1")
        ));
    }
    for id in ["", "Ethereum", "bitcoin\n", "unknown"] {
        assert!(demo_snapshot(id).is_none());
    }
}

#[test]
fn accepts_exact_base_units_and_valid_timestamp_edges() {
    assert!(validate_snapshot(SATOSHI));
    for timestamp in [1, MAX_OBSERVED_AT] {
        assert!(validate_snapshot(
            &SATOSHI.replace("1700000000", &timestamp.to_string())
        ));
    }
    assert!(validate_snapshot(
        &SATOSHI.replace("0.00000001", "184467440737.09551615")
    ));
}

#[test]
fn rejects_invalid_metadata_or_balances() {
    for invalid in [
        SATOSHI.replace("bitcoin", "BITCOIN"),
        SATOSHI.replace("bitcoin", "solana"),
        SATOSHI.replace("\"version\":1", "\"version\":2"),
        SATOSHI.replace("\"version\":1", "\"version\":\"1\""),
        SATOSHI.replace("1700000000", "0"),
        SATOSHI.replace("1700000000", "-1"),
        SATOSHI.replace("1700000000", "1700000000.0"),
        SATOSHI.replace("1700000000", "253402300800"),
        SATOSHI.replace("0.00000001", "0.000000001"),
        SATOSHI.replace("0.00000001", "1e-8"),
        SATOSHI.replace("0.00000001", "1.0"),
        SATOSHI.replace("0.00000001", "184467440737.09551616"),
        SATOSHI.replace("\"0.00000001\"", "0.00000001"),
    ] {
        assert!(!validate_snapshot(&invalid), "{invalid}");
    }
}

#[test]
fn requires_named_fields_and_rejects_duplicates_unknowns_and_trailing_input() {
    for invalid in [
        r#"[1,"bitcoin",1700000000,[{"symbol":"BTC","amount":"1"}]]"#.to_owned(),
        SATOSHI.replace(
            r#"{"symbol":"BTC","amount":"0.00000001"}"#,
            r#"["BTC","1"]"#,
        ),
        SATOSHI.replace(r#""version":1"#, r#""version":1,"version":1"#),
        SATOSHI.replace(r#""symbol":"BTC"#, r#""symbo\u006c":"BTC","symbol":"BTC"#),
        SATOSHI.replace(r#""version":1"#, r#""version":1,"extra":null"#),
        SATOSHI.replace(r#""symbol":"BTC"#, r#""extra":null,"symbol":"BTC"#),
        SATOSHI.replace(r#""version":1,"#, ""),
        SATOSHI.replace(r#""symbol":"BTC","#, ""),
        format!("{SATOSHI}{{}}"),
        SATOSHI[..SATOSHI.len() - 1].to_owned(),
        "null".to_owned(),
    ] {
        assert!(!validate_snapshot(&invalid), "{invalid}");
    }
}

#[test]
fn enforces_the_utf8_input_byte_limit() {
    let at_limit = format!(
        "{SATOSHI}{}",
        " ".repeat(MAX_SNAPSHOT_BYTES - SATOSHI.len())
    );
    assert_eq!(at_limit.len(), MAX_SNAPSHOT_BYTES);
    assert!(validate_snapshot(&at_limit));
    assert!(!validate_snapshot(&(at_limit + " ")));
}

#[test]
fn startup_requests_exactly_32_bytes_and_fails_closed_when_source_fails() {
    assert!(session_ready(|bytes| {
        assert_eq!(bytes.len(), 32);
        bytes.fill(0x55);
        Ok(())
    }));
    assert!(!session_ready(|bytes| {
        assert_eq!(bytes.len(), 32);
        bytes[0] = 0x55;
        Err(getrandom::Error::UNSUPPORTED)
    }));
}

#[test]
fn startup_can_sample_the_host_os() {
    assert!(session_ready(getrandom::fill));
}
