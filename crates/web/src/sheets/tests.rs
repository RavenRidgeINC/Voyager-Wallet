use super::*;
use crate::app::tests::with;
use crate::pages::tests::example;
use crate::route::Route;
use crate::store::tests::{BASE, BTC, EVM, SOL};

const FILE: &str = r#"{"version":1,"chain":"ethereum","observed_at":1600000000,"balances":[{"symbol":"ETH","amount":"44.125"},{"symbol":"USDC","amount":"77.5"}]}"#;

fn open<D: Disk>(app: &mut App<D>, sheet: &str) -> String {
    app.act("sheet", sheet);
    app.panel().map(|panel| panel.html).unwrap_or_default()
}

#[test]
fn receive_warns_about_the_network_and_shows_the_whole_address() {
    let mut app = example("Main");
    app.visit(Route::Home);
    let list = open(&mut app, "receive");
    // By network, and without the one that has no address.
    let mut places = ["Base", "Bitcoin", "Ethereum", "NEAR", "Solana"]
        .map(|name| list.find(&format!("<small>{name}</small>")).unwrap());
    assert!(places.is_sorted() && !list.contains("Cold"));
    places.sort_unstable();
    assert!(list.contains("Show address and QR code for Savings, Bitcoin, bc1qw508…f3t4"));

    let code = open(&mut app, "code/2");
    let warning = "Only send ETH or USDC on Base to this address. Anything else could be lost.";
    assert!(code.contains(warning) && code.contains(&addr(BASE)));
    assert!(code.contains("QR code of the address below") && code.contains("Back"));
    assert!(open(&mut app, "code/5").contains("Only send NEAR to this address."));
    let mut polygon = with(&[("Main", Chain::Polygon, EVM)]);
    let code = open(&mut polygon, "code/1");
    assert!(code.contains("Only send POL or USDC on Polygon to this address."));
    assert!(open(&mut app, "code/6").is_empty());
    // From the account's own page there is no list to go back to.
    app.visit(Route::Account(2));
    assert!(!open(&mut app, "code/2").contains("Back"));
    // Nobody should pay the made-up ones, and every place that offers them says so below its heading.
    let note = r#"</button></div><div class="sheetbody"><p class="note made">These addresses are made up.</p>"#;
    for (route, made_up) in [(Route::Home, false), (Route::Sample, true)] {
        app.visit(route);
        for sheet in ["receive", "code/1"] {
            assert_eq!(open(&mut app, sheet).contains(note), made_up, "{sheet}");
        }
        let html = open(&mut app, "code/1");
        assert_eq!(
            html.contains("Only send") || html.contains("fail"),
            !made_up
        );
    }
    app.visit(Route::SampleAccount(1));
    assert!(open(&mut app, "code/1").contains(note));
}

