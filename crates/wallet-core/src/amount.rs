//! Exact decimal text. Nothing here rounds.

/// Digits before and after the point. `None` unless the amount is written in its one canonical form.
pub(crate) fn digits(amount: &str) -> Option<(&str, &str)> {
    let (whole, fraction) = amount.split_once('.').unwrap_or((amount, ""));
    let canonical = !whole.is_empty()
        && (whole == "0" || !whole.starts_with('0'))
        && !amount.ends_with('.')
        && !fraction.ends_with('0')
        && whole
            .bytes()
            .chain(fraction.bytes())
            .all(|byte| byte.is_ascii_digit());
    canonical.then_some((whole, fraction))
}

/// Adds canonical decimal amounts of one coin. `None` if any of them is malformed.
pub fn sum<'a>(amounts: impl IntoIterator<Item = &'a str>) -> Option<String> {
    // Whole digits run from the point to the left, fraction digits to the right.
    let (mut whole, mut fraction) = (vec![b'0'], Vec::new());
    for amount in amounts {
        let (more_whole, more_fraction) = digits(amount)?;
        whole.resize(whole.len().max(more_whole.len()), b'0');
        fraction.resize(fraction.len().max(more_fraction.len()), b'0');
        let mut carry = 0;
        for (digit, more) in fraction.iter_mut().zip(more_fraction.bytes()).rev() {
            carry = add(digit, more, carry);
        }
        let more = more_whole.bytes().rev().chain(std::iter::repeat(b'0'));
        for (digit, more) in whole.iter_mut().zip(more) {
            carry = add(digit, more, carry);
        }
        if carry > 0 {
            whole.push(b'0' + carry);
        }
    }
    let mut total: String = whole.iter().rev().map(|&digit| char::from(digit)).collect();
    total.push('.');
    total.extend(fraction.iter().map(|&digit| char::from(digit)));
    let length = total.trim_end_matches('0').trim_end_matches('.').len();
    total.truncate(length);
    Some(total)
}

fn add(digit: &mut u8, more: u8, carry: u8) -> u8 {
    let value = (*digit - b'0') + (more - b'0') + carry;
    *digit = b'0' + value % 10;
    value / 10
}

/// `1240.75` becomes `1,240.75`.
pub fn grouped(amount: &str) -> String {
    let whole = amount.bytes().take_while(u8::is_ascii_digit).count();
    let mut text = String::with_capacity(amount.len() + whole / 3);
    for (index, digit) in amount[..whole].char_indices() {
        if index > 0 && (whole - index) % 3 == 0 {
            text.push(',');
        }
        text.push(digit);
    }
    text + &amount[whole..]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sums_are_exact_and_canonical_at_any_size() {
        for (amounts, total) in [
            (&[][..], "0"),
            (&["0"], "0"),
            (&["0", "0"], "0"),
            (&["10"], "10"),
            (&["100", "0"], "100"),
            (&["0.5", "0.5"], "1"),
            (&["9.99", "0.01"], "10"),
            (&["99", "1"], "100"),
            (&["1", "999.999"], "1000.999"),
            (&["1.245", "0.00004"], "1.24504"),
            (&["1240.75", "356.4"], "1597.15"),
            (&["0.1", "0.2"], "0.3"),
            (
                &["0.000000000000000000000001", "48.5"],
                "48.500000000000000000000001",
            ),
            (
                &["9007199254740993", "0.000000000000000001"],
                "9007199254740993.000000000000000001",
            ),
        ] {
            assert_eq!(
                sum(amounts.iter().copied()).as_deref(),
                Some(total),
                "{amounts:?}"
            );
        }

        let nines = "9".repeat(500);
        let long = format!("{nines}.{nines}");
        let one = format!("0.{}1", "0".repeat(499));
        assert_eq!(
            sum([long.as_str(), &one]),
            Some(format!("1{}", "0".repeat(500)))
        );
        let many = ["0.1"; 1000];
        assert_eq!(sum(many).as_deref(), Some("100"));
    }

    #[test]
    fn sum_agrees_with_integers_in_the_smallest_unit() {
        let amount = |units: u128| {
            let text = format!("{}.{:06}", units / 1_000_000, units % 1_000_000);
            text.trim_end_matches('0').trim_end_matches('.').to_owned()
        };
        let (mut seed, mut units, mut total) = (7_u128, 0_u128, "0".to_owned());
        for _ in 0..2_000 {
            seed = seed * 6_364_136_223_846_793_005 % 0xffff_ffff_ffff_ffc5;
            let next = seed % 10_u128.pow((seed % 19) as u32 + 1);
            units += next;
            total = sum([total.as_str(), &amount(next)]).unwrap();
            assert_eq!(total, amount(units));
        }
    }

    #[test]
    fn sum_rejects_the_whole_list_if_one_amount_is_malformed() {
        for bad in [
            "", ".", "1.", ".1", "01", "00", "1.0", "0.0", "-1", "+1", "1e3", " 1", "1 ", "1,000",
            "1.2.3", "1_0", "١", "NaN",
        ] {
            assert_eq!(sum(["1", bad]), None, "{bad:?}");
            assert_eq!(sum([bad]), None, "{bad:?}");
        }
    }

    #[test]
    fn grouping_touches_only_the_whole_part() {
        for (amount, text) in [
            ("0", "0"),
            ("999", "999"),
            ("1000", "1,000"),
            ("1240.75", "1,240.75"),
            ("1597.15", "1,597.15"),
            ("123456", "123,456"),
            ("1234567.1234567", "1,234,567.1234567"),
            ("0.0001234", "0.0001234"),
            ("", ""),
            ("sample", "sample"),
            ("١٢٣٤", "١٢٣٤"),
        ] {
            assert_eq!(grouped(amount), text);
        }
    }
}
