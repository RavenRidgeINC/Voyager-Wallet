use super::*;

const EVM: [Chain; 5] = [
    Chain::Ethereum,
    Chain::Base,
    Chain::Arbitrum,
    Chain::Optimism,
    Chain::Polygon,
];
/// The examples in EIP-55, then a well-known burn address.
const EIP55: [&str; 9] = [
    "0x52908400098527886E0F7030069857D2E4169EE7",
    "0x8617E340B3D01FA5F11F306F4090FD50E238070D",
    "0xde709f2102306220921060314715629080e2fb77",
    "0x27b1fdb04752bbc536007a920d24acb045561c26",
    "0x5aAeb6053F3E94C9b9A09f33669435E7Ef1BeAed",
    "0xfB6916095ca1df60bB79Ce92cE3Ea74c37c5d359",
    "0xdbF03B407c01E7cD3CBea99509d93f8DDDC8C6FB",
    "0xD1220A0cf47c7B9Be7A2E6BA89F429762e7b9aDb",
    "0x000000000000000000000000000000000000dEaD",
];
/// Mainnet examples from BIP173 and BIP350, and the genesis and script addresses.
const BITCOIN: [&str; 7] = [
    "bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4",
    "bc1pw508d6qejxtdg4y5r3zarvary0c5xw7kw508d6qejxtdg4y5r3zarvary0c5xw7kt5nd6y",
    "bc1sw50qgdz25j",
    "bc1zw508d6qejxtdg4y5r3zarvaryvaxxpcs",
    "bc1p0xlxvlhemja6c4dqv22uapctqupfhlxm9h8z3k2e72q4k9hcz7vqzk5jj0",
    "1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNa",
    "3J98t1WpEZ73CNmQviecrnyiWrnqRhWNLy",
];
const SOLANA: [&str; 4] = [
    "11111111111111111111111111111111",
    "EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v",
    "TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA",
    "So11111111111111111111111111111111111111112",
];
/// From docs.getmonero.org: a standard address and the same one with a payment ID. Then the project's subaddress.
const MONERO: [&str; 3] = [
    "4AdUndXHHZ6cfufTMvppY6JwXNouMBzSkbLYfpAV5Usx3skxNgYeYTRj5UzqtReoS44qo9mtmXCqY45DJ852K5Jv2684Rge",
    "4LL9oSLmtpccfufTMvppY6JwXNouMBzSkbLYfpAV5Usx3skxNgYeYTRj5UzqtReoS44qo9mtmXCqY45DJ852K5Jv2bYXZKKQePHES9khPK",
    "888tNkZrPN6JsEgekjMnABU4TBzc2Dt29EPAvkRxbANsAnjyPbb3iQ1YBRk1UXcdRsiKc9dhwMVgN5S9cQUiyoogDavup3H",
];

fn fits(chains: &[Chain]) -> Inspection {
    Inspection {
        chains: chains.to_vec(),
        ..Inspection::default()
    }
}

fn fails(problem: Problem) -> Inspection {
    Inspection {
        problem: Some(problem),
        ..Inspection::default()
    }
}

/// Every address one wrong letter away, at every position.
fn typos<'a>(address: &'a str, letters: &'a str) -> impl Iterator<Item = String> + 'a {
    address.char_indices().flat_map(move |(index, right)| {
        letters
            .chars()
            .filter(move |&wrong| wrong != right)
            .map(move |wrong| format!("{}{wrong}{}", &address[..index], &address[index + 1..]))
    })
}

#[test]
fn published_addresses_name_their_network_and_keep_their_text() {
    let groups: [(&[&str], &[Chain]); 4] = [
        (&EIP55, &EVM),
        (&BITCOIN, &[Chain::Bitcoin]),
        (&SOLANA, &[Chain::Solana]),
        (&MONERO, &[Chain::Monero]),
    ];
    for (addresses, chains) in groups {
        for address in addresses {
            assert_eq!(inspect(address), fits(chains), "{address}");
            assert_eq!(inspect(&format!("\n {address}\t")), fits(chains));
            let (start, end) = address.split_at(9);
            assert_eq!(inspect(&format!("{start}\r\n{end}")), fits(chains));
            for chain in Chain::ALL {
                let expected = chains.contains(&chain).then(|| (*address).to_owned());
                // NEAR takes nearly any lowercase text, so a bech32 address is also a possible name there.
                if chain != Chain::Near {
                    assert_eq!(normalize(chain, address), expected, "{chain:?} {address}");
                    assert_eq!(normalize(chain, &format!(" {address}\n")), expected);
                }
            }
        }
    }
}

