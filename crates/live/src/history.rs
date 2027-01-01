//! The transactions of one address, from the service that also reports its balance.
use serde_json::Value;
use voyager_core::Chain;
use voyager_formats::normalize;

use crate::public::unsigned;
use crate::{Error, format_amount};

#[cfg(test)]
mod tests;

/// How many confirmed transactions Esplora puts on a page.
const PAGE: usize = 25;
/// And how many unconfirmed ones on top of the first.
const WAITING: usize = 50;
const SUPPLY: u64 = 2_100_000_000_000_000;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Kind {
    Received,
    /// Includes the fee, and change that went to another address.
    Sent,
    /// From this address to itself. Only the fee is gone.
    Internal,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Transaction {
    pub id: String,
    pub kind: Kind,
    /// By how much the balance of this address went up or down.
    pub amount: String,
    pub fee: String,
    /// This address paid for everything in the transaction, so also the whole fee.
    pub paid: bool,
    /// The height and the Unix time of its block. None while it waits for one.
    pub block: Option<(u64, u64)>,
}

/// One page, newest first.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct History {
    pub transactions: Vec<Transaction>,
    /// The latest block, on the first page only.
    pub tip: Option<u64>,
    /// There may be older ones after the last transaction here.
    pub more: bool,
}

/// Reads the latest transactions of a Bitcoin address, or the ones before `after`.
///
/// `fetch` is the same as for [`lookup_public`](crate::lookup_public), but a page can have several MiB.
pub async fn history_public(
    chain: Chain,
    address: &str,
    after: Option<&str>,
    fetch: &mut impl AsyncFnMut(&str, Option<Value>) -> Result<Value, Error>,
) -> Result<History, Error> {
    let address = normalize(chain, address)
        .filter(|_| address.trim() == address)
        .ok_or(Error::InvalidInput)?;
    if chain != Chain::Bitcoin || after.is_some_and(|id| !is_id(id)) {
        return Err(Error::InvalidInput);
    }
    let api = format!("https://{}/api", chain.provider());
    let (tip, page) = match after {
        None => {
            let tip = fetch(&format!("{api}/blocks/tip/height"), None).await?;
            (Some(unsigned(&tip)?), String::new())
        }
        Some(id) => (None, format!("/chain/{id}")),
    };
    let answer = fetch(&format!("{api}/address/{address}/txs{page}"), None).await?;
    let list = answer.as_array().ok_or(Error::Unavailable)?;
    let mut transactions: Vec<Transaction> = Vec::with_capacity(list.len().min(PAGE + WAITING));
    for entry in list {
        let next = transaction(entry, &address).ok_or(Error::Unavailable)?;
        let in_order = match (transactions.last().map(|last| last.block), next.block) {
            (Some(Some((newer, _))), Some((height, _))) => height <= newer,
            (Some(Some(_)), None) => false,
            (None | Some(None), _) => true,
        };
        let known = transactions.iter().any(|other| other.id == next.id);
        if !in_order || known || after == Some(&*next.id) {
            return Err(Error::Unavailable);
        }
        transactions.push(next);
    }
    // Esplora also answers with an empty page if it doesn't know the last transaction any more.
    if let Some(id) = after.filter(|_| transactions.is_empty()) {
        let status = fetch(&format!("{api}/tx/{id}/status"), None).await?;
        if status["confirmed"] != true {
            return Err(Error::Unavailable);
        }
    }
    let confirmed = transactions.iter().filter(|one| one.block.is_some());
    let confirmed = confirmed.count();
    let waiting = transactions.len() - confirmed;
    if confirmed > PAGE || waiting > if after.is_none() { WAITING } else { 0 } {
        return Err(Error::Unavailable);
    }
    // A block can arrive between the two requests.
    let newest = transactions.iter().find_map(|one| one.block);
    let tip = tip.map(|tip| newest.map_or(tip, |(height, _)| tip.max(height)));
    Ok(History {
        transactions,
        tip,
        more: confirmed == PAGE,
    })
}

fn is_id(text: &str) -> bool {
    text.len() == 64 && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// None for anything that doesn't add up or has nothing to do with the address.
fn transaction(entry: &Value, address: &str) -> Option<Transaction> {
    let id = entry["txid"].as_str().filter(|id| is_id(id))?;
    let (mut inputs, mut outputs) = (Side::default(), Side::default());
    let sources = entry["vin"].as_array()?;
    // New coins come from nowhere, and from nowhere else at the same time.
    let minted = sources.len() == 1 && sources[0]["is_coinbase"].as_bool()?;
    for input in sources.iter().filter(|_| !minted) {
        inputs.add(&input["prevout"], address)?;
    }
    for output in entry["vout"].as_array()? {
        outputs.add(output, address)?;
    }
    let fee = entry["fee"].as_u64()?;
    if !(inputs.touched || outputs.touched)
        || !minted && inputs.all != outputs.all.checked_add(fee)?
    {
        return None;
    }
    let status = &entry["status"];
    let block = if status["confirmed"].as_bool()? {
        let time = status["block_time"].as_u64()?;
        let plausible = (1_231_006_505..=253_402_300_799).contains(&time);
        Some((status["block_height"].as_u64()?, plausible.then_some(time)?))
    } else {
        None
    };
    let paid = inputs.touched && inputs.own == inputs.all;
    let kind = if outputs.own > inputs.own || !inputs.touched {
        Kind::Received
    } else if paid && outputs.own == outputs.all {
        Kind::Internal
    } else {
        Kind::Sent
    };
    let units = |units: u64| format_amount(&units.to_string(), 8);
    Some(Transaction {
        id: id.into(),
        kind,
        amount: units(outputs.own.abs_diff(inputs.own)),
        fee: units(fee),
        paid,
        block,
    })
}

/// What goes into a transaction, or what comes out of it.
#[derive(Default)]
struct Side {
    all: u64,
    own: u64,
    touched: bool,
}

impl Side {
    fn add(&mut self, coin: &Value, address: &str) -> Option<()> {
        let value = coin["value"].as_u64()?;
        self.all = self.all.checked_add(value).filter(|sum| *sum <= SUPPLY)?;
        if coin["scriptpubkey_address"].as_str() == Some(address) {
            self.own += value;
            self.touched = true;
        }
        Some(())
    }
}
