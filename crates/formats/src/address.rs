use sha3::{Digest, Keccak256};
use voyager_core::Chain;

/// Why pasted text is not a usable public address.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Problem {
    /// No supported network uses this shape.
    Unrecognized,
    /// The shape fits this network, but the built-in check fails. Usually a mistyped or cut-off copy.
    Checksum(Chain),
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Inspection {
    /// Looks like a recovery phrase or private key. A guess that will miss some. Callers clear the field.
    pub secret: bool,
    /// Networks this address belongs to. An EVM address fits every EVM network.
    pub chains: Vec<Chain>,
    pub problem: Option<Problem>,
}

/// How two addresses on the same network relate.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Likeness {
    Different,
    Same,
    /// The ends match and the middle does not, as in address poisoning.
    Lookalike,
}

/// Longer than any address, so nothing slow runs on a pasted document.
const MAX_ADDRESS_BYTES: usize = 128;
/// Shown whole. Most account names fit.
const MAX_WHOLE: usize = 20;
/// How much of each end a preview shows, not counting what all addresses of a kind start or end with.
const PREVIEW_END: usize = 4;
const BASE58: &[u8] = b"123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz";

pub fn inspect(text: &str) -> Inspection {
    // Count the words before the spaces go. A key broken over two lines shows up once they are gone.
    let compact: String = text.split_whitespace().collect();
    // An address can come in many small groups. These networks have a prefix or checksum that no phrase or key passes.
    let certain = [Chain::Ethereum, Chain::Bitcoin, Chain::Monero]
        .into_iter()
        .any(|chain| normalize(chain, &compact).is_some());
    if !certain && (looks_secret(text.trim()) || looks_secret(&compact)) {
        return Inspection {
            secret: true,
            ..Inspection::default()
        };
    }
    if compact.is_empty() {
        return Inspection::default();
    }
    let chains: Vec<_> = Chain::ALL
        .into_iter()
        .filter(|&chain| {
            // Nearly any lowercase word is a possible NEAR account. Only suggest the usual endings.
            if chain == Chain::Near {
                // Names have no checksum, so two words must not become one name.
                (compact.ends_with(".near") || compact.ends_with(".tg"))
                    && normalize(chain, text).is_some()
            } else {
                normalize(chain, &compact).is_some()
            }
        })
        .collect();
    let problem = chains
        .is_empty()
        .then(|| mistyped(&compact).map_or(Problem::Unrecognized, Problem::Checksum));
    Inspection {
        secret: false,
        chains,
        problem,
    }
}

/// The checked address in the form Voyager stores and shows, or nothing if it does not belong to this network.
pub fn normalize(chain: Chain, text: &str) -> Option<String> {
    let address = text.trim();
    if address.len() > MAX_ADDRESS_BYTES {
        return None;
    }
    let valid = match chain {
        Chain::Ethereum | Chain::Base | Chain::Arbitrum | Chain::Optimism | Chain::Polygon => {
            evm_digits(address).is_some_and(evm_checksum)
        }
        Chain::Bitcoin if has_bech32_prefix(address) => return segwit(address),
        Chain::Bitcoin => legacy_bitcoin(address),
        Chain::Solana => solana(address),
        Chain::Near => near(address),
        Chain::Monero => monero(address),
    };
    valid.then(|| address.to_owned())
}

/// Works on any text, including the made-up addresses in the sample wallet.
pub fn compare(chain: Chain, a: &str, b: &str) -> Likeness {
    let (a, b) = (comparable(chain, a), comparable(chain, b));
    if a == b {
        Likeness::Same
    } else if alike(chain, &a, &b) {
        Likeness::Lookalike
    } else {
        Likeness::Different
    }
}

/// Addresses short enough for a list, in the same order: `0x5290…9EE7`. Different ones never look the same.
/// If their ends match, as in address poisoning, both show more.
pub fn previews(addresses: &[&str]) -> Vec<String> {
    let of = |address: &&str| {
        let letters: Vec<_> = address.chars().collect();
        let start = PREVIEW_END + kind(address).len();
        let ending = [".near", ".tg"]
            .into_iter()
            .find(|end| address.ends_with(end));
        let end = PREVIEW_END + ending.map_or(0, str::len);
        // How much longer both ends have to be to tell these two apart.
        let shared = |other: &&str| {
            let starts = address.chars().zip(other.chars());
            let ends = address.chars().rev().zip(other.chars().rev());
            let first = starts.take_while(|(a, b)| a.eq_ignore_ascii_case(b));
            let last = ends.take_while(|(a, b)| a.eq_ignore_ascii_case(b));
            let first = (first.count() + 1).saturating_sub(start);
            first.min((last.count() + 1).saturating_sub(end))
        };
        let others = addresses
            .iter()
            .filter(|other| !same_letters(address, other));
        let more = others.map(shared).max().unwrap_or(0);
        let (start, end) = (start + more, end + more);
        if letters.len() <= MAX_WHOLE.max(start + end + 1) {
            return (*address).to_owned();
        }
        let first = letters[..start].iter();
        let last = letters[letters.len() - end..].iter();
        first.chain(['…'].iter()).chain(last).collect()
    };
    addresses.iter().map(of).collect()
}

