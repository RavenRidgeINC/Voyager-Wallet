use super::*;

/// What the draft draws: a line with the text, then its rows.
const DRAFT: &str = include_str!("draft.txt");

#[test]
fn codes_match_the_draft_module_by_module() {
    let mut sizes = Vec::new();
    for block in DRAFT.split("= ").skip(1) {
        let mut lines = block.lines();
        let text = lines.next().unwrap();
        let rows: Vec<_> = lines.collect();
        let code = qr(text).unwrap();
        assert_eq!(code.size, rows.len(), "{text}");
        assert_eq!(code.dark.len(), code.size * code.size);
        let drawn: Vec<String> = code
            .dark
            .chunks(code.size)
            .map(|row| {
                row.iter()
                    .map(|&dark| if dark { '#' } else { '.' })
                    .collect()
            })
            .collect();
        assert_eq!(drawn, rows, "{text}");
        sizes.push(code.size);
    }
    assert_eq!(sizes.len(), 10);
    for size in [21, 25, 29, 33, 37] {
        assert!(sizes.contains(&size));
    }
}

#[test]
fn the_smallest_code_that_fits_is_used_up_to_106_bytes() {
    for (length, size) in [
        (0, Some(21)),
        (17, Some(21)),
        (18, Some(25)),
        (32, Some(25)),
        (33, Some(29)),
        (53, Some(29)),
        (54, Some(33)),
        (78, Some(33)),
        (79, Some(37)),
        (106, Some(37)),
        (107, None),
        (5000, None),
    ] {
        assert_eq!(qr(&"a".repeat(length)).map(|code| code.size), size);
    }
    // The limit counts bytes, not letters.
    assert!(qr(&"é".repeat(53)).is_some());
    assert!(qr(&"é".repeat(54)).is_none());
}

#[test]
fn check_bytes_match_the_example_in_the_qr_standard() {
    // "01234567" as a version 1-M code, from ISO/IEC 18004 annex I.
    let data = [
        0x10, 0x20, 0x0c, 0x56, 0x61, 0x80, 0xec, 0x11, 0xec, 0x11, 0xec, 0x11, 0xec, 0x11, 0xec,
        0x11,
    ];
    let check = [0xa5, 0x24, 0xd4, 0xc1, 0xed, 0x36, 0xc7, 0x87, 0x2c, 0x55];
    assert_eq!(check_bytes(&data, 10), check);
}
