use gpui::{App, Div, FocusHandle, KeyDownEvent, Role, Stateful, Window, div, prelude::*, px, rgb};
use std::ops::Range;

const MAX_LENGTH: usize = 96;

#[derive(Clone, Copy)]
pub(super) enum FieldKind {
    Address,
    Recipient,
    Amount,
}

impl FieldKind {
    fn accepts(self, byte: u8) -> bool {
        match self {
            Self::Address | Self::Recipient => {
                byte.is_ascii_alphanumeric() || b"-._".contains(&byte)
            }
            Self::Amount => byte.is_ascii_digit() || b".,".contains(&byte),
        }
    }

    fn error(self) -> &'static str {
        match self {
            Self::Address | Self::Recipient => {
                "Enter a single public address using letters, numbers, hyphens, periods or underscores."
            }
            Self::Amount => "Enter a decimal amount using digits and a decimal point.",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Address | Self::Recipient => "Public address or named NEAR account",
            Self::Amount => "Demo amount",
        }
    }

    fn placeholder(self) -> &'static str {
        match self {
            Self::Address | Self::Recipient => "Type or paste a public address",
            Self::Amount => "Enter an amount",
        }
    }
}

pub(super) enum Edit {
    SelectionChanged,
    TextChanged(Result<(), &'static str>),
}

#[derive(Default)]
pub(super) struct TextField {
    pub text: String,
    cursor: usize,
    select_all: bool,
}

impl TextField {
    fn insert(
        &mut self,
        at: Range<usize>,
        text: &str,
        kind: FieldKind,
    ) -> Result<(), &'static str> {
        // Integrated Monero recipients include a payment ID. Live lookups
        // keep the original input limit and never take a Monero address.
        let limit = if matches!(kind, FieldKind::Recipient) {
            106
        } else {
            MAX_LENGTH
        };
        if text.len() + (self.text.len() - at.len()) > limit
            || !text.bytes().all(|byte| kind.accepts(byte))
        {
            return Err(kind.error());
        }
        self.cursor = at.start + text.len();
        self.text.replace_range(at, text);
        self.select_all = false;
        Ok(())
    }

    pub(super) fn replace(&mut self, text: &str, kind: FieldKind) -> Result<(), &'static str> {
        self.insert(0..self.text.len(), text.trim(), kind)
    }

    pub(super) fn move_to_end(&mut self) {
        self.cursor = self.text.len();
        self.select_all = false;
    }

    fn selection(&self) -> Range<usize> {
        if self.select_all {
            0..self.text.len()
        } else {
            self.cursor..self.cursor
        }
    }

    pub(super) fn paste(&mut self, kind: FieldKind, cx: &App) -> Result<(), &'static str> {
        let text = cx
            .read_from_clipboard()
            .and_then(|item| item.text())
            .ok_or("No text is available to paste.")?;
        self.replace(&text, kind)
    }

    pub(super) fn on_key(
        &mut self,
        event: &KeyDownEvent,
        kind: FieldKind,
        cx: &App,
    ) -> Option<Edit> {
        let key = &event.keystroke;
        if key.modifiers.secondary(cx) {
            return match key.key.as_str() {
                "a" => {
                    self.select_all = true;
                    Some(Edit::SelectionChanged)
                }
                "v" if !event.is_held => Some(Edit::TextChanged(self.paste(kind, cx))),
                _ => None,
            };
        }
        if key.modifiers.control || key.modifiers.platform || key.modifiers.alt {
            return None;
        }
        let mut selection = self.selection();
        match key.key.as_str() {
            "left" => {
                self.cursor = selection
                    .start
                    .saturating_sub(usize::from(selection.is_empty()));
                self.select_all = false;
            }
            "right" => {
                self.cursor =
                    (selection.end + usize::from(selection.is_empty())).min(self.text.len());
                self.select_all = false;
            }
            "home" => {
                self.cursor = 0;
                self.select_all = false;
            }
            "end" => self.move_to_end(),
            "backspace" | "delete" => {
                if selection.is_empty() {
                    if key.key == "backspace" {
                        selection.start = selection.start.saturating_sub(1);
                    } else {
                        selection.end = (selection.end + 1).min(self.text.len());
                    }
                }
                return Some(Edit::TextChanged(self.insert(selection, "", kind)));
            }
            _ => {
                let text = key.key_char.as_ref()?;
                return Some(Edit::TextChanged(self.insert(selection, text, kind)));
            }
        }
        Some(Edit::SelectionChanged)
    }

    pub(super) fn element(
        &self,
        id: &'static str,
        kind: FieldKind,
        focus: &FocusHandle,
        window: &Window,
    ) -> Stateful<Div> {
        let focused = focus.is_focused(window);
        let selected = focused && self.select_all && !self.text.is_empty();
        let (before, after) = self.text.split_at(self.cursor);
        div()
            .id(id)
            .track_focus(focus)
            .tab_index(0)
            .role(Role::TextInput)
            .aria_label(kind.label())
            .w_full()
            .rounded_lg()
            .border_1()
            .border_color(rgb(if focused { 0x237458 } else { 0xbecec6 }))
            .bg(rgb(0xffffff))
            .px_3()
            .py_2()
            .flex()
            .items_center()
            .min_h(px(40.))
            .text_size(px(if self.text.len() > 65 { 11. } else { 15. }))
            .when(self.text.is_empty() && !focused, |d| {
                d.child(div().text_color(rgb(0x4b6663)).child(kind.placeholder()))
            })
            .when(selected, |d| {
                d.child(div().bg(rgb(0xdaf0df)).child(self.text.clone()))
            })
            .when(!selected, |d| {
                d.child(before.to_owned())
                    .when(focused, |d| {
                        d.child(div().w(px(1.5)).h(px(16.)).bg(rgb(0x237458)))
                    })
                    .child(after.to_owned())
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn integrated_recipient_fits_without_relaxing_live_input() {
        let mut field = TextField::default();
        let address = "4LL9oSLmtpccfufTMvppY6JwXNouMBzSkbLYfpAV5Usx3skxNgYeYTRj5UzqtReoS44qo9mtmXCqY45DJ852K5Jv2bYXZKKQePHES9khPK";
        assert!(field.replace(address, FieldKind::Address).is_err());
        field.replace(address, FieldKind::Recipient).unwrap();
        assert!(
            field
                .replace(&format!("{address}x"), FieldKind::Recipient)
                .is_err()
        );
        assert_eq!(field.text, address);
        assert!(
            voyager_review::review(
                voyager_core::Chain::Monero,
                "monero",
                &field.text,
                "XMR",
                "1"
            )
            .is_ok()
        );
    }
}