#[test]
fn a_choice_marks_what_is_chosen_now() {
    let mut app = example("Main");
    app.visit(Route::Home);
    app.act("network", "near");
    let menu = open(&mut app, "networks");
    assert!(app.panel().unwrap().menu);
    let chosen: Vec<_> = menu.split(r#" aria-current="true""#).collect();
    assert_eq!(chosen.len(), 2);
    assert!(
        chosen[0].ends_with(r#"data-act="network" data-id="near""#),
        "{}",
        chosen[0]
    );
    app.visit(Route::Account(3));
    let all = open(&mut app, "accounts");
    let chosen = all.split(r#" aria-current="true""#).nth(1).unwrap();
    assert!(
        chosen
            .split("</button>")
            .next()
            .unwrap()
            .contains("Savings")
    );
    assert!(!app.panel().unwrap().menu);
}

#[test]
fn only_the_panel_for_balance_files_moves() {
    let mut app = example("Main");
    app.visit(Route::Home);
    for (sheet, slides) in [("file", true), ("receive", false), ("networks", false)] {
        app.act("sheet", sheet);
        assert_eq!(app.panel().unwrap().slides, slides, "{sheet}");
    }
    app.act("sheet", "file");
    for text in [None, Some(FILE)] {
        app.file(text);
        assert!(app.panel().unwrap().slides, "every step");
    }
    app.act("attach", "1");
    assert_eq!(app.sheet, Some(Sheet::Older(1)));
    assert!(app.panel().unwrap().slides, "every step");
}

#[test]
fn check_all_says_together_only_if_somebody_learns_that() {
    let mut app = with(&[
        ("Main", Chain::Ethereum, EVM),
        ("Savings", Chain::Bitcoin, BTC),
    ]);
    let question = open(&mut app, "check-all");
    assert!(question.contains("Check 2 accounts?") && !question.contains("belong"));
    assert!(!question.contains("Not included"));
    // One service for one network, and one that has a name for each.
    for (other, one_service) in [(Chain::Polygon, false), (Chain::Ethereum, true)] {
        let mut app = with(&[("Main", Chain::Polygon, EVM), ("Spending", other, BASE)]);
        let question = open(&mut app, "check-all");
        assert!(question.contains("can tell that they belong together."));
        let names = "All names ending in publicnode.com belong to one service.";
        assert_eq!(question.contains(names), one_service);
    }
    // Nothing to ask about, so no question either.
    let mut app = with(&[("Trading", Chain::Solana, SOL)]);
    assert!(open(&mut app, "check-all").is_empty());
    assert_eq!(app.sheet, None);
}

#[test]
fn removing_says_where_the_money_is() {
    let mut app = example("Main");
    for (id, again) in [(1, false), (6, true)] {
        app.visit(Route::Account(id));
        let question = open(&mut app, "remove");
        assert!(question.contains("Your money stays where it is."));
        assert_eq!(question.contains("you need its balance file"), again);
    }
    assert!(open(&mut app, "forget").contains("Your money stays where it is."));
}

#[test]
fn a_file_from_the_future_is_doubted() {
    let mut app = with(&[]);
    app.now = 1_600_000_000;
    open(&mut app, "file");
    app.file(Some(FILE));
    assert!(!app.panel().unwrap().html.contains("in the future"));
    app.now -= 86_401;
    let words = "This file isn’t verified. This file’s date is in the future.";
    assert!(app.panel().unwrap().html.contains(words));
}

/// Whoever scans the code pays into that address, so it has to be the one below it.
#[test]
fn the_code_holds_the_address_below_it() {
    let monero = "888tNkZrPN6JsEgekjMnABU4TBzc2Dt29EPAvkRxbANsAnjyPbb3iQ1YBRk1UXcdRsiKc9dhwMVgN5S9cQUiyoogDavup3H";
    let mut app = with(&[
        ("", Chain::Ethereum, EVM),
        ("", Chain::Base, BASE),
        ("", Chain::Bitcoin, BTC),
        ("", Chain::Solana, SOL),
        ("", Chain::Near, "sample.near"),
        ("", Chain::Monero, monero),
    ]);
    let part = |html: &str, from: &str, to: &str| {
        let (_, rest) = html.split_once(from).unwrap();
        rest.split_once(to).unwrap().0.to_owned()
    };
    let mut seen = std::collections::BTreeSet::new();
    for route in [Route::Home, Route::Sample] {
        app.visit(route);
        for id in 1..=6 {
            let html = open(&mut app, &format!("code/{id}"));
            if html.is_empty() {
                // Monero has no address in the sample wallet.
                assert_eq!((route, id), (Route::Sample, 6));
                continue;
            }
            let shown = part(&html, r#"<p class="addr">"#, "</p>");
            let shown = shown.replace("<span>", "").replace("</span>", "");
            assert_eq!(Some(&shown), app.account(id).unwrap().address.as_ref());
            // Every dark square is drawn as `M3 4h1v1h-1z`, column and row.
            let drawn: Vec<(usize, usize)> = part(&html, r#"/><path d=""#, r#"""#)
                .split_terminator("h1v1h-1z")
                .map(|square| {
                    let square = square.strip_prefix('M').unwrap();
                    let (column, row) = square.split_once(' ').unwrap();
                    (row.parse().unwrap(), column.parse().unwrap())
                })
                .collect();
            let code = qr(&shown).unwrap();
            let dark = (0..code.dark.len()).filter(|at| code.dark[*at]);
            let dark: Vec<_> = dark.map(|at| (at / code.size, at % code.size)).collect();
            assert!(drawn.len() > 200);
            assert_eq!(drawn, dark, "{shown}");
            let side = code.size + 8;
            assert!(html.contains(&format!(r#"viewBox="-4 -4 {side} {side}""#)));
            seen.insert((shown, drawn));
        }
    }
    let codes: std::collections::BTreeSet<_> = seen.iter().map(|(_, code)| code).collect();
    assert!(seen.len() > 8 && codes.len() == seen.len());
}
