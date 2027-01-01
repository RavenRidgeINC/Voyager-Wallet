//! Small pieces of HTML. Text from people, files, storage and providers only gets in through `esc`.
use std::fmt::Display;
use voyager_core::{Balance, Chain, grouped, sample_cents};

pub const LOGO: &str = r#"<svg viewBox="0 0 32 32" fill="currentColor" aria-hidden="true"><path d="M0 5h8l8 17L25 5h7L16 32z"/><path d="M12 5h9l-5 10z"/></svg>"#;

pub fn esc(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' | '<' | '>' | '"' | '\'' => out += &format!("&#{};", u32::from(c)),
            _ => out.push(c),
        }
    }
    out
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Icon {
    Back,
    Down,
    Add,
    Receive,
    Send,
    File,
    Eye,
    Hide,
    Copy,
    Ok,
    Close,
    Wait,
    Within,
}

pub fn icon(icon: Icon) -> String {
    let path = match icon {
        Icon::Back => "M20 12H4m7-7-7 7 7 7",
        Icon::Down => "M6 9l6 6 6-6",
        Icon::Add => "M12 4v16M4 12h16",
        Icon::Receive => "M18 5 6 17M6 6v11h11",
        Icon::Send => "M6 18 18 6M7 6h11v11",
        Icon::File => "M5 2h9l5 5v15H5z M14 2v6h5M9 12h6m-6 4h6",
        Icon::Eye => "M2 12Q12 -3 22 12Q12 27 2 12ZM15 12a3 3 0 1 1-6 0 3 3 0 1 1 6 0",
        Icon::Hide => "M3 3l18 18M5 7l-3 5q6 9 14 6M9 5q7-2 13 7l-3 4",
        Icon::Copy => "M9 9h12v12H9zM15 5V3H3v12h2",
        Icon::Ok => "M4 12l5 5L20 6",
        Icon::Close => "M5 5l14 14M19 5 5 19",
        Icon::Wait => "M12 7v5l3 2M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0",
        Icon::Within => "M4 8h15l-4-4M20 16H5l4 4",
    };
    let class = if icon == Icon::Down { "ic car" } else { "ic" };
    format!(
        r#"<svg class="{class}" viewBox="0 0 24 24" aria-hidden="true"><path d="{path}"/></svg>"#
    )
}

/// A button for `App::act`. `body` is markup.
pub fn button(act: &str, id: impl Display, class: &str, body: &str) -> String {
    format!(
        r#"<button type="button" class="{class}" data-act="{act}" data-id="{id}">{body}</button>"#
    )
}

/// The same with a name for screen readers, where the markup alone doesn't say enough.
pub fn named(label: &str, act: &str, id: impl Display, class: &str, body: &str) -> String {
    let label = esc(label);
    format!(
        r#"<button type="button" class="{class}" data-act="{act}" data-id="{id}" aria-label="{label}">{body}</button>"#
    )
}

/// A globe, engraved once its balance is known and a pencil sketch before. The words next to it say the same.
pub fn planet(chain: Chain, known: bool, class: &str) -> String {
    let sketch = if known { "" } else { " data-sketch" };
    format!(
        r#"<canvas class="{class}" data-planet="{}"{sketch} aria-hidden="true"></canvas>"#,
        chain.id()
    )
}