#[test]
fn an_address_in_small_groups_is_not_a_phrase() {
    for address in EIP55.iter().chain(&BITCOIN).chain(&MONERO) {
        let mut grouped = String::new();
        for (index, letter) in address.chars().enumerate() {
            if index > 0 && index % 4 == 0 {
                grouped.push(' ');
            }
            grouped.push(letter);
        }
        assert_eq!(inspect(&grouped), inspect(address), "{grouped}");
        assert!(inspect(&format!("{grouped} and")).secret || address.len() < 28);
    }
}

#[test]
fn evm_letter_case_must_be_uniform_or_carry_the_checksum() {
    for address in EIP55 {
        for uniform in [
            address.to_ascii_lowercase(),
            format!("0x{}", address[2..].to_ascii_uppercase()),
        ] {
            assert_eq!(inspect(&uniform), fits(&EVM));
            for chain in EVM {
                assert_eq!(normalize(chain, &uniform), Some(uniform.clone()));
            }
        }
    }
    let wrong = fails(Problem::Checksum(Chain::Ethereum));
    for address in &EIP55[4..8] {
        for (index, letter) in address.char_indices().skip(2) {
            if letter.is_ascii_alphabetic() {
                let mut flipped = (*address).to_owned();
                let other = if letter.is_ascii_uppercase() {
                    letter.to_ascii_lowercase()
                } else {
                    letter.to_ascii_uppercase()
                };
                flipped.replace_range(index..=index, &other.to_string());
                assert_eq!(inspect(&flipped), wrong, "{flipped}");
                assert_eq!(normalize(Chain::Ethereum, &flipped), None);
            }
        }
        // Case alone catches a changed digit in all but about one of 4,000 addresses.
        let typos: Vec<_> = typos(&address[2..], "0123456789abcdefABCDEF").collect();
        let missed = typos
            .iter()
            .filter(|digits| inspect(&format!("0x{digits}")) != wrong)
            .count();
        assert!(missed * 200 < typos.len(), "{missed} of {}", typos.len());
    }
}

#[test]
fn a_mistyped_bitcoin_address_is_bitcoin_and_never_solana() {
    let wrong = fails(Problem::Checksum(Chain::Bitcoin));
    for address in &BITCOIN[..5] {
        for typo in
            typos(address, "qpzry9x8gf2tvdw0s3jn54khce6mua7l").filter(|v| v.starts_with("bc1"))
        {
            assert_eq!(inspect(&typo), wrong, "{typo}");
        }
        assert_eq!(
            normalize(Chain::Bitcoin, &address.to_uppercase()).as_deref(),
            Some(*address)
        );
        let mixed = address.replacen("bc", "BC", 1);
        assert_eq!(normalize(Chain::Bitcoin, &mixed), None);
        assert_eq!(inspect(&mixed), wrong);
    }
    let base58 = std::str::from_utf8(BASE58).unwrap();
    for address in &BITCOIN[5..] {
        let first = &address[..1];
        for typo in typos(address, base58).filter(|v| v.starts_with(first)) {
            assert_eq!(inspect(&typo), wrong, "{typo}");
            assert_eq!(normalize(Chain::Solana, &typo), None);
        }
    }
    // A copy that lost its end.
    assert_eq!(inspect(&BITCOIN[0][..38]), wrong);
    assert_eq!(inspect(&BITCOIN[5][..32]), wrong);
}

#[test]
fn bitcoin_rejects_other_networks_and_broken_witness_programs() {
    for address in [
        // BIP350: wrong checksum kind, witness version, program length and padding.
        "bc1p0xlxvlhemja6c4dqv22uapctqupfhlxm9h8z3k2e72q4k9hcz7vqh2y7hd",
        "BC1S0XLXVLHEMJA6C4DQV22UAPCTQUPFHLXM9H8Z3K2E72Q4K9HCZ7VQ54WELL",
        "bc1p38j9r5y49hruaue7wxjce0updqjuyyx0kh56v8s25huc6995vvpql3jow4",
        "BC130XLXVLHEMJA6C4DQV22UAPCTQUPFHLXM9H8Z3K2E72Q4K9HCZ7VQ7ZWS8R",
        "bc1pw5dgrnzv",
        "bc1p0xlxvlhemja6c4dqv22uapctqupfhlxm9h8z3k2e72q4k9hcz7v8n0nx0muaewav253zgeav",
        "BC1QR508D6QEJXTDG4Y5R3ZARVARYV98GJ9P",
        "bc1p0xlxvlhemja6c4dqv22uapctqupfhlxm9h8z3k2e72q4k9hcz7v07qwwzcrf",
        "bc1gmk9yu",
        // Test networks.
        "tb1qw508d6qejxtdg4y5r3zarvary0c5xw7kxpjzsx",
        "mipcBbFg9gMiCh81Kj8tqqdgoZub1ZJRfn",
    ] {
        assert_eq!(normalize(Chain::Bitcoin, address), None, "{address}");
        assert!(inspect(address).chains.is_empty(), "{address}");
    }
}

