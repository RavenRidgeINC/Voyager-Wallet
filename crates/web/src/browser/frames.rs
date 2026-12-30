//! What moves right now. Frames are only asked for while something is in here.
use std::rc::Rc;

use super::{document, matches, window};
use crate::motion::Clock;

type Draw = Box<dyn Fn(f64)>;

/// Nothing moves if the person asked for that, and nobody sees it in a hidden tab.
pub fn still() -> bool {
    matches("(prefers-reduced-motion: reduce)") || document().hidden()
}

/// The clock that frames are told, in milliseconds.
pub fn clock() -> f64 {
    window().performance().map_or(0.0, |clock| clock.now())
}

struct Travel {
    clock: Clock,
    last: f64,
    draw: Draw,
    done: Box<dyn FnOnce(bool)>,
}

/// The place of a movement that can turn around. `T` is what it takes to do so.
pub struct Slot<T>(Option<(Rc<T>, Travel)>);

impl<T> Default for Slot<T> {
    fn default() -> Self {
        Self(None)
    }
}

impl<T> Slot<T> {
    pub fn get(&self) -> Option<Rc<T>> {
        self.0.as_ref().map(|(what, _)| what.clone())
    }

    pub fn clock(&self) -> Option<Clock> {
        self.0.as_ref().map(|(_, travel)| travel.clock)
    }

    /// Gets ready where this clock is. `turn` sets it off. `done` learns which end was reached.
    pub fn begin(
        &mut self,
        what: Rc<T>,
        from: Clock,
        draw: impl Fn(f64) + 'static,
        done: impl FnOnce(bool) + 'static,
    ) {
        let travel = Travel {
            clock: from,
            last: clock(),
            draw: Box::new(draw),
            done: Box::new(done),
        };
        self.0 = Some((what, travel));
    }

    /// Heads for one of the two ends, from what is on screen now.
    pub fn turn(&mut self, to: bool, ms: f64) {
        if let Some((_, travel)) = &mut self.0 {
            travel.clock.turn(f64::from(u8::from(to)), ms);
            (travel.draw)(travel.clock.at);
        }
        if still() {
            self.settle();
        }
    }

    /// Straight to the end.
    pub fn settle(&mut self) {
        if let Some((_, travel)) = self.0.take() {
            (travel.draw)(travel.clock.to);
            (travel.done)(travel.clock.to > 0.5);
        }
    }

    /// A finger takes over. Everything stays where it is.
    pub fn stop(&mut self) {
        self.0 = None;
    }

    fn step(&mut self, now: f64) {
        let Some((_, travel)) = &mut self.0 else {
            return;
        };
        let over = travel.clock.step(now - travel.last);
        travel.last = now;
        if over {
            self.settle();
        } else {
            (travel.draw)(travel.clock.at);
        }
    }
}

/// A short movement in one direction. It is told how much of its time is over.
pub struct Short {
    start: f64,
    span: f64,
    draw: Draw,
    done: Box<dyn FnOnce()>,
}

impl Short {
    pub fn new(
        delay: f64,
        span: f64,
        draw: impl Fn(f64) + 'static,
        done: impl FnOnce() + 'static,
    ) -> Self {
        draw(0.0);
        Self {
            start: clock() + delay,
            span,
            draw: Box::new(draw),
            done: Box::new(done),
        }
    }

    pub fn finish(self) {
        (self.draw)(1.0);
        (self.done)();
    }

    /// True once its time is over.
    fn step(&self, now: f64) -> bool {
        let over = now >= self.start + self.span;
        if !over {
            (self.draw)(((now - self.start) / self.span).max(0.0));
        }
        over
    }
}

#[derive(Default)]
pub struct Moves {
    pub page: Slot<super::stage::Stage>,
    /// The line under Accounts and Coins.
    pub line: Slot<()>,
    pub coin: Slot<String>,
    pub sheet: Slot<()>,
    /// A sheet that returns after a finger let go, or the edges of one that heads for another height. It knows how
    /// many pixels it had to go.
    pub pull: Slot<f64>,
    /// Rows, names and planets on the page.
    pub parts: Vec<Short>,
}

impl Moves {
    pub fn any(&self) -> bool {
        self.page.0.is_some()
            || self.line.0.is_some()
            || self.coin.0.is_some()
            || self.sheet.0.is_some()
            || self.pull.0.is_some()
            || !self.parts.is_empty()
    }

    pub fn step(&mut self, now: f64) {
        self.page.step(now);
        self.line.step(now);
        self.coin.step(now);
        self.sheet.step(now);
        self.pull.step(now);
        let parts = std::mem::take(&mut self.parts);
        let (over, on): (Vec<_>, Vec<_>) = parts.into_iter().partition(|part| part.step(now));
        self.parts = on;
        over.into_iter().for_each(Short::finish);
    }

    /// Ends everything, also what lies above the page.
    pub fn finish(&mut self) {
        self.settle();
        self.pull.settle();
        self.sheet.settle();
    }

    /// Ends everything on the page.
    pub fn settle(&mut self) {
        self.page.settle();
        self.line.settle();
        self.coin.settle();
        self.parts.drain(..).for_each(Short::finish);
    }
}
