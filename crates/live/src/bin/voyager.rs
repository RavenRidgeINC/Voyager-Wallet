use serde_json::{Value, json};
use std::{
    env,
    io::{self, Read},
    process::ExitCode,
};
use voyager_core::{Chain, preview};
use voyager_live::{Error, Reading, lookup};

const HELP: &str = "Voyager read-only CLI
  voyager snapshot <network> <public-address>
  voyager snapshot monero
  voyager balances <network> [public-address]
  voyager review <network> <sample-account-id>  (offline JSON from stdin)
  voyager preview <network> <symbol> <demo-amount>

Networks: ethereum, base, arbitrum, optimism, polygon, bitcoin, solana, near, monero.
Snapshot and balances perform one lookup. Public providers see the address and your IP.
Monero requires VOYAGER_MONERO_LOGIN_FILE and a local wallet RPC. Preview is offline.
Arguments may be recorded in shell history. Never supply a private key or recovery phrase.";

fn run(
    args: &[&str],
    read: impl FnOnce(Chain, &str) -> Result<Reading, Error>,
) -> Result<Value, String> {
    if let ["preview", network, symbol, amount] = args {
        let chain = Chain::parse(network).ok_or(HELP)?;
        let item = preview(chain, symbol, amount)?;
        return Ok(
            json!({"mode":"offline demo","chain":network,"symbol":symbol,"amount":item.amount,
            "remaining":item.remaining,"fee":item.fee,"fee_symbol":item.fee_symbol}),
        );
    }
    let (command, network, address) = match args {
        [cmd, "monero"] => (*cmd, "monero", ""),
        [cmd, network, address] if *network != "monero" && !address.is_empty() => {
            (*cmd, *network, *address)
        }
        _ => return Err(HELP.into()),
    };
    let chain = Chain::parse(network).ok_or(HELP)?;
    if !matches!(command, "snapshot" | "balances") {
        return Err(HELP.into());
    }
    let reading = read(chain, address).map_err(|error| match error {
        Error::InvalidInput => "Check the public address and network.",
        Error::Unavailable if chain == Chain::Monero => {
            "Check the local wallet RPC, login file and sync status."
        }
        Error::Unavailable => "Balance unavailable. Check the provider and try again later.",
    })?;
    if command == "balances" && chain.evm().is_some() {
        let block = reading
            .height
            .strip_prefix("Block ")
            .ok_or("Missing block number.")?;
        let [native, usdc] = reading.balances.as_slice() else {
            return Err("Missing EVM balance.".into());
        };
        return Ok(
            json!({"network":chain.name(),"block":block,(native.symbol.as_str()):native.amount,"USDC":usdc.amount}),
        );
    }
    let balances: Vec<_> = reading
        .balances
        .iter()
        .map(|entry| json!({"symbol":entry.symbol,"amount":entry.amount}))
        .collect();
    let mut data =
        json!({"version":1,"chain":network,"observed_at":reading.observed_at,"balances":balances});
    if command == "balances" {
        data["height"] = Value::String(reading.height);
    }
    Ok(data)
}

fn read_review(network: &str, account: &str, input: impl Read) -> Result<Value, String> {
    let chain = Chain::parse(network).ok_or(HELP)?;
    let mut bytes = Vec::new();
    input
        .take(voyager_review::MAX_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "Cannot read request.")?;
    let review = voyager_review::inspect_request(chain, account, &bytes)?;
    serde_json::to_value(review).map_err(|_| "Cannot display review.".into())
}

fn main() -> ExitCode {
    let args: Vec<_> = env::args().skip(1).collect();
    let inputs: Vec<_> = args.iter().map(String::as_str).collect();
    if matches!(inputs.as_slice(), [] | ["--help"] | ["-h"]) {
        println!("{HELP}");
        return ExitCode::SUCCESS;
    }
    let result = match inputs.as_slice() {
        ["review", network, account] => read_review(network, account, io::stdin().lock()),
        _ => run(&inputs, lookup),
    };
    match result {
        Ok(data) => {
            println!("{data}");
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use voyager_core::demo;

    #[test]
    fn evm_balances_preserve_the_original_string_fields() {
        for (network, name, sample, coin, amount, usdc) in [
            (
                "ethereum",
                "Ethereum",
                Chain::Base,
                "ETH",
                "0.00004",
                "356.4",
            ),
            ("base", "Base", Chain::Base, "ETH", "0.00004", "356.4"),
            ("polygon", "Polygon", Chain::Polygon, "POL", "82", "35.5"),
        ] {
            let data = run(&["balances", network, "example"], |_, _| {
                Ok(Reading {
                    height: "Block 9007199254740993".into(),
                    balances: demo(sample),
                    observed_at: 1700000000,
                })
            })
            .unwrap();
            assert_eq!(
                data,
                json!({"network":name,"block":"9007199254740993",coin:amount,"USDC":usdc})
            );
        }
    }

    #[test]
    fn snapshot_excludes_addresses_height_and_login_data() {
        let data = run(&["snapshot", "near", "wrap.near"], |chain, address| {
            assert_eq!((chain, address), (Chain::Near, "wrap.near"));
            Ok(Reading {
                height: "Block 123".into(),
                balances: demo(chain),
                observed_at: 1700000000,
            })
        })
        .unwrap();
        assert_eq!(
            data,
            json!({"version":1,"chain":"near","observed_at":1700000000,"balances":[{"symbol":"NEAR","amount":"48.5"}]})
        );
    }

    #[test]
    fn invalid_arguments_and_previews_do_not_call_providers() {
        for args in [
            &["snapshot", "near"][..],
            &["snapshot", "unknown", "foo"],
            &["snapshot", "monero", "x"],
            &["wrong", "base", "x"],
            &["snapshot", "near", "foo", "bar"],
        ] {
            assert!(run(args, |_, _| panic!("unexpected request")).is_err());
        }
        let result = run(&["preview", "bitcoin", "BTC", "0.08418499"], |_, _| {
            panic!("unexpected request")
        })
        .unwrap();
        assert_eq!(result["remaining"], "0.00000001");
    }

    #[test]
    fn local_lookup_has_no_address_and_fails_closed() {
        let result = run(&["balances", "monero"], |chain, address| {
            assert_eq!((chain, address), (Chain::Monero, ""));
            Err(Error::Unavailable)
        });
        assert!(result.is_err());
    }
}