#[test]
fn base58_that_starts_like_bitcoin_can_still_be_solana() {
    for first in [1_u8, 0] {
        for size in 24..=33 {
            let mut bytes = vec![0x7c; size];
            bytes[0] = first;
            let address = bs58::encode(&bytes).into_string();
            assert_eq!(
                inspect(&address).chains == [Chain::Solana],
                size == 32,
                "{address}"
            );
        }
    }
    // All leading ones and too short for a key. It resembles a Bitcoin address more than anything else.
    assert_eq!(
        inspect(&"1".repeat(31)),
        fails(Problem::Checksum(Chain::Bitcoin))
    );
}

#[test]
fn a_mistyped_monero_address_fails_its_checksum() {
    let wrong = fails(Problem::Checksum(Chain::Monero));
    let base58 = std::str::from_utf8(BASE58).unwrap();
    for address in MONERO {
        let first = &address[..1];
        for typo in typos(address, base58).filter(|v| v.starts_with(first)) {
            assert_eq!(inspect(&typo), wrong, "{typo}");
            assert_eq!(normalize(Chain::Monero, &typo), None);
        }
    }
    // Right checksum, test network. The tag is the only difference.
    for tag in [53_u8, 24, 63, 36] {
        let mut bytes = vec![tag];
        bytes.extend([7; 64]);
        let check = Keccak256::digest(&bytes);
        bytes.extend(&check[..4]);
        let address: String = bytes
            .chunks(8)
            .flat_map(|block| {
                let mut value = block
                    .iter()
                    .fold(0_u64, |sum, &byte| sum << 8 | u64::from(byte));
                let mut digits = vec![0; if block.len() == 8 { 11 } else { 7 }];
                for digit in digits.iter_mut().rev() {
                    *digit = BASE58[(value % 58) as usize];
                    value /= 58;
                }
                digits
            })
            .map(char::from)
            .collect();
        assert_eq!(address.len(), 95);
        assert_eq!(normalize(Chain::Monero, &address), None);
        assert!(inspect(&address).chains.is_empty());
    }
}

#[test]
fn near_names_are_suggested_only_by_their_ending() {
    for name in [
        "sample-voyager.near",
        "a.near",
        "v2.ref_finance.near",
        "users.kaiching.tg",
    ] {
        assert_eq!(inspect(name), fits(&[Chain::Near]));
        assert_eq!(normalize(Chain::Near, name).as_deref(), Some(name));
    }
    for name in ["voyager", "example.test-wallet", "12"] {
        assert_eq!(inspect(name), fails(Problem::Unrecognized));
        assert_eq!(normalize(Chain::Near, name).as_deref(), Some(name));
    }
    for bad in [
        "a",
        "Voyager.near",
        "voyager..near",
        "-voyager.near",
        "voyager_.near",
        "voyager.near.",
        "voy\u{0430}ger.near",
        "voy ager.near",
        &format!("{}.near", "a".repeat(60)),
        &"a".repeat(64),
        &format!("0x{}", "a".repeat(40)),
    ] {
        assert_eq!(normalize(Chain::Near, bad), None, "{bad}");
    }
    assert_eq!(inspect(" a.near\n"), fits(&[Chain::Near]));
    for words in ["pay alice.near", "alice.near bob.near", "alice\n.near"] {
        assert_eq!(inspect(words), fails(Problem::Unrecognized));
    }
}

#[test]
fn unknown_text_is_named_as_such_and_nothing_is_not_an_error() {
    for text in ["", " ", "\n\t"] {
        assert_eq!(inspect(text), Inspection::default());
        for chain in Chain::ALL {
            assert_eq!(normalize(chain, text), None);
        }
    }
    let evm = EIP55[0];
    for text in [
        "hello",
        "0x",
        &evm[..41],
        &format!("{evm}0"),
        &evm.replacen("0x", "0X", 1),
        &evm[2..],
        "3f2504e04f8941d39a0c0305e82c3301",
        "https://example.com/address",
        "€€€€€€€€€€€€€€€",
        &"z".repeat(44),
        &"1".repeat(5_000_000),
    ] {
        assert_eq!(inspect(text), fails(Problem::Unrecognized));
    }
}

