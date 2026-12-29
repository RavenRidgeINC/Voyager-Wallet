use super::*;
use std::{
    fs,
    io::Write,
    os::unix::fs::{PermissionsExt, symlink},
};

#[test]
fn requires_an_owner_only_regular_login_and_rejects_links() {
    let dir = env::temp_dir().join(format!("voyager-login-test-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let path = dir.join("rpc.login");
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&path)
        .unwrap();
    writeln!(file, "monero:synthetic-test-only").unwrap();
    drop(file);
    assert!(login(&path).is_ok());
    let link = dir.join("link");
    symlink(&path, &link).unwrap();
    assert!(login(&link).is_err());
    fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
    assert!(login(&path).is_err());
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
    for bad in [
        "monero:short",
        "other:synthetic-test-only",
        "monero:synthetic-test-only\nsecond",
        &"x".repeat(257),
    ] {
        fs::write(&path, bad).unwrap();
        assert!(login(&path).is_err());
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn local_rpc_requires_digest() {
    assert!(authorization("Basic realm=\"wallet\"", "test", "{}").is_err());
    let header = authorization(
        r#"Digest realm="wallet", nonce="sample", qop="auth""#,
        "synthetic-test-only",
        "{}",
    )
    .unwrap();
    assert!(header.starts_with("Digest "));
    assert!(!header.contains("synthetic-test-only"));
}

#[test]
fn reads_exact_all_account_balances() {
    let mut calls = Vec::new();
    let (height,balances)=query(|msg| {
        calls.push(msg);
        let data=if calls.len()==1 {json!({"height":123})} else {json!({"balance":9007199254740993_u64,"unlocked_balance":1,"multisig_import_needed":false})};
        Ok(json!({"jsonrpc":"2.0","id":"1","result":data}))
    }).unwrap();
    assert_eq!(
        calls,
        vec![
            json!({"jsonrpc":"2.0","id":"1","method":"get_height","params":{}}),
            json!({"jsonrpc":"2.0","id":"1","method":"get_balance","params":{"all_accounts":true,"strict":true}})
        ]
    );
    assert_eq!(height, "Wallet height 123 · sync not verified");
    assert_eq!(balances[0].amount, "9007.199254740993");
    assert_eq!(balances[1].amount, "0.000000000001");
}

#[test]
fn rejects_incomplete_or_inconsistent_data() {
    for data in [
        json!({}),
        json!({"balance":1,"unlocked_balance":2,"multisig_import_needed":false}),
        json!({"balance":1,"unlocked_balance":0,"multisig_import_needed":true}),
        json!({"balance":1.0,"unlocked_balance":0,"multisig_import_needed":false}),
    ] {
        assert!(
            query(|msg| {
                let result = if msg["method"] == "get_height" {
                    json!({"height":1})
                } else {
                    data.clone()
                };
                Ok(json!({"jsonrpc":"2.0","id":"1","result":result}))
            })
            .is_err()
        );
    }
    assert!(
        query(|_| Ok(json!({"jsonrpc":"2.0","id":"1","result":{"height":1},"error":null})))
            .is_err()
    );
}

#[test]
fn digest_response_reuses_the_challenged_connection() {
    use std::{
        io::{BufRead, BufReader},
        net::TcpListener,
        thread,
        time::Duration,
    };
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let endpoint = format!("http://{}/json_rpc", listener.local_addr().unwrap());
    let server = thread::spawn(move || {
        let (socket, _) = listener.accept().unwrap();
        socket
            .set_read_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        let mut stream = BufReader::new(socket);
        for turn in 0..2 {
            let mut headers = String::new();
            while !headers.ends_with("\r\n\r\n") {
                assert!(stream.read_line(&mut headers).unwrap() > 0);
            }
            let headers = headers.to_ascii_lowercase();
            assert!(headers.starts_with("post /json_rpc "));
            assert_eq!(headers.contains("\r\nauthorization: digest "), turn == 1);
            assert!(!headers.contains("synthetic-test-only"));
            let size: usize = headers
                .lines()
                .find_map(|line| line.strip_prefix("content-length: "))
                .unwrap()
                .parse()
                .unwrap();
            let mut bytes = vec![0; size];
            stream.read_exact(&mut bytes).unwrap();
            assert_eq!(bytes, b"{}");
            let response = if turn == 0 {
                "HTTP/1.1 401 Unauthorized\r\nWWW-Authenticate: Digest qop=\"auth\",algorithm=MD5,realm=\"monero-rpc\",nonce=\"test-only\"\r\nContent-Length: 9\r\n\r\nchallenge"
            } else {
                "HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n{}"
            };
            stream.get_mut().write_all(response.as_bytes()).unwrap();
        }
    });
    let result = call(
        &transport::agent(false),
        &endpoint,
        "synthetic-test-only",
        json!({}),
    );
    server.join().unwrap();
    assert_eq!(result.unwrap(), json!({}));
}
