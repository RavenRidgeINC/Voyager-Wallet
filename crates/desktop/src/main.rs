mod field;
mod live;
mod simulator;
mod snapshot;

use gpui::{
    App, Bounds, Context, FocusHandle, FontWeight, KeyDownEvent, Role, Window, WindowBounds,
    WindowOptions, div, prelude::*, px, rgb, size,
};
use live::{LivePortfolio, button};
use simulator::FeeSimulator;
use snapshot::Snapshot;
use std::{
    env, io,
    process::ExitCode,
    time::{SystemTime, UNIX_EPOCH},
};
use voyager_core::{Chain, demo};

fn utc_observed_at(seconds: u64) -> String {
    i64::try_from(seconds)
        .ok()
        .and_then(|value| jiff::Timestamp::from_second(value).ok())
        .map_or_else(
            || format!("Unix time {seconds}"),
            |instant| instant.strftime("%Y-%m-%d %H:%M:%S UTC").to_string(),
        )
}

struct Portfolio {
    selected: Chain,
    imported: Option<Snapshot>,
    hidden: bool,
    live_active: bool,
    live: LivePortfolio,
    address_focus: FocusHandle,
    simulator: FeeSimulator,
    amount_focus: FocusHandle,
}

impl Portfolio {
    fn render_other_demo_balances(&self) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(div().text_lg().child("Other sample balances"))
            .children(
                Chain::ALL
                    .into_iter()
                    .filter(|chain| *chain != self.selected)
                    .map(|chain| {
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_3()
                            .p_3()
                            .rounded_lg()
                            .bg(rgb(0xffffff))
                            .child(
                                div()
                                    .w(px(96.))
                                    .font_weight(FontWeight::BOLD)
                                    .child(chain.name()),
                            )
                            .children(demo(chain).into_iter().map(|balance| {
                                let amount = if self.hidden {
                                    "Hidden"
                                } else {
                                    &balance.amount
                                };
                                div()
                                    .text_sm()
                                    .child(format!("{} {amount}", balance.symbol))
                            }))
                    }),
            )
    }
}

