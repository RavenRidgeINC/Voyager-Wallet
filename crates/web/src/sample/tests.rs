use super::*;
use crate::app::tests::with;
use crate::route::Route;

const IDS: std::ops::RangeInclusive<u32> = 1..=5;

fn hint(form: &SendForm, name: &str) -> String {
    let hints = form.hints().into_iter();
    hints
        .filter(|(other, _)| *other == name)
        .map(|(_, html)| html)
        .collect()
}

fn paid(form: &SendForm) -> Preview {
    form.review().unwrap().preview
}

#[test]
fn sample_payees_pass_the_checks_of_their_network() {
    for id in IDS {
        let mut form = SendForm::new(id);
        assert_eq!(form.id(), id);
        let payee = sample_payee(form.from.chain);
        assert_eq!(normalize(form.from.chain, payee).as_deref(), Some(payee));
        form.fill(false);
        assert_eq!(form.recipient(), Recipient::Fine(payee.into()));
    }
    // Monero has no address here, so it can't send. Neither can an account that isn't there.
    for id in [6, 0, 7] {
        assert_eq!(SendForm::new(id).id(), 1);
    }
}

#[test]
fn send_all_keeps_the_fee_back() {
    for (id, symbol, amount) in [
        (1, "ETH", "1.24458"),
        (1, "USDC", "1240.75"),
        (2, "ETH", "0.00002"),
        (3, "BTC", "0.084185"),
        (4, "SOL", "12.749995"),
        (5, "NEAR", "48.4999"),
    ] {
        let mut form = SendForm::new(id);
        form.fill(false);
        form.pick(symbol);
        assert_eq!(form.send_all(), amount, "{id} {symbol}");
        assert_eq!((paid(&form).remaining.as_str(), form.submit()), ("0", None));
    }
}

#[test]
fn base_is_short_of_eth_for_the_usdc_fee() {
    let mut form = SendForm::new(2);
    // The fee is known all the same. It is said to be too much before anybody types an amount.
    assert!(hint(&form, "quote").contains("0.00008 ETH"));
    assert!(hint(&form, "quote").contains("You need 0.00004 more ETH."));
    form.fill(false);
    assert_eq!((form.symbol, form.send_all().as_str()), ("USDC", "356.4"));
    assert!(form.review().is_none());
    assert_eq!(form.submit(), Some("amount"));
    let text = hint(&form, "quote");
    assert!(text.contains("You need 0.00004 more ETH."), "{text}");
    form.pick("ETH");
    form.send_all();
    assert_eq!(paid(&form).fee, "0.00002");
}

#[test]
fn amounts_are_checked_against_the_chosen_account() {
    let mut form = SendForm::new(3);
    form.fill(false);
    for (amount, words) in [
        ("0.0842", "too low to cover the network fee"),
        ("0.0843", "Your BTC balance on Bitcoin is too low"),
        ("0.000000001", "Use up to 8 decimal places."),
        ("1e3", "Enter a positive amount"),
        ("<b>", "Enter a positive amount"),
    ] {
        form.enter_amount(amount.into());
        assert!(hint(&form, "quote").contains(words), "{amount}");
        assert!(form.submit().is_some());
    }
    // Something that may still become an amount is no mistake yet.
    for amount in ["", "0", "0.", "0,0", "1."] {
        form.enter_amount(amount.into());
        assert!(!hint(&form, "quote").contains("fail"), "{amount}");
        form.leave("amount");
        let named = hint(&form, "quote").contains("fail");
        assert_eq!(named, !amount.is_empty(), "{amount}");
    }
    form.enter_amount(String::new());
    form.submit();
    assert!(hint(&form, "quote").contains("Enter an amount."));
    form.enter_amount("0,05".into());
    let paid = paid(&form);
    assert_eq!(
        (&paid.amount[..], &paid.remaining[..]),
        ("0.05", "0.034185")
    );
    assert!(hint(&form, "quote").contains("<dt>Left in Savings</dt><dd>0.034185 BTC</dd>"));
}