#[test]
fn recovery_phrases_and_private_keys_are_flagged_without_a_network() {
    let secret = Inspection {
        secret: true,
        ..Inspection::default()
    };
    // Made-up text with the shape of a secret. None of it opens a wallet.
    let hex = "0123456789abcdef".repeat(4);
    let numbers = |count: usize| vec!["12"; count].join(",");
    for text in [
        "one two three four five six seven eight nine ten eleven twelve",
        "one\ntwo\nthree  four\tfive six seven eight",
        &hex,
        &format!("0x{hex}"),
        &format!("0X{}", hex.to_uppercase()),
        &format!("  {hex}\n"),
        &format!("{}\n{}", &hex[..40], &hex[40..]),
        &format!("5{}", "J".repeat(50)),
        &format!("K{}", "w".repeat(51)),
        &format!("L{}", "1".repeat(51)),
        &"4".repeat(80),
        &"4".repeat(90),
        "xprv9sample",
        "yprvsample",
        "zprv",
        "ed25519:sample",
        &format!("[{}]", numbers(64)),
        &format!("[ {}", numbers(32).replace(',', " , ")),
        &format!("[{}", "7,".repeat(32)),
        "one,two,three,four,five,six,seven,eight",
        "Phrase: one;two;three;four;five;six;seven;eight",
        "1.one\n2.two\n3.three\n4.four\n5.five\n6.six\n7.seven\n8.eight",
        "1.one2;2.two;3.three;4.four;5.five;6.six;7.seven;8.eight;9.nine",
        r#"["one","two","three","four","five","six","seven","eight"]"#,
        "one-two-three-four-five-six-seven-eight-nine-ten-eleven-twelve",
        "天地玄黃宇宙洪荒日月盈昃",
        "天地玄黃，宇宙洪荒，日月盈昃",
        &format!("Private key: {hex}"),
        &format!("Private key:\n{}\n{}", &hex[..40], &hex[40..]),
        &format!("\"0x{hex}\""),
        &format!("key={hex}{hex};"),
        &format!("(K{})", "w".repeat(51)),
        "Zprvsample",
        "key: tprvsample",
        "secret_key: ed25519:sample",
        &format!("Key file {}", numbers(32)),
    ] {
        assert_eq!(inspect(text), secret, "{text}");
    }
    for text in [
        "one two three four five six seven",
        &hex[..63],
        &format!("{hex}0"),
        &format!("K{}", "w".repeat(52)),
        &format!("K{}0", "w".repeat(50)),
        &"4".repeat(79),
        &"4".repeat(91),
        &format!("[{}]", numbers(31)),
        &format!("[{},x]", numbers(31)),
        "[]",
        "[[1,2],3]",
        "one,two,three,four,five,six,seven",
        "one-two-three-four-five-six-seven-eight-nine-ten.near",
        "天地玄黃宇宙洪荒日月盈",
        r#"{"version":1,"chain":"bitcoin","source":"demo","observed_at":0,"balances":[]}"#,
        "https://solscan.io/account/So11111111111111111111111111111111111111112",
        "xprize.near",
    ] {
        assert!(!inspect(text).secret, "{text}");
    }
}

#[test]
fn comparison_ignores_case_only_where_the_network_does() {
    let evm = EIP55[4];
    for (chain, a, b, same) in [
        (Chain::Ethereum, evm, &*evm.to_lowercase(), true),
        (Chain::Base, evm, &format!(" {evm}\n"), true),
        (Chain::Bitcoin, BITCOIN[0], &BITCOIN[0].to_uppercase(), true),
        (
            Chain::Bitcoin,
            BITCOIN[5],
            &BITCOIN[5].to_lowercase(),
            false,
        ),
        (Chain::Solana, SOLANA[1], SOLANA[1], true),
        (Chain::Solana, SOLANA[1], &SOLANA[1].to_lowercase(), false),
        (Chain::Near, "a.near", "a.near", true),
        (Chain::Monero, MONERO[0], MONERO[2], false),
    ] {
        assert_eq!(compare(chain, a, b) == Likeness::Same, same, "{a} {b}");
        assert_eq!(compare(chain, a, b), compare(chain, b, a));
    }
}

