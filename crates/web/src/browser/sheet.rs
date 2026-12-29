//! How a sheet, dialog or menu comes and goes: it fades at its place, together with the dark behind it. Only the panel
//! for balance files moves instead. On phones a finger can pull all of them down by their handle or heading.
use std::cell::Cell;
use std::rc::Rc;
use web_sys::{Element, HtmlDialogElement, HtmlElement, PointerEvent};

use super::{Ui, closest, matches, out_of_reach, set};
use crate::app::Effect;
use crate::motion::{
    CLOSE, Clock, DIM, FILE_IN, FILE_OUT, PANEL, PULL_AHEAD, PULL_FAR, PULL_REST, RESIZE, RETURN,
    UNCOVER,
};

/// The dialog and how it looks right now.
pub struct Look {
    dialog: HtmlDialogElement,
    pub sheet: HtmlElement,
    scrim: Element,
    /// It moves and is never see-through.
    pub slides: Cell<bool>,
    /// 1 is all there, 0 is gone.
    shown: Cell<f64>,
    /// How many pixels a sheet that fades is pulled down, or one that slides is taller than what it shows.
    off: Cell<f64>,
}

pub struct Drag {
    /// Where the finger would be with the sheet at its place.
    zero: f64,
    last: f64,
    time: f64,
    /// Pixels per millisecond.
    speed: f64,
}

fn phone() -> bool {
    matches("(max-width: 680px)")
}

impl Look {
    pub fn new(dialog: HtmlDialogElement, sheet: HtmlElement, scrim: Element) -> Self {
        Self {
            dialog,
            sheet,
            scrim,
            slides: Cell::default(),
            shown: Cell::default(),
            off: Cell::default(),
        }
    }

    /// The height of what it shows.
    fn own(&self) -> f64 {
        self.sheet.get_bounding_client_rect().height()
    }

    /// The height it has right now.
    pub fn height(&self) -> f64 {
        let off = if self.slides.get() {
            self.off.get()
        } else {
            0.0
        };
        self.own() + off
    }

    /// How many pixels it is below its place.
    fn down(&self) -> f64 {
        if self.slides.get() {
            self.height() * (1.0 - self.shown.get())
        } else {
            self.off.get()
        }
    }

    fn pull(&self, down: f64) {
        if self.slides.get() {
            let shown = 1.0 - down / self.height();
            self.shown.set(shown.clamp(0.0, 1.0));
        } else {
            self.off.set(down);
        }
        self.draw();
    }

    fn draw(&self) {
        let (shown, off) = (self.shown.get(), self.off.get());
        let (mut dark, mut fade, mut place, mut clip) =
            <(String, String, String, String)>::default();
        // At its place it needs no help, and neither does an empty one.
        if (shown, off) != (1.0, 0.0) && self.sheet.has_child_nodes() {
            dark = (DIM * shown).to_string();
            let mut down = off;
            if self.slides.get() {
                let hidden = self.own() - self.height() * shown;
                if phone() {
                    down = hidden;
                } else {
                    // It stays in the middle, and its lower edge uncovers it.
                    down = -off / 2.0;
                    clip = format!("inset(0 0 {hidden}px round 12px)");
                }
            } else {
                fade = shown.to_string();
            }
            place = format!("translateY({down}px)");
        }
        set(&self.scrim, "opacity", &dark);
        set(&self.sheet, "opacity", &fade);
        set(&self.sheet, "transform", &place);
        set(&self.sheet, "clip-path", &clip);
    }

    /// All there, or gone together with everything it showed. A finger may still hold it.
    fn done(&self, open: bool) {
        self.shown.set(f64::from(u8::from(open)));
        if !open {
            self.off.set(0.0);
            self.leave(false);
            self.sheet.set_inner_html("");
        }
        self.draw();
    }

    /// A closed sheet is seen until it is gone. The page behind it is free again meanwhile.
    fn leave(&self, on: bool) {
        let _ = self.dialog.class_list().toggle_with_force("leaving", on);
        out_of_reach(&self.dialog, on);
    }

    fn ms(&self, open: bool) -> f64 {
        match (self.slides.get(), open) {
            (false, true) => PANEL,
            (false, false) => CLOSE,
            _ if !phone() => UNCOVER,
            (true, true) => FILE_IN,
            (true, false) => FILE_OUT,
        }
    }
}

