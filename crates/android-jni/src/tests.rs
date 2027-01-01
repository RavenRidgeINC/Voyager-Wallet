use super::*;
use serde_json::Value;
use voyager_formats::MAX_SNAPSHOT_BYTES;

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
    for timestamp in [1, 253_402_300_799_u64] {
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

fn parsed(json: &str) -> Value {
    serde_json::from_str(json).unwrap()
}

#[test]
fn fallbacks_have_the_documented_shape() {
    assert_eq!(parsed(UNRECOGNIZED), parsed(&inspect_address("hello")));
    let refused = preview("bitcoin", "BTC", "").unwrap();
    for error in [NO_PREVIEW, &refused] {
        assert!(parsed(error)["error"].is_string());
        assert_eq!(parsed(error).as_object().unwrap().len(), 1);
    }
}

#[test]
fn addresses_cross_as_network_names_and_codes() {
    let evm = "0x5aAeb6053F3E94C9b9A09f33669435E7Ef1BeAed";
    for (text, expected) in [
        (
            evm,
            json!({"secret":false,"chains":["ethereum","base","arbitrum","optimism","polygon"],"problem":null}),
        ),
        (
            &evm.replace("5aA", "5aa"),
            json!({"secret":false,"chains":[],"problem":"checksum"}),
        ),
        (
            "one two three four five six seven eight",
            json!({"secret":true,"chains":[],"problem":null}),
        ),
        ("", json!({"secret":false,"chains":[],"problem":null})),
    ] {
        assert_eq!(parsed(&inspect_address(text)), expected);
    }
    assert_eq!(normalize_address("base", evm).as_deref(), Some(evm));
    assert_eq!(normalize_address("polygon", evm).as_deref(), Some(evm));
    assert_eq!(normalize_address("solana", evm), None);
    assert_eq!(normalize_address("Base", evm), None);

    let zeros = "0".repeat(33);
    for (chain, second, code) in [
        ("base", &*evm.to_lowercase(), 1),
        ("base", &format!("0x5aa{zeros}eaed"), 2),
        ("base", &format!("0x5aa{zeros}aaed"), 0),
        ("base", "", 0),
        ("unknown", evm, 0),
    ] {
        assert_eq!(compare_addresses(chain, evm, second), code, "{second}");
    }
}

#[test]
fn the_sample_wallet_crosses_with_exact_amounts() {
    let accounts = parsed(&sample_accounts());
    let accounts = accounts.as_array().unwrap();
    assert_eq!(accounts.len(), 6);
    for account in accounts {
        assert_eq!(account.as_object().unwrap().len(), 4);
        assert!(demo_snapshot(account["chain"].as_str().unwrap()).is_some());
    }
    assert_eq!(
        parsed(&preview("ethereum", "USDC", "10,25").unwrap()),
        json!({"amount":"10.25","remaining":"1230.5","fee":"0.00126","fee_symbol":"ETH"})
    );
    let short = parsed(&preview("base", "USDC", "1").unwrap());
    assert!(
        short["error"]
            .as_str()
            .unwrap()
            .contains("0.00004 more ETH")
    );
    assert_eq!(preview("unknown", "USDC", "1"), None);

    assert_eq!(most("bitcoin", "BTC").as_deref(), Some("0.084185"));
    assert_eq!(most("bitcoin", "ETH"), None);
    assert_eq!(fee("base", "USDC").as_deref(), Some("0.00008"));
    assert_eq!(fee("bitcoin", "ETH"), None);
    assert_eq!(sample_cents("ETH", "1.245"), Some(373_500));
    assert_eq!(sample_cents("XMR unlocked", "1"), None);
    assert_eq!(sample_cents("BTC", &i64::MAX.to_string()), None);

    assert_eq!(sum("1240.75 356.4").as_deref(), Some("1597.15"));
    assert_eq!(sum("").as_deref(), Some("0"));
    assert_eq!(sum("1 x"), None);

    let address = "0x52908400098527886E0F7030069857D2E4169EE7";
    let shown = previews(&format!("{address} sample.near"));
    assert_eq!(shown, "0x5290…9EE7 sample.near");
    assert_eq!(previews(""), "");
}

#[test]
fn drawings_cross_as_flat_numbers() {
    let modules = qr_modules("sample-voyager.near").unwrap();
    assert_eq!(modules.len(), 25 * 25);
    assert!(modules.starts_with("1111111"));
    assert_eq!(qr_modules(&"a".repeat(107)), None);

    let numbers = planet("near", [50.0, 1.0, 1.0], false, -1).unwrap();
    let (mut rest, mut shapes) = (numbers.as_slice(), 0);
    while let [alpha, width, closed, count, points @ ..] = rest {
        assert!([0.0, 1.0].contains(closed));
        assert!((0.0..=1.0).contains(alpha) && *width >= 0.0);
        rest = &points[2 * *count as usize..];
        shapes += 1;
    }
    assert!(rest.is_empty() && shapes > 30);
    assert_eq!(planet("pluto", [50.0; 3], false, 0), None);
}
