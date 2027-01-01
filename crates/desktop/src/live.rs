use gpui::{
    Context, Div, KeyDownEvent, MouseButton, Role, Stateful, Window, div, prelude::*, px, rgb,
};
use std::collections::HashMap;
use voyager_core::Chain;
use voyager_live::{Error, Reading, lookup};

use crate::{
    Portfolio,
    field::{Edit, FieldKind, TextField},
    utc_observed_at,
};

#[derive(Default)]
pub(super) struct LivePortfolio {
    address: TextField,
    consent: bool,
    input_error: Option<&'static str>,
    pending: HashMap<Chain, Option<String>>,
    results: HashMap<Chain, Result<(String, Reading), &'static str>>,
}

enum CheckStatus<'a> {
    Pending,
    Cleared,
    Failed(&'static str),
    Observed {
        target: &'a str,
        reading: &'a Reading,
    },
}

impl LivePortfolio {
    fn status(&self, chain: Chain) -> Option<CheckStatus<'_>> {
        match (self.pending.get(&chain), self.results.get(&chain)) {
            (Some(Some(_)), _) => Some(CheckStatus::Pending),
            (Some(None), _) => Some(CheckStatus::Cleared),
            (_, Some(Err(message))) => Some(CheckStatus::Failed(message)),
            (_, Some(Ok((target, reading)))) => Some(CheckStatus::Observed { target, reading }),
            _ => None,
        }
    }

    fn other_checks(&self, selected: Chain) -> impl Iterator<Item = (Chain, CheckStatus<'_>)> {
        Chain::ALL
            .into_iter()
            .filter(move |chain| *chain != selected)
            .filter_map(|chain| match self.status(chain) {
                None | Some(CheckStatus::Cleared) => None,
                Some(status) => Some((chain, status)),
            })
    }

    pub(super) fn reset_input(&mut self) {
        self.address = TextField::default();
        self.consent = false;
        self.input_error = None;
    }

    pub(super) fn clear(&mut self) {
        self.reset_input();
        self.results.clear();
        // Keep each network occupied until its in-flight request finishes.
        self.pending.values_mut().for_each(|target| *target = None);
    }

    fn ready(&self, chain: Chain) -> bool {
        let has_input = chain == Chain::Monero || !self.address.text.is_empty();
        has_input && self.input_error.is_none() && !self.pending.contains_key(&chain)
    }

    fn start(&mut self, chain: Chain) -> Option<String> {
        if !self.consent || !self.ready(chain) {
            return None;
        }
        let target = if chain == Chain::Monero {
            String::new()
        } else {
            self.address.text.clone()
        };
        self.consent = false;
        self.results.remove(&chain);
        self.pending.insert(chain, Some(target.clone()));
        Some(target)
    }

    fn finish(&mut self, chain: Chain, result: Result<Reading, Error>) {
        let Some(Some(target)) = self.pending.remove(&chain) else {
            return;
        };
        let result = result
            .map(|value| (target, value))
            .map_err(|error| match error {
                Error::InvalidInput => "Enter one valid public address or named NEAR account.",
                _ if chain == Chain::Monero => {
                    "Check the local wallet RPC, login file and wallet sync."
                }
                _ => "Balance unavailable. Check the network and public address, then try again.",
            });
        self.results.insert(chain, result);
    }

    fn replace(&mut self, text: &str) {
        self.consent = false;
        self.input_error = self.address.replace(text, FieldKind::Address).err();
    }
}

fn render_check(status: CheckStatus<'_>, title: &'static str, hidden: bool, compact: bool) -> Div {
    let background = if compact { 0xffffff } else { 0x103a3c };
    let foreground = if compact { 0x143738 } else { 0xffffff };
    let muted = if compact { 0x4b6663 } else { 0xbee2d4 };
    let panel = div()
        .flex()
        .flex_col()
        .gap_2()
        .rounded_xl()
        .p_4()
        .bg(rgb(background))
        .text_color(rgb(foreground))
        .child(div().font_weight(gpui::FontWeight::BOLD).child(title));

    match status {
        CheckStatus::Pending => panel.child(div().text_sm().child("Checking balance…")),
        CheckStatus::Cleared => panel.child(
            div()
                .text_sm()
                .child("Waiting for the cleared request to finish."),
        ),
        CheckStatus::Failed(message) => panel.child(div().text_sm().child(message)),
        CheckStatus::Observed { target, reading } => {
            let address = if target.is_empty() {
                "All local accounts"
            } else {
                target
            };
            panel
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(rgb(muted))
                        .child(address.to_owned()),
                )
                .child(div().text_sm().text_color(rgb(muted)).child(format!(
                    "{} · Checked {}",
                    reading.height,
                    utc_observed_at(reading.observed_at)
                )))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap_3()
                        .children(reading.balances.iter().map(|entry| {
                            let amount = if hidden {
                                "Hidden"
                            } else {
                                entry.amount.as_str()
                            };
                            let long = amount.len() > 45;
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .when(long, |d| d.w_full())
                                .child(
                                    div()
                                        .text_sm()
                                        .text_color(rgb(muted))
                                        .child(entry.symbol.clone()),
                                )
                                .child(
                                    div()
                                        .text_size(px(if long { 12. } else { 16. }))
                                        .child(amount.to_owned()),
                                )
                        })),
                )
        }
    }
}