impl Render for Portfolio {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let chain = self.selected;
        let sample = demo(chain);
        let amounts = self
            .imported
            .as_ref()
            .map_or(sample.as_slice(), |data| data.balances.as_slice());
        let networks = Chain::ALL
            .into_iter()
            .filter(|c| self.imported.is_none() || *c == chain);
        let (mode, note) = match &self.imported {
            None if self.live_active => ("LIVE BALANCES", String::new()),
            None => (
                "OFFLINE DEMO",
                "Sample balances only. Select a network to explore.".to_string(),
            ),
            Some(data) => {
                let now = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs();
                let age = now
                    .checked_sub(data.observed_at)
                    .map_or("unknown".into(), |n| format!("{n}s at last render"));
                (
                    "IMPORTED SNAPSHOT",
                    format!(
                        "Observed {} ({age}). No automatic refresh.",
                        utc_observed_at(data.observed_at)
                    ),
                )
            }
        };
        let toggle = if self.hidden {
            "Show amounts"
        } else {
            "Hide amounts"
        };
        div()
            .id("portfolio")
            .size_full()
            .overflow_y_scroll()
            .on_key_down(|event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "tab" {
                    if event.keystroke.modifiers.shift {
                        window.focus_prev(cx);
                    } else {
                        window.focus_next(cx);
                    }
                    cx.stop_propagation();
                }
            })
            .bg(rgb(0xf2f5f1))
            .text_color(rgb(0x143738))
            .p_8()
            .flex()
            .flex_col()
            .gap_6()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_2xl()
                            .font_weight(FontWeight::BOLD)
                            .child("Voyager Wallet"),
                    )
                    .when(self.imported.is_none(), |d| {
                        d.child(button(
                            "portfolio-mode",
                            if self.live_active {
                                "Offline demo"
                            } else {
                                "Live balances"
                            },
                            true,
                            false,
                            cx,
                            |this, _, cx| {
                                this.live.clear();
                                this.simulator = FeeSimulator::default();
                                this.live_active = !this.live_active;
                                cx.notify();
                            },
                        ))
                    })
                    .child(
                        div()
                            .bg(rgb(0xdaf0df))
                            .rounded_full()
                            .px_4()
                            .py_2()
                            .text_sm()
                            .child(mode),
                    ),
            )
            .child(
                div()
                    .flex()
                    .gap_6()
                    .child(
                        div()
                            .w(px(178.))
                            .flex_shrink_0()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(rgb(0x4b6663))
                                    .mb_2()
                                    .child("NETWORKS"),
                            )
                            .children(networks.map(|network| {
                                let selected = chain == network;
                                div()
                                    .id(network.name())
                                    .role(Role::Button)
                                    .aria_label(network.name())
                                    .tab_index(0)
                                    .cursor_pointer()
                                    .focus_visible(|style| style.shadow_md())
                                    .rounded_lg()
                                    .px_4()
                                    .py_3()
                                    .bg(rgb(if selected { 0x143e40 } else { 0xffffff }))
                                    .text_color(rgb(if selected { 0xbffa8d } else { 0x143e40 }))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if this.selected != network {
                                            this.live.reset_input();
                                            this.simulator = FeeSimulator::default();
                                            this.selected = network;
                                            cx.notify();
                                        }
                                    }))
                                    .on_key_down(cx.listener(
                                        move |this, event: &KeyDownEvent, _, cx| {
                                            if !event.is_held
                                                && matches!(
                                                    event.keystroke.key.as_str(),
                                                    "enter" | "space"
                                                )
                                                && this.selected != network
                                            {
                                                this.live.reset_input();
                                                this.simulator = FeeSimulator::default();
                                                this.selected = network;
                                                cx.stop_propagation();
                                                cx.notify();
                                            }
                                        },
                                    ))
                                    .child(network.name())
                            })),
                    )
                    .child(if self.live_active {
                        self.render_live(window, cx).into_any_element()
                    } else {
                        div()
                            .flex_1()
                            .flex()
                            .flex_col()
                            .gap_4()
                            .child(
                                div()
                                    .rounded_xl()
                                    .bg(rgb(0x103a3c))
                                    .text_color(rgb(0xffffff))
                                    .p_6()
                                    .flex()
                                    .flex_col()
                                    .gap_5()
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .child(
                                                div()
                                                    .text_2xl()
                                                    .font_weight(FontWeight::BOLD)
                                                    .child(chain.name()),
                                            )
                                            .child(button(
                                                "privacy",
                                                toggle,
                                                true,
                                                false,
                                                cx,
                                                |this, _, cx| {
                                                    this.hidden = !this.hidden;
                                                    cx.notify();
                                                },
                                            )),
                                    )
                                    .children(amounts.iter().map(|entry| {
                                        let amount = if self.hidden {
                                            "Hidden".to_owned()
                                        } else {
                                            entry.amount.clone()
                                        };
                                        div()
                                            .border_t_1()
                                            .border_color(rgb(0x396164))
                                            .pt_3()
                                            .flex()
                                            .flex_col()
                                            .gap_1()
                                            .child(
                                                div()
                                                    .text_sm()
                                                    .text_color(rgb(0xbee2d4))
                                                    .child(entry.symbol.clone()),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(if amount.len() > 45 {
                                                        12.
                                                    } else if amount.len() > 26 {
                                                        18.
                                                    } else {
                                                        26.
                                                    }))
                                                    .child(amount),
                                            )
                                    })),
                            )
                            .when(self.imported.is_none(), |d| {
                                d.child(self.render_simulator(window, cx))
                                    .child(self.render_other_demo_balances())
                            })
                            .child(div().text_sm().child(note))
                            .when(chain == Chain::Monero, |d| {
                                d.child("Verify wallet sync. Unlocked XMR is part of the total.")
                            })
                            .when(chain == Chain::Bitcoin, |d| {
                                d.child("Confirmed funds for one address only.")
                            })
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(rgb(0x4b6663))
                                    .child("Read only. No signing or transfers."),
                            )
                            .into_any_element()
                    }),
            )
    }
}

fn run() -> Result<(), &'static str> {
    let args: Vec<_> = env::args().skip(1).collect();
    let live_active = args.as_slice() == ["--live"];
    let imported = match args.as_slice() {
        [] => None,
        [flag] if flag == "--live" => None,
        [flag] if flag == "--snapshot" || flag == "--check" => {
            let data = Snapshot::read(io::stdin().lock())?;
            if flag == "--check" {
                println!(
                    "Valid {} snapshot ({} balances)",
                    data.chain.name(),
                    data.balances.len()
                );
                return Ok(());
            }
            Some(data)
        }
        _ => return Err("Usage: voyager-desktop [--live | --snapshot | --check]"),
    };
    let selected = imported.as_ref().map_or(Chain::Ethereum, |d| d.chain);
    gpui_platform::application().run(move |cx: &mut App| {
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        let bounds = Bounds::centered(None, size(px(980.), px(760.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(925.), px(540.))),
                ..Default::default()
            },
            move |window, cx| {
                window.set_window_title("Voyager Wallet");
                cx.new(|cx| Portfolio {
                    selected,
                    imported,
                    hidden: false,
                    live_active,
                    live: LivePortfolio::default(),
                    address_focus: cx.focus_handle(),
                    simulator: FeeSimulator::default(),
                    amount_focus: cx.focus_handle(),
                })
            },
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    });
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(reason) => {
            eprintln!("{reason}");
            ExitCode::FAILURE
        }
    }
}