/// Whether both are one address. Only EVM addresses mean the same in any letter case.
fn same_letters(a: &str, b: &str) -> bool {
    a == b || (kind(a) == "0x" && a.eq_ignore_ascii_case(b))
}

/// What all addresses of a kind start with, so it tells nobody which one it is.
fn kind(address: &str) -> &str {
    let mut known = ["0x", "bc1q", "bc1p"].into_iter();
    let starts = |prefix: &&str| {
        address
            .get(..prefix.len())
            .is_some_and(|start| start.eq_ignore_ascii_case(prefix))
    };
    known.find(starts).unwrap_or("")
}

/// Recovery phrases and private keys have no place in Voyager. This is a guess, not a guarantee.
fn looks_secret(text: &str) -> bool {
    // A long NEAR name can have a few words with dashes between them.
    let words = if near(text) { 12 } else { 8 };
    text.split_whitespace().nth(7).is_some()
        || text.contains("ed25519:")
        // Chinese phrases can come without spaces.
        || text.chars().filter(|letter| ('\u{3400}'..='\u{9fff}').contains(letter)).count() >= 12
        || pieces(text).any(is_private_key)
        // Pasted JSON has a colon after every name, so it isn't taken for a list of words.
        || text.split(':').any(|part| {
            in_a_row(part, |piece| piece.chars().all(char::is_alphabetic), is_number) >= words
        })
        // A key file is a list of bytes. The end may be missing.
        || in_a_row(text, is_number, |_| false) >= 32
}

/// What lies between spaces, commas, quotes, brackets and so on.
fn pieces(text: &str) -> impl Iterator<Item = &str> {
    text.split(|letter: char| !letter.is_alphanumeric())
        .filter(|piece| !piece.is_empty())
}

/// How many pieces of one kind follow each other at most, not counting what may be `between` them.
fn in_a_row(text: &str, kind: fn(&str) -> bool, between: fn(&str) -> bool) -> usize {
    let (mut most, mut count) = (0, 0);
    for piece in pieces(text).filter(|&piece| !between(piece)) {
        count = if kind(piece) { count + 1 } else { 0 };
        most = most.max(count);
    }
    most
}

fn is_number(piece: &str) -> bool {
    piece.len() <= 3 && piece.bytes().all(|byte| byte.is_ascii_digit())
}

fn is_private_key(piece: &str) -> bool {
    let hex = piece
        .strip_prefix("0x")
        .or_else(|| piece.strip_prefix("0X"))
        .unwrap_or(piece);
    (matches!(hex.len(), 64 | 128) && hex.bytes().all(|byte| byte.is_ascii_hexdigit()))
        || ((51..=52).contains(&piece.len()) && piece.starts_with(['5', 'K', 'L']) && base58(piece))
        // The 64-byte keys that Solana wallets export. Monero addresses are longer.
        || ((80..=90).contains(&piece.len()) && base58(piece))
        // Extended keys: xprv, and the same for other kinds of addresses and for test networks.
        || (piece.starts_with(['x', 'y', 'z', 'Y', 'Z', 't', 'u', 'v', 'U', 'V'])
            && piece[1..].starts_with("prv"))
}

fn base58(text: &str) -> bool {
    text.bytes().all(|byte| BASE58.contains(&byte))
}

/// The network whose address this resembles, once every check has failed.
fn mistyped(address: &str) -> Option<Chain> {
    let size = address.len();
    let bech32 = has_bech32_prefix(address)
        && (14..=90).contains(&size)
        && address.bytes().all(|byte| byte.is_ascii_alphanumeric());
    let legacy = address.starts_with(['1', '3']) && (26..=35).contains(&size) && base58(address);
    let monero = match size {
        95 => address.starts_with(['4', '8']) && base58(address),
        106 => address.starts_with('4') && base58(address),
        _ => false,
    };
    if evm_digits(address).is_some() {
        Some(Chain::Ethereum)
    } else if bech32 || legacy {
        Some(Chain::Bitcoin)
    } else {
        monero.then_some(Chain::Monero)
    }
}

fn evm_digits(address: &str) -> Option<&str> {
    address
        .strip_prefix("0x")
        .filter(|digits| digits.len() == 40 && digits.bytes().all(|byte| byte.is_ascii_hexdigit()))
}