fn sample(chain: Chain) -> &'static str {
    match chain {
        Chain::Ethereum | Chain::Base | Chain::Arbitrum | Chain::Optimism | Chain::Polygon => {
            "0x000000000000000000000000000000000000dEaD"
        }
        Chain::Bitcoin => "1A1zP1eP5QGefi2DMPTfTL5SLmv7DivfNa",
        Chain::Solana => "11111111111111111111111111111111",
        Chain::Near => "wrap.near",
        Chain::Monero => "",
    }
}

pub(super) fn button(
    id: &'static str,
    label: &'static str,
    enabled: bool,
    active: bool,
    cx: &Context<Portfolio>,
    action: impl Fn(&mut Portfolio, &mut Window, &mut Context<Portfolio>) + Clone + 'static,
) -> Stateful<Div> {
    let control = div()
        .id(id)
        .role(Role::Button)
        .aria_label(label)
        .px_3()
        .py_2()
        .rounded_lg()
        .bg(rgb(if active { 0x143e40 } else { 0xdaf0df }))
        .text_color(rgb(if enabled && active {
            0xbffa8d
        } else if enabled {
            0x143738
        } else {
            0x536e61
        }))
        .text_sm()
        .child(label);
    if enabled {
        let keyboard = action.clone();
        control
            .tab_index(0)
            .cursor_pointer()
            .focus_visible(|style| style.shadow_md())
            .on_click(cx.listener(move |this, _, window, cx| action(this, window, cx)))
            .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                if !event.is_held && matches!(event.keystroke.key.as_str(), "enter" | "space") {
                    keyboard(this, window, cx);
                    cx.stop_propagation();
                }
            }))
    } else {
        control
    }
}

impl Portfolio {
    fn paste_address(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.live.consent = false;
        self.live.input_error = self.live.address.paste(FieldKind::Address, cx).err();
        self.address_focus.focus(window, cx);
        cx.notify();
    }

    fn on_address_key(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(edit) = self.live.address.on_key(event, FieldKind::Address, cx) {
            if let Edit::TextChanged(result) = edit {
                self.live.consent = false;
                self.live.input_error = result.err();
            }
            cx.stop_propagation();
            cx.notify();
        }
    }

