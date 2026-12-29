use crate::{Error, format_amount, transport};
use http_auth::{PasswordClient, PasswordParams};
use rustix::{fs::OFlags, process::getuid};
use serde_json::{Value, json};
use std::{
    env,
    fs::OpenOptions,
    io::Read,
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::Path,
};
use voyager_core::Balance;
use zeroize::Zeroizing;

const RPC: &str = "http://127.0.0.1:18082/json_rpc";

fn login(path: &Path) -> Result<Zeroizing<String>, Error> {
    let file = OpenOptions::new()
        .read(true)
        .custom_flags((OFlags::NOFOLLOW | OFlags::NONBLOCK).bits() as i32)
        .open(path)
        .map_err(|_| Error::Unavailable)?;
    let info = file.metadata().map_err(|_| Error::Unavailable)?;
    if !info.is_file()
        || info.uid() != getuid().as_raw()
        || !matches!(info.mode() & 0o7777, 0o400 | 0o600)
        || info.len() > 256
    {
        return Err(Error::Unavailable);
    }
    let mut text = Zeroizing::new(String::with_capacity(257));
    file.take(257)
        .read_to_string(&mut text)
        .map_err(|_| Error::Unavailable)?;
    if text.len() > 256 {
        return Err(Error::Unavailable);
    }
    let password = text
        .trim_end_matches(['\n', '\r'])
        .strip_prefix("monero:")
        .ok_or(Error::Unavailable)?;
    if !(16..=128).contains(&password.len())
        || !password
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"+/=_-".contains(&b))
    {
        return Err(Error::Unavailable);
    }
    Ok(Zeroizing::new(password.into()))
}

fn authorization(challenge: &str, password: &str, body: &str) -> Result<String, Error> {
    let Ok(PasswordClient::Digest(mut client)) = PasswordClient::try_from(challenge) else {
        return Err(Error::Unavailable);
    };
    client
        .respond(&PasswordParams {
            username: "monero",
            password,
            uri: "/json_rpc",
            method: "POST",
            body: Some(body.as_bytes()),
        })
        .map_err(|_| Error::Unavailable)
}

pub(crate) fn read() -> Result<(String, Vec<Balance>), Error> {
    let path = env::var_os("VOYAGER_MONERO_LOGIN_FILE").ok_or(Error::Unavailable)?;
    let password = login(Path::new(&path))?;
    let agent = transport::agent(false);
    query(|message| call(&agent, RPC, &password, message))
}

fn call(
    agent: &ureq::Agent,
    endpoint: &str,
    password: &str,
    message: Value,
) -> Result<Value, Error> {
    let body = message.to_string();
    let post = || agent.post(endpoint).content_type("application/json");
    let mut response = post()
        .send(body.as_bytes())
        .map_err(|_| Error::Unavailable)?;
    if response.status() != 401 {
        return Err(Error::Unavailable);
    }
    let challenge = response
        .headers()
        .get("www-authenticate")
        .and_then(|v| v.to_str().ok())
        .ok_or(Error::Unavailable)?;
    let header = authorization(challenge, password, &body)?;
    // Wallet RPC binds the Digest challenge to this connection. Finish the
    // bounded challenge response so the agent can reuse the socket.
    response
        .body_mut()
        .with_config()
        .limit(16_384)
        .read_to_vec()
        .map_err(|_| Error::Unavailable)?;
    drop(response);
    let response = post()
        .header("Authorization", header)
        .send(body.as_bytes())
        .map_err(|_| Error::Unavailable)?;
    transport::decode(response)
}

fn query(
    mut send: impl FnMut(Value) -> Result<Value, Error>,
) -> Result<(String, Vec<Balance>), Error> {
    let mut call = |method: &str, params: Value| {
        let mut msg = send(json!({"jsonrpc":"2.0","id":"1","method":method,"params":params}))?;
        if msg["jsonrpc"] != "2.0"
            || msg["id"] != "1"
            || msg.get("error").is_some()
            || !msg["result"].is_object()
        {
            return Err(Error::Unavailable);
        }
        Ok(msg["result"].take())
    };
    let height = call("get_height", json!({}))?["height"]
        .as_u64()
        .ok_or(Error::Unavailable)?;
    let result = call("get_balance", json!({"all_accounts":true,"strict":true}))?;
    let total = result["balance"].as_u64().ok_or(Error::Unavailable)?;
    let unlocked = result["unlocked_balance"]
        .as_u64()
        .ok_or(Error::Unavailable)?;
    if unlocked > total || result["multisig_import_needed"] != false {
        return Err(Error::Unavailable);
    }
    let xmr = |symbol: &str, n: u64| Balance {
        symbol: symbol.into(),
        amount: format_amount(&n.to_string(), 12),
    };
    Ok((
        format!("Wallet height {height} · sync not verified"),
        vec![xmr("XMR total", total), xmr("XMR unlocked", unlocked)],
    ))
}

#[cfg(test)]
mod tests;
