//! Native, offline inspection. A review is display data, never a signing capability.
#[cfg(target_arch = "wasm32")]
compile_error!("The browser must not link the native review engine");

mod request;
pub use request::{MAX_BYTES, inspect_request};
use serde::Serialize;
use voyager_core::{Chain, SAMPLE_ACCOUNTS, SampleAccount, demo, preview};
use voyager_formats::{Likeness, compare, inspect, normalize};

#[derive(Debug, Serialize, PartialEq)]
pub struct Change {
    pub asset: &'static str,
    pub before: String,
    pub after: String,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct Review {
    pub network: &'static str,
    pub account: &'static str,
    pub recipient: String,
    pub amount: String,
    pub asset: String,
    pub fee: String,
    pub fee_asset: &'static str,
    pub changes: Vec<Change>,
    pub warning: &'static str,
}

pub fn sample(chain: Chain) -> Option<SampleAccount> {
    SAMPLE_ACCOUNTS.into_iter().find(|a| a.chain == chain)
}

/// The caller selects the source separately from the proposed transfer.
pub fn review(
    chain: Chain,
    account: &str,
    to: &str,
    asset: &str,
    amount: &str,
) -> Result<Review, String> {
    let from = sample(chain)
        .filter(|a| a.id == account)
        .ok_or("Account does not match the network.")?;
    if to.len() > 128 || to.trim() != to {
        return Err("Check the recipient and network.".into());
    }
    // An explicit NEAR selection also permits short account names. Do not
    // reinterpret an address recognized on another network as a NEAR name.
    let hint = inspect(to);
    let named = chain == Chain::Near
        && hint.chains.is_empty()
        && hint.problem == Some(voyager_formats::Problem::Unrecognized);
    if hint.secret || !(named || hint.chains.contains(&chain)) {
        return Err("Check the recipient and network.".into());
    }
    let recipient = normalize(chain, to).ok_or("Check the recipient and network.")?;
    if !from.address.is_empty() && compare(chain, from.address, &recipient) != Likeness::Different {
        return Err("Recipient matches or resembles the sample sender.".into());
    }
    if let Some((_, contract)) = chain.evm()
        && (recipient.eq_ignore_ascii_case(contract)
            || recipient == "0x0000000000000000000000000000000000000000")
    {
        return Err("The zero address and token contract are blocked as recipients.".into());
    }
    let quote = preview(chain, asset, amount)?;
    let balances = demo(chain);
    let change = |name: &'static str, after: String| {
        let b = balances
            .iter()
            .find(|b| b.symbol == name)
            .ok_or("Missing sample balance.")?;
        Ok::<_, String>(Change {
            asset: name,
            before: b.amount.clone(),
            after,
        })
    };
    let name = if chain == Chain::Monero {
        "XMR total"
    } else if asset != quote.fee_symbol {
        "USDC"
    } else {
        quote.fee_symbol
    };
    let mut changes = vec![change(name, quote.remaining)?];
    if let Some(left) = quote.reserve {
        changes.push(change(
            if chain == Chain::Monero {
                "XMR unlocked"
            } else {
                quote.fee_symbol
            },
            left,
        )?);
    }
    Ok(Review {
        network: chain.id(),
        account: from.id,
        recipient,
        amount: quote.amount,
        asset: asset.into(),
        fee: quote.fee,
        fee_asset: quote.fee_symbol,
        changes,
        warning: "Offline example only. Fixed fee. No execution, signing or sending.",
    })
}