#[test]
fn lookalikes_share_their_ends_or_are_nearly_the_same_name() {
    use Likeness::{Different, Lookalike};
    for (chain, a, b, expected) in [
        // The addresses in the draft.
        (
            Chain::Ethereum,
            "0x0000000000000000000000000000000000000b0b",
            "0x000f4c2a91d7e35b8a6604c1d2e97b3f5a8c0b0b",
            Lookalike,
        ),
        (
            Chain::Ethereum,
            "0x0000000000000000000000000000000000000b0b",
            "0x001f4c2a91d7e35b8a6604c1d2e97b3f5a8c0b0b",
            Different,
        ),
        (
            Chain::Base,
            "0xABC0000000000000000000000000000000001234",
            "0xabc1111111111111111111111111111111111234",
            Lookalike,
        ),
        (
            Chain::Base,
            "0xabc0000000000000000000000000000000001234",
            "0xabc0000000000000000000000000000000001235",
            Different,
        ),
        (
            Chain::Bitcoin,
            "bc1qrecipientsampleaway",
            "BC1QRECxxxxxxxxxxxxAWAY",
            Lookalike,
        ),
        (
            Chain::Bitcoin,
            "bc1prec1111away",
            "bc1prec2222away",
            Lookalike,
        ),
        (
            Chain::Bitcoin,
            "bc1qaaa1111away",
            "bc1qbbb1111away",
            Different,
        ),
        (
            Chain::Solana,
            "FriendSampLe1111111111111111111Away",
            "FriXXXXXXXXXXXXXXXXXXXXXXXXXXXXAway",
            Lookalike,
        ),
        (
            Chain::Near,
            "sample-friend.near",
            "sample-freind.near",
            Lookalike,
        ),
        (
            Chain::Near,
            "sample-friend.near",
            "sample-frind.near",
            Lookalike,
        ),
        (
            Chain::Near,
            "sample-friend.near",
            "sample-friendly.near",
            Lookalike,
        ),
        (
            Chain::Near,
            "sample-friend.near",
            "sam-friend.near",
            Different,
        ),
        (
            Chain::Near,
            "sample-friend.near",
            "sample-friendly1.near",
            Different,
        ),
        (
            Chain::Near,
            "sample-friend.near",
            "sam9999end.near",
            Different,
        ),
        (Chain::Near, "treasury.tg", "treasurv.tg", Lookalike),
        (
            Chain::Near,
            "sample-friend.near",
            "sample-friend.tg",
            Different,
        ),
        (Chain::Near, "friend.near", "", Different),
        (Chain::Ethereum, "", "é", Different),
    ] {
        assert_eq!(compare(chain, a, b), expected, "{a} {b}");
        assert_eq!(compare(chain, b, a), expected, "{b} {a}");
    }
}

#[test]
fn a_preview_shows_both_ends_and_short_names_whole() {
    let all = [
        EIP55[4],
        BITCOIN[5],
        "bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4",
        "sample.near",
        "twenty-letters1.near",
        "more-than-20-letters.near",
        "more-than-20-letters-too.tg",
        "",
    ];
    let shown = previews(&all);
    let short = |address: &str, start| {
        let end = &address[address.len() - 4..];
        format!("{}…{end}", &address[..start])
    };
    assert_eq!(shown[0], short(EIP55[4], 6));
    assert_eq!(shown[1], short(BITCOIN[5], 4));
    assert_eq!(shown[2], "bc1qw508…f3t4");
    assert_eq!(
        shown[3..],
        [
            "sample.near",
            "twenty-letters1.near",
            "more…ters.near",
            "more…-too.tg",
            ""
        ]
    );
    assert!(previews(&[]).is_empty());
}

#[test]
fn different_addresses_never_have_the_same_preview() {
    // Lookalikes: the same start and end, then ever longer ones.
    let one = "0x52908400098527886E0F7030069857D2E4169EE7";
    let other = "0x5290aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa9ee7";
    assert_eq!(
        previews(&[one, other, EIP55[4]])[..2],
        ["0x52908…69EE7", "0x5290a…a9ee7"]
    );
    for at in 2..one.len() {
        let mut other = one.to_owned();
        other.replace_range(at..=at, if &one[at..=at] == "1" { "2" } else { "1" });
        let shown = previews(&[one, &other]);
        assert!(!shown[0].eq_ignore_ascii_case(&shown[1]), "{shown:?}");
    }
    // Only the letter case differs, which is another account on Solana.
    let shown = previews(&[SOLANA[1], &SOLANA[1].to_lowercase()]);
    assert_ne!(shown[0], shown[1]);
    // One address on two networks is no reason to show more, in any letter case.
    let shown = previews(&[one, one, &one.to_lowercase()]);
    assert_eq!(shown, ["0x5290…9EE7", "0x5290…9EE7", "0x5290…9ee7"]);
}