pub fn note(text: &str) -> String {
    format!(r#"<p class="note">{text}</p>"#)
}

/// What went wrong, or nothing.
pub fn wrong(text: &str) -> String {
    if text.is_empty() {
        String::new()
    } else {
        format!(r#"<p class="note fail">{text}</p>"#)
    }
}

pub fn line(name: &str, value: &str) -> String {
    format!(r#"<div class="line"><dt>{name}</dt><dd>{value}</dd></div>"#)
}

pub fn addr(address: &str) -> String {
    addr_marked(address, address)
}

/// With everything marked that differs from `other`.
pub fn addr_marked(address: &str, other: &str) -> String {
    format!(r#"<p class="addr">{}</p>"#, marked(address, other))
}

/// Addresses in groups of six, so they can be compared piece by piece. Names stay whole.
fn marked(address: &str, other: &str) -> String {
    if address.contains('.') {
        let same = |pair: &(char, char)| pair.0 == pair.1;
        let start = address.chars().zip(other.chars()).take_while(same).count();
        let count = address.chars().count();
        let end = address.chars().rev().zip(other.chars().rev());
        // The two ends must not share a letter, or an added one would look the same.
        let shorter = count.min(other.chars().count());
        let end = count - end.take_while(same).count().min(shorter - start);
        let part = |from, to| {
            let letters = address.chars().skip(from).take(to - from);
            esc(&letters.collect::<String>())
        };
        let middle = if start < end {
            format!("<mark>{}</mark>", part(start, end))
        } else {
            String::new()
        };
        return format!("{}{middle}{}", part(0, start), part(end, count));
    }
    // Letter case only is a checksum in these.
    let evm = address.starts_with("0x");
    let mut others = other.chars();
    let letters: Vec<_> = address
        .chars()
        .map(|c| {
            let same = others
                .next()
                .is_some_and(|o| o == c || (evm && o.eq_ignore_ascii_case(&c)));
            let text = esc(&c.to_string());
            if same {
                text
            } else {
                format!("<mark>{text}</mark>")
            }
        })
        .collect();
    let groups = letters.chunks(6);
    groups
        .map(|group| format!("<span>{}</span>", group.concat()))
        .collect()
}

/// An amount with its coin. A hidden amount is not in the page at all.
pub fn coin(amount: &str, symbol: &str, hidden: bool) -> String {
    let amount = if hidden {
        HIDDEN.into()
    } else {
        esc(&grouped(amount))
    };
    format!("{amount} {}", esc(symbol))
}

/// In the place of an amount. A screen reader hears a word.
pub const HIDDEN: &str = r#"<span aria-hidden="true">••••</span><span class="sr">Hidden</span>"#;

pub fn dollars(cents: u128, hidden: bool) -> String {
    if hidden {
        return format!("${HIDDEN}");
    }
    format!(
        "${}.{:02}",
        grouped(&(cents / 100).to_string()),
        cents % 100
    )
}

/// The coins Voyager reads on a network, the one that pays the fees first.
pub fn symbols(chain: Chain) -> &'static [&'static str] {
    match chain {
        Chain::Ethereum | Chain::Base | Chain::Arbitrum | Chain::Optimism => &["ETH", "USDC"],
        Chain::Polygon => &["POL", "USDC"],
        Chain::Bitcoin => &["BTC"],
        Chain::Solana => &["SOL"],
        Chain::Near => &["NEAR"],
        Chain::Monero => &["XMR"],
    }
}

/// The round sign of a coin and its full name.
pub fn token(symbol: &str) -> (String, &str) {
    let name = match symbol {
        "ETH" => "Ether",
        "USDC" => "USD Coin",
        "BTC" => "Bitcoin",
        "SOL" => "Solana",
        "XMR" => "Monero",
        other => other,
    };
    let short = symbol.split(' ').next().unwrap_or_default();
    (
        format!(r#"<span class="token" aria-hidden="true">{short}</span>"#),
        name,
    )
}

/// US cents at the sample price. Coins without one count for nothing.
pub fn worth(symbol: &str, amount: &str) -> u128 {
    sample_cents(symbol, amount).unwrap_or(0)
}

/// What an account holds, in the words people use. The unlocked part of XMR is shown on its own.
pub fn coins(balances: &[Balance]) -> impl Iterator<Item = (&str, &str)> {
    balances
        .iter()
        .filter(|balance| balance.symbol != "XMR unlocked")
        .map(|balance| {
            let symbol = match balance.symbol.as_str() {
                "XMR total" => "XMR",
                symbol => symbol,
            };
            (symbol, balance.amount.as_str())
        })
}

const MINUTE: u64 = 60;
const HOUR: u64 = 60 * MINUTE;
pub const DAY: u64 = 24 * HOUR;

/// Whether this clock hasn't got there yet. It may be a little off.
pub fn ahead(then: u64, now: u64) -> bool {
    then > now + 2 * MINUTE
}

/// How long ago, or the date if that is still to come.
pub fn ago(then: u64, now: u64) -> String {
    let some =
        |count: u64, unit: &str| format!("{count} {unit}{} ago", if count == 1 { "" } else { "s" });
    match now.saturating_sub(then) {
        _ if ahead(then, now) => format!("on {}", date(then)),
        age if age < MINUTE => "just now".into(),
        age if age < HOUR => format!("{} min ago", age / MINUTE),
        age if age < DAY => some(age / HOUR, "hour"),
        age => some(age / DAY, "day"),
    }
}

/// The page updates these every half minute, without touching anything around them.
pub fn since(then: u64, now: u64) -> String {
    format!(r#"<span data-ago="{then}">{}</span>"#, ago(then, now))
}

/// `14 Nov 2023, 22:13 UTC`
pub fn date(seconds: u64) -> String {
    format!("{}, {}", day(seconds), clock(seconds))
}

/// `22:13 UTC`
pub fn clock(seconds: u64) -> String {
    let (hour, minute) = (seconds % DAY / HOUR, seconds % HOUR / MINUTE);
    format!("{hour:02}:{minute:02} UTC")
}

/// `14 Nov 2023` in UTC, by the usual civil calendar arithmetic.
pub fn day(seconds: u64) -> String {
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    // Years start in March here, so a leap day is always the last day.
    let days = seconds / DAY + 719_468;
    let (era, day) = (days / 146_097, days % 146_097);
    let year = (day - day / 1_460 + day / 36_524 - day / 146_096) / 365;
    let day = day - (365 * year + year / 4 - year / 100);
    let month = (5 * day + 2) / 153;
    let year = era * 400 + year + u64::from(month >= 10);
    format!(
        "{} {} {year}",
        day - (153 * month + 2) / 5 + 1,
        MONTHS[(month as usize + 2) % 12]
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markup_in_text_stays_text() {
        assert_eq!(
            esc(r#"<img src=x onerror="a('&')">"#),
            "&#60;img src=x onerror=&#34;a(&#39;&#38;&#39;)&#34;&#62;"
        );
        let nasty = r#"<b x='1'>.near"&"#;
        for html in [
            marked(nasty, nasty),
            marked(nasty, "sample.near"),
            marked("\"><script>", ""),
            coin("1", "<i>", false),
        ] {
            let tags = ["<span>", "</span>", "<mark>", "</mark>"];
            let bare = tags.iter().fold(html, |html, tag| html.replace(tag, ""));
            assert!(!bare.contains(['<', '>', '"', '\'']), "{bare}");
        }
    }

    #[test]
    fn addresses_are_grouped_and_differences_marked() {
        for (address, other, html) in [
            (
                "0x00001234",
                "0x00001234",
                "<span>0x0000</span><span>1234</span>",
            ),
            (
                "0x0000fa1234",
                "0x0000001234",
                "<span>0x0000</span><span><mark>f</mark><mark>a</mark>1234</span>",
            ),
            // Capital letters are a checksum on EVM networks, and another address elsewhere.
            ("0xAB", "0xab", "<span>0xAB</span>"),
            ("1AB", "1ab", "<span>1<mark>A</mark><mark>B</mark></span>"),
            ("12", "1", "<span>1<mark>2</mark></span>"),
            ("sample.near", "sample.near", "sample.near"),
            ("sarnple.near", "sample.near", "sa<mark>rn</mark>ple.near"),
            ("aa.near", "a.near", "a<mark>a</mark>.near"),
            ("a.near", "aa.near", "a.near"),
        ] {
            assert_eq!(marked(address, other), html);
        }
    }

    #[test]
    fn hidden_amounts_are_not_in_the_page() {
        assert_eq!(coin("1240.75", "USDC", false), "1,240.75 USDC");
        assert!(!coin("1240.75", "USDC", true).contains("240"));
        assert_eq!(dollars(1_580_277, false), "$15,802.77");
        assert_eq!(dollars(5, false), "$0.05");
        assert!(!dollars(1_580_277, true).contains("802"));
    }

    #[test]
    fn monero_shows_its_total_once() {
        let balances = voyager_core::demo(Chain::Monero);
        assert_eq!(coins(&balances).collect::<Vec<_>>(), [("XMR", "2.62")]);
    }

    #[test]
    fn times_are_rounded_down_and_never_in_the_future() {
        let now = 1_700_000_000;
        for (then, text) in [
            (now, "just now"),
            (now - 59, "just now"),
            (now - 60, "1 min ago"),
            (now - 3_599, "59 min ago"),
            (now - 3_600, "1 hour ago"),
            (now - 7_200, "2 hours ago"),
            (now - 86_400, "1 day ago"),
            (now - 172_800, "2 days ago"),
            (now + 60, "just now"),
            (now + 86_400, "on 15 Nov 2023, 22:13 UTC"),
        ] {
            assert_eq!(ago(then, now), text);
        }
    }

    #[test]
    fn dates_follow_the_calendar() {
        for (seconds, text) in [
            (0, "1 Jan 1970, 00:00 UTC"),
            (1_700_000_000, "14 Nov 2023, 22:13 UTC"),
            (951_782_400, "29 Feb 2000, 00:00 UTC"),
            (1_709_251_199, "29 Feb 2024, 23:59 UTC"),
            (1_709_251_200, "1 Mar 2024, 00:00 UTC"),
            (253_402_300_799, "31 Dec 9999, 23:59 UTC"),
        ] {
            assert_eq!(date(seconds), text);
        }
    }
}