#[test]
fn a_lookalike_needs_a_tick_for_exactly_this_address() {
    for id in IDS {
        let mut form = SendForm::new(id);
        form.pick(symbols(form.from.chain)[0]);
        form.send_all();
        let fake = form.fill(true);
        let known = sample_payee(form.from.chain);
        assert_eq!(form.recipient(), Recipient::Lookalike(fake.clone(), known));
        let warning = hint(&form, "to");
        assert!(warning.contains("This address looks like another one"));
        assert!(warning.contains(&addr_marked(known, &fake)) && warning.contains("<mark>"));
        assert_eq!(form.submit(), Some("sure"));

        form.confirm(true);
        assert_eq!(form.submit(), None);
        assert_eq!(form.review().unwrap().to, fake);
        // Another address, and another tick.
        let mut other = form.clone();
        let another = match form.from.chain {
            Chain::Ethereum | Chain::Base => "0x000abcdefabcdefabcdefabcdefabcdefabc0b0b".into(),
            Chain::Near => "sample-frjend.near".into(),
            _ => format!("{fake}1"),
        };
        other.enter_to(another, true);
        assert!(other.review().is_none(), "{id}");
        assert!(!hint(&other, "to").contains(r#"data-f="sure" checked"#));
        form.confirm(false);
        assert!(form.review().is_none());
    }
}

#[test]
fn a_real_address_that_looks_like_the_own_one_is_caught_too() {
    let mut form = SendForm::new(1);
    form.send_all();
    let twin = "0x000abcdefabcdefabcdefabcdefabcdefabc11ce";
    form.enter_to(twin.into(), true);
    let own = form.from.address;
    assert_eq!(form.recipient(), Recipient::Lookalike(twin.into(), own));
    assert!(hint(&form, "to").contains("Your account Main"));
    form.enter_to("0x52908400098527886E0F7030069857D2E4169EE7".into(), true);
    assert!(matches!(form.recipient(), Recipient::Fine(_)));
    assert!(hint(&form, "to").is_empty());
}

#[test]
fn wrong_recipients_are_explained() {
    let mut form = SendForm::new(1);
    form.send_all();
    for (to, words) in [
        (
            form.from.address,
            "Use a different address from the sending account.",
        ),
        (
            sample_payee(Chain::Bitcoin),
            "This address is on Bitcoin. Main is on Ethereum.",
        ),
        (
            "0x52908400098527886E0F7030069857D2E4169ee7",
            "may be mistyped or cut off",
        ),
        ("hello", "This isn’t an address on Ethereum."),
        ("", "Enter the address you’re sending to."),
    ] {
        // Not while somebody types, but once the field is left.
        form.enter_to(to.into(), false);
        assert!(hint(&form, "to").is_empty(), "{to}");
        form.leave("to");
        assert_eq!(hint(&form, "to").contains(words), !to.is_empty(), "{to}");
        assert_eq!(form.submit(), Some("to"));
        assert!(hint(&form, "to").contains(words), "{to}");
    }
}

#[test]
fn another_account_or_coin_starts_over() {
    let mut app = with(&[]);
    app.visit(Route::Send);
    app.act("fill", "payee");
    app.act("max", "");
    app.act("symbol", "USDC");
    assert_eq!(
        (app.send.amount.as_str(), app.send.to.is_empty()),
        ("", false)
    );
    app.act("symbol", "DOGE");
    assert_eq!(app.send.symbol, "USDC");
    app.act("max", "");
    app.act("from", "3");
    assert_eq!((app.send.to.as_str(), app.send.amount.as_str()), ("", ""));
    assert_eq!((app.send.id(), app.send.symbol), (3, "BTC"));
}

#[test]
fn every_page_says_that_it_is_a_sample() {
    let mut app = with(&[]);
    app.visit(Route::Sample);
    assert!(app.page().contains("Sample wallet") && app.page().contains("Made-up money"));
    for id in 1..=6 {
        app.visit(Route::SampleAccount(id));
        let page = app.page();
        assert!(page.contains("Sample wallet") && page.contains("No real funds"));
        // Nothing here can be asked about, renamed or removed. Monero can't send.
        for word in ["Check balance", "Rename", "Remove", "Forget"] {
            assert!(!page.contains(word), "{word}");
        }
        assert_eq!(page.contains(r#"data-act="send""#), id != 6);
    }
    app.visit(Route::Send);
    assert!(app.page().contains("Sample wallet"));
}

#[test]
fn nothing_suggests_a_transfer_happened() {
    let mut app = with(&[]);
    app.visit(Route::Send);
    app.act("symbol", "USDC");
    app.act("fill", "payee");
    app.input("amount", "10,25", false);
    app.visit(Route::Review);
    let page = app.page();
    for words in [
        "Voyager can’t send yet. Nothing left the sample wallet.",
        "Sample wallet",
        "10.25 USDC",
        "1,230.5 USDC",
        "0.00126 ETH",
        &addr(sample_payee(Chain::Ethereum)),
    ] {
        assert!(page.contains(words), "{words}");
    }
    assert!(!page.to_lowercase().contains("sent"));
}