/// EIP-55 hides a checksum in the letter case. An address in one case carries none.
fn evm_checksum(digits: &str) -> bool {
    let lower = digits.to_ascii_lowercase();
    if digits == lower || digits == digits.to_ascii_uppercase() {
        return true;
    }
    let hash = Keccak256::digest(&lower);
    digits.bytes().enumerate().all(|(index, digit)| {
        let nibble = hash[index / 2] >> (4 * (1 - index % 2)) & 0xf;
        digit.is_ascii_digit() || digit.is_ascii_uppercase() == (nibble > 7)
    })
}

fn has_bech32_prefix(address: &str) -> bool {
    address
        .get(..3)
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case("bc1"))
}

fn segwit(address: &str) -> Option<String> {
    if !(14..=90).contains(&address.len()) {
        return None;
    }
    let canonical = address.to_ascii_lowercase();
    if address != canonical && address != address.to_ascii_uppercase() {
        return None;
    }
    let (prefix, _, _) = bech32::segwit::decode(&canonical).ok()?;
    (prefix == bech32::hrp::BC).then_some(canonical)
}

fn legacy_bitcoin(address: &str) -> bool {
    (26..=35).contains(&address.len())
        && address.starts_with(['1', '3'])
        && bs58::decode(address)
            .with_check(None)
            .into_vec()
            .is_ok_and(|bytes| bytes.len() == 21 && matches!(bytes[0], 0 | 5))
}

fn solana(address: &str) -> bool {
    (32..=44).contains(&address.len())
        && bs58::decode(address)
            .onto(&mut [0_u8; 32])
            .is_ok_and(|size| size == 32)
}

fn near(address: &str) -> bool {
    if !(2..=64).contains(&address.len()) {
        return false;
    }
    let implicit_hex = address.len() == 64 && address.bytes().all(|byte| byte.is_ascii_hexdigit());
    !implicit_hex
        && evm_digits(address).is_none()
        && address.split(['_', '.', '-']).all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
        })
}

/// A mainnet address is a network tag, two keys, an optional payment ID and four bytes of Keccak-256.
fn monero(address: &str) -> bool {
    if !matches!(address.len(), 95 | 106) {
        return false;
    }
    // Monero encodes every 8 bytes on their own as 11 digits. The last 5 bytes take 7.
    let mut bytes = Vec::with_capacity(77);
    for block in address.as_bytes().chunks(11) {
        let size = if block.len() == 11 { 8 } else { 5 };
        let mut value = 0_u128;
        for byte in block {
            let Some(digit) = BASE58.iter().position(|letter| letter == byte) else {
                return false;
            };
            value = value * 58 + digit as u128;
        }
        if value >> (8 * size) != 0 {
            return false;
        }
        bytes.extend_from_slice(&value.to_be_bytes()[16 - size..]);
    }
    let (data, check) = bytes.split_at(bytes.len() - 4);
    matches!((data[0], address.len()), (18 | 42, 95) | (19, 106))
        && Keccak256::digest(data)[..4] == *check
}

fn comparable(chain: Chain, text: &str) -> String {
    let text = text.trim();
    match chain {
        chain if chain.evm().is_some() => text.to_ascii_lowercase(),
        Chain::Bitcoin if has_bech32_prefix(text) => text.to_ascii_lowercase(),
        _ => text.to_owned(),
    }
}

/// Scammers make an address whose ends match one you know, so a glance does not catch it.
/// Three characters at the start and four at the end is the usual pattern (arxiv.org/abs/2501.16681).
fn alike(chain: Chain, a: &str, b: &str) -> bool {
    if chain == Chain::Near {
        return few_typos(a.as_bytes(), b.as_bytes());
    }
    let ends = |text: &str| {
        let text = text.to_ascii_lowercase();
        let body = &text.as_bytes()[kind(&text).len()..];
        let (start, end) = (body.len().min(3), body.len().saturating_sub(4));
        (body[..start].to_vec(), body[end..].to_vec())
    };
    ends(a) == ends(b)
}

/// At most two letters added, removed or changed. Account names are never longer than 64.
fn few_typos(a: &[u8], b: &[u8]) -> bool {
    if a.len().max(b.len()) > 64 || a.len().abs_diff(b.len()) > 2 {
        return false;
    }
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (index, left) in a.iter().enumerate() {
        let mut diagonal = std::mem::replace(&mut row[0], index + 1);
        for (column, right) in b.iter().enumerate() {
            let change = diagonal + usize::from(left != right);
            diagonal = row[column + 1];
            row[column + 1] = change.min(diagonal + 1).min(row[column] + 1);
        }
    }
    row[b.len()] <= 2
}

#[cfg(test)]
mod tests;
