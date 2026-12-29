use gpui::{Context, KeyDownEvent, MouseButton, Window, div, prelude::*, rgb};
use voyager_core::{Chain, Preview, preview};

use crate::{
    Portfolio,
    field::{Edit, FieldKind, TextField},
    live::button,
};

#[derive(Default)]
pub(super) struct FeeSimulator {
    amount: TextField,
    use_usdc: bool,
    input_error: Option<&'static str>,
    result: Option<Result<Preview, String>>,
}

impl FeeSimulator {
    fn symbol(&self, chain: Chain) -> &'static str {
        match chain {
            Chain::Ethereum | Chain::Base if self.use_usdc => "USDC",
            Chain::Ethereum | Chain::Base => "ETH",
            Chain::Bitcoin => "BTC",
            Chain::Solana => "SOL",
            Chain::Near => "NEAR",
            Chain::Monero => "XMR",
        }
    }
}

impl Portfolio {
    fn on_amount_key(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(edit) = self.simulator.amount.on_key(event, FieldKind::Amount, cx) {
            if let Edit::TextChanged(result) = edit {
                self.simulator.input_error = result.err();
                self.simulator.result = None;
            }
            cx.stop_propagation();
            cx.notify();
        }
    }

    fn preview_fee(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        if self.live_active || self.imported.is_some() || self.simulator.input_error.is_some() {
            return;
        }
        self.simulator.result = Some(preview(
            self.selected,
            self.simulator.symbol(self.selected),
            &self.simulator.amount.text,
        ));
        cx.notify();
    }

    pub(super) fn render_simulator(&self, window: &Window, cx: &Context<Self>) -> impl IntoElement {
        let simulator = &self.simulator;
        let evm = matches!(self.selected, Chain::Ethereum | Chain::Base);
        div()
            .rounded_xl()
            .p_4()
            .bg(rgb(0xe7efea))
            .flex()
            .flex_col()
            .gap_3()
            .child(div().text_lg().child("Fee simulator"))
            .child(
                div()
                    .text_sm()
                    .child("Estimates use sample balances and fixed demo fees."),
            )
            .when(evm, |d| {
                d.child(
                    div()
                        .flex()
                        .gap_2()
                        .child(button(
                            "simulate-eth",
                            "ETH",
                            true,
                            !simulator.use_usdc,
                            cx,
                            |this, _, cx| {
                                this.simulator.use_usdc = false;
                                this.simulator.result = None;
                                cx.notify();
                            },
                        ))
                        .child(button(
                            "simulate-usdc",
                            "USDC",
                            true,
                            simulator.use_usdc,
                            cx,
                            |this, _, cx| {
                                this.simulator.use_usdc = true;
                                this.simulator.result = None;
                                cx.notify();
                            },
                        )),
                )
            })
            .child(
                div()
                    .text_sm()
                    .child(format!("Amount in {}", simulator.symbol(self.selected))),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        simulator
                            .amount
                            .element(
                                "simulate-amount",
                                FieldKind::Amount,
                                &self.amount_focus,
                                window,
                            )
                            .flex_1()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, window, cx| {
                                    this.amount_focus.focus(window, cx);
                                    this.simulator.amount.move_to_end();
                                    cx.notify();
                                }),
                            )
                            .on_key_down(cx.listener(Self::on_amount_key)),
                    )
                    .child(button(
                        "simulate-preview",
                        "Preview fee",
                        simulator.input_error.is_none() && !simulator.amount.text.is_empty(),
                        simulator.input_error.is_none() && !simulator.amount.text.is_empty(),
                        cx,
                        Self::preview_fee,
                    )),
            )
            .when_some(simulator.input_error, |d, error| {
                d.child(div().text_sm().text_color(rgb(0x872b25)).child(error))
            })
            .when_some(simulator.result.as_ref(), |d, result| match result {
                Ok(_) if self.hidden => d.child("Preview amounts hidden"),
                Ok(value) => d.child(div().text_sm().child(format!(
                    "Amount {} {} · Fee {} {} · Remaining {} {}",
                    value.amount,
                    simulator.symbol(self.selected),
                    value.fee,
                    value.fee_symbol,
                    value.remaining,
                    simulator.symbol(self.selected),
                ))),
                Err(error) => d.child(
                    div()
                        .text_sm()
                        .text_color(rgb(0x872b25))
                        .child(error.clone()),
                ),
            })
    }
}