    fn start_lookup(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        if !self.live_active || self.imported.is_some() {
            return;
        }
        let chain = self.selected;
        let Some(address) = self.live.start(chain) else {
            return;
        };
        let request = cx
            .background_executor()
            .spawn(async move { lookup(chain, &address) });
        cx.spawn(async move |view, cx| {
            let result = request.await;
            let _ = view.update(cx, |portfolio, cx| {
                portfolio.live.finish(chain, result);
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn render_address(&self, window: &Window, cx: &Context<Self>) -> Stateful<Div> {
        self.live
            .address
            .element(
                "public-address",
                FieldKind::Address,
                &self.address_focus,
                window,
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    this.address_focus.focus(window, cx);
                    this.live.address.move_to_end();
                    cx.notify();
                }),
            )
            .on_key_down(cx.listener(Self::on_address_key))
    }

    pub(super) fn render_live(&self, window: &Window, cx: &Context<Self>) -> impl IntoElement {
        let chain = self.selected;
        let local = chain == Chain::Monero;
        let consent = self.live.consent;
        let toggle = if self.hidden {
            "Show amounts"
        } else {
            "Hide amounts"
        };
        let mut other_checks = self.live.other_checks(chain).peekable();
        let has_other_checks = other_checks.peek().is_some();
        div()
            .flex_1()
            .min_w(px(0.))
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div().flex().items_center().justify_between()
                    .child(div().text_2xl().child(chain.name()))
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .child(button("live-privacy", toggle, true, false, cx, |this, _, cx| {
                                this.hidden = !this.hidden;
                                cx.notify();
                            }))
                            .child(button("live-clear", "Clear all", true, false, cx, |this, _, cx| {
                                this.live.clear();
                                cx.notify();
                            })),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .p_4()
                    .bg(rgb(0xe7efea))
                    .rounded_xl()
                    .child(div().text_sm().child(format!("Provider: {}", chain.provider())))
                    .child(div().text_sm().child(if local {
                        "This check reads the RPC wallet on this device. Verify wallet sync before relying on the balance. A view-only wallet may include spent outputs until you import their key images."
                    } else {
                        "The provider receives the public address you enter and can see your IP address. Only enter public data."
                    }))
                    .when(!local, |d| {
                        d.child(self.render_address(window, cx))
                            .child(div().flex().gap_2()
                                .child(button("live-paste", "Paste", true, false, cx, Self::paste_address))
                                .child(button("live-sample", "Use sample", true, false, cx, |this, window, cx| {
                                    this.live.replace(sample(this.selected));
                                    this.address_focus.focus(window, cx);
                                    cx.notify();
                                })))
                    })
                    .when_some(self.live.input_error, |d, message| {
                        d.child(div().text_sm().text_color(rgb(0x872b25)).child(message))
                    })
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .child(button(
                                "live-consent",
                                if consent { "Consent granted for one check" } else if local {
                                    "Allow one local wallet check"
                                } else {
                                    "Allow sending this address once"
                                },
                                self.live.ready(chain),
                                consent,
                                cx,
                                |this, _, cx| {
                                    if this.live.ready(this.selected) {
                                        this.live.consent = !this.live.consent;
                                        cx.notify();
                                    }
                                },
                            ))
                            .child(button(
                                "live-check",
                                "Check balance",
                                consent && self.live.ready(chain),
                                consent && self.live.ready(chain),
                                cx,
                                Self::start_lookup,
                            )),
                    ),
            )
            .child(match self.live.status(chain) {
                Some(status) => render_check(status, "Current check", self.hidden, false),
                None => div().text_sm().child("No balance check for this network yet."),
            })
            .when(has_other_checks, |layout| {
                layout.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(div().text_lg().child("Other network checks"))
                        .children(other_checks.map(|(network, status)| {
                            render_check(status, network.name(), self.hidden, true)
                        })),
                )
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reading() -> Reading {
        Reading {
            balances: voyager_core::demo(Chain::Bitcoin),
            height: "Confirmed".into(),
            observed_at: 1_700_000_000,
        }
    }

    #[test]
    fn consent_is_required_and_consumed_for_each_check() {
        let mut state = LivePortfolio::default();
        let chain = Chain::Bitcoin;
        state.replace(sample(chain));
        assert_eq!(state.start(chain), None);
        state.consent = true;
        assert_eq!(state.start(chain).as_deref(), Some(sample(chain)));
        assert_eq!(state.start(chain), None);
        state.finish(chain, Ok(reading()));
        assert_eq!(state.start(chain), None);
        assert!(state.results.get(&chain).is_some_and(Result::is_ok));
    }

    #[test]
    fn editing_and_switching_networks_revoke_consent() {
        let mut state = LivePortfolio::default();
        state.replace(sample(Chain::Base));
        state.consent = true;
        state.replace(sample(Chain::Ethereum));
        assert!(!state.consent);
        state.consent = true;
        state.reset_input();
        assert_eq!(state.start(Chain::Monero), None);
        assert!(state.address.text.is_empty());
    }

    #[test]
    fn clear_drops_recorded_and_inflight_results_without_allowing_duplicate_requests() {
        let mut state = LivePortfolio::default();
        state.replace(sample(Chain::Bitcoin));
        state.consent = true;
        assert!(state.start(Chain::Bitcoin).is_some());
        state.consent = true;
        assert_eq!(state.start(Chain::Monero).as_deref(), Some(""));
        state.finish(Chain::Monero, Err(Error::Unavailable));
        assert!(
            state
                .results
                .get(&Chain::Monero)
                .is_some_and(Result::is_err)
        );
        state.clear();
        assert!(state.address.text.is_empty());
        assert!(!state.consent);
        assert!(state.results.is_empty());
        state.replace(sample(Chain::Bitcoin));
        state.consent = true;
        assert_eq!(state.start(Chain::Bitcoin), None);
        state.finish(Chain::Bitcoin, Ok(reading()));
        assert!(state.results.is_empty());
        assert!(state.start(Chain::Bitcoin).is_some());
    }

    #[test]
    fn other_checks_keep_networks_separate_and_hide_cleared_requests() {
        let mut state = LivePortfolio::default();
        state.replace(sample(Chain::Bitcoin));
        state.consent = true;
        assert!(state.start(Chain::Bitcoin).is_some());
        state.finish(Chain::Bitcoin, Ok(reading()));
        state.consent = true;
        assert_eq!(state.start(Chain::Monero).as_deref(), Some(""));

        let others: Vec<_> = state.other_checks(Chain::Solana).collect();
        assert!(matches!(
            others.as_slice(),
            [
                (Chain::Bitcoin, CheckStatus::Observed { target, reading }),
                (Chain::Monero, CheckStatus::Pending)
            ] if *target == sample(Chain::Bitcoin)
                && reading.balances[0].amount == "0.0842"
        ));
        assert!(matches!(
            state.other_checks(Chain::Bitcoin).next(),
            Some((Chain::Monero, CheckStatus::Pending))
        ));

        state.clear();
        assert!(matches!(
            state.status(Chain::Monero),
            Some(CheckStatus::Cleared)
        ));
        assert_eq!(state.other_checks(Chain::Solana).count(), 0);
        state.finish(Chain::Monero, Err(Error::Unavailable));
        assert!(state.status(Chain::Monero).is_none());
    }

    #[test]
    fn clipboard_input_does_not_truncate_or_normalize_an_invalid_address() {
        let mut state = LivePortfolio::default();
        state.replace(sample(Chain::Solana));
        for invalid in ["word word".into(), "🗝".into(), "a".repeat(97)] {
            state.consent = true;
            state.replace(&invalid);
            assert!(!state.consent);
            assert_eq!(state.address.text, sample(Chain::Solana));
            assert!(state.input_error.is_some());
            assert!(!state.ready(Chain::Solana));
        }
    }
}