impl Ui {
    /// Opens or closes the sheet from how it looks now.
    pub(super) fn present(&mut self, open: bool) {
        let look = self.look.clone();
        if open {
            look.leave(false);
            if !look.dialog.open() {
                let _ = look.dialog.show_modal();
            }
            if self.moves.pull.get().is_none() {
                self.put_back();
            }
        } else {
            self.drag = None;
            // One that fades does so where it was let go.
            if !look.slides.get() {
                self.moves.pull.stop();
            }
            look.dialog.close();
            look.leave(true);
        }
        if self.moves.sheet.get().is_none() {
            self.set_off(Clock::resting(look.shown.get()));
        }
        self.moves.sheet.turn(open, look.ms(open));
    }

    fn set_off(&mut self, from: Clock) {
        let (look, over) = (self.look.clone(), self.look.clone());
        let draw = move |shown| {
            look.shown.set(shown);
            look.draw();
        };
        let done = move |open| over.done(open);
        self.moves.sheet.begin(Rc::new(()), from, draw, done);
    }

    /// The answer was given, or the page changes. The sheet is gone at once.
    pub(super) fn dismiss(&mut self) {
        self.drag = None;
        self.moves.pull.stop();
        self.moves.sheet.stop();
        if self.look.dialog.open() {
            self.look.dialog.close();
        }
        self.look.done(false);
    }

    /// The panel shows its next step. Its edges go on from the height it had before.
    pub(super) fn fit(&mut self, before: f64) {
        self.look.off.set(before - self.look.own());
        self.look.draw();
        if self.drag.is_none() {
            self.put_back();
        }
    }

    /// A finger on the handle or heading takes over.
    pub(super) fn grab(&mut self, event: &PointerEvent) {
        let on = |selector: &str| closest(event, selector).is_some();
        if !phone() || !on(".grab, .hd") || on("button") || self.drag.is_some() {
            return;
        }
        self.moves.pull.stop();
        if self.look.slides.get() {
            self.moves.sheet.stop();
        }
        let _ = self.look.sheet.set_pointer_capture(event.pointer_id());
        let y = f64::from(event.client_y());
        self.drag = Some(Drag {
            zero: y - self.look.down(),
            last: y,
            time: event.time_stamp(),
            speed: 0.0,
        });
    }

    pub(super) fn pull(&mut self, event: &PointerEvent) {
        let Some(drag) = &mut self.drag else {
            return;
        };
        let (y, time) = (f64::from(event.client_y()), event.time_stamp());
        drag.speed = (y - drag.last) / (time - drag.time).max(1.0);
        (drag.last, drag.time) = (y, time);
        self.look.pull((y - drag.zero).max(0.0));
    }

    /// Lets go. Where the sheet would be a moment later decides whether it closes or returns to its place. Without an
    /// event the finger got lost, for example to another window, and nothing closes.
    pub(super) fn release(&mut self, event: Option<&PointerEvent>) -> Vec<Effect> {
        let Some(drag) = self.drag.take() else {
            return Vec::new();
        };
        let (look, height) = (self.look.clone(), self.look.height());
        let thrown = event.is_some_and(|event| event.time_stamp() - drag.time <= PULL_REST);
        let speed = if thrown { drag.speed } else { 0.0 };
        if look.slides.get() {
            self.set_off(Clock::moving(look.shown.get(), -speed / height));
        }
        if event.is_some() && look.down() + speed * PULL_AHEAD > PULL_FAR * height {
            return self.app.act("close", "");
        }
        if look.slides.get() {
            self.present(true);
        } else {
            self.put_back();
        }
        Vec::new()
    }

    /// What is off its place or height returns to it. A height that was still changing keeps its speed.
    fn put_back(&mut self) {
        let (look, pull) = (self.look.clone(), &mut self.moves.pull);
        let speed = pull.get().zip(pull.clock());
        let speed = speed.map_or(0.0, |(from, clock)| *from * clock.speed);
        pull.stop();
        let off = look.off.get();
        if off == 0.0 {
            return;
        }
        let ms = if look.slides.get() { RESIZE } else { RETURN };
        let draw = move |k| {
            look.off.set(k * off);
            look.draw();
        };
        let mut clock = Clock::moving(1.0, speed / off);
        clock.free = true;
        pull.begin(Rc::new(off), clock, draw, |_| ());
        pull.turn(false, ms);
    }
}
