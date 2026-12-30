//! How things move: the clock of everything that can turn around, the curves, and all durations in milliseconds.

/// An account opens, and every other way from page to page. What moves then is in `change`.
pub const OPEN: f64 = 420.0;
pub const PAGE: f64 = 400.0;
/// A page starts with this speed, in ways per duration, so that a tap shows at once.
pub const START: f64 = 1.65;
/// The line under Accounts and Coins.
pub const LINE: f64 = 420.0;
pub const COIN: f64 = 320.0;
/// A sheet, dialog or menu comes and goes.
pub const PANEL: f64 = 180.0;
pub const CLOSE: f64 = 160.0;
/// Only the panel for balance files moves. It comes from the bottom edge of phones, and is uncovered on wide screens.
pub const FILE_IN: f64 = 340.0;
pub const FILE_OUT: f64 = 280.0;
pub const UNCOVER: f64 = 280.0;
/// Its edges, when the next step is taller or shorter.
pub const RESIZE: f64 = 280.0;
/// How dark it gets behind them.
pub const DIM: f64 = 0.42;
/// A sheet that a finger pulled down returns to its place. It closes instead if it would be further down than this
/// share of its height `PULL_AHEAD` later. A finger that rested for `PULL_REST` throws nothing.
pub const RETURN: f64 = 220.0;
pub const PULL_AHEAD: f64 = 200.0;
pub const PULL_FAR: f64 = 0.42;
pub const PULL_REST: f64 = 90.0;
/// A row that leaves, and the rows that make or fill its place.
pub const LEAVE: f64 = 220.0;
pub const LEAVE_BY: f64 = 16.0;
pub const GAP: f64 = 360.0;
pub const GAP_BY: f64 = 12.0;
pub const MARK: f64 = 1_300.0;
/// The name of another account on the same page.
pub const NAME: f64 = 280.0;
pub const NAME_BY: f64 = 12.0;
/// How long "Address copied" can be read, and everything longer.
pub const COPIED: f64 = 1_500.0;
pub const TOLD: f64 = 4_000.0;
/// The browser says when it has gone back a step. Nobody waits longer than this for it. Other pages wait in turns of
/// `TURN`.
pub const STEP: f64 = 3_000.0;
pub const TURN: f64 = 10.0;
/// A check stays quiet for this long. Then the sketch is drawn again every `PASS`.
pub const WAIT: f64 = 300.0;
pub const PASS: f64 = 260.0;
pub const ENGRAVE: f64 = 520.0;

/// The progress of one movement between 0 and 1. It can turn around anywhere without a jump in place or speed.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Clock {
    pub at: f64,
    /// Per millisecond.
    pub speed: f64,
    from: f64,
    push: f64,
    pub to: f64,
    time: f64,
    span: f64,
    /// It may go past its ends. A height that turns around while it changes has to, or it would stop on the way.
    pub free: bool,
}

impl Clock {
    pub fn resting(at: f64) -> Self {
        Self {
            at,
            to: at,
            ..Self::default()
        }
    }

    /// Already on its way, for example with the speed of a finger.
    pub fn moving(at: f64, speed: f64) -> Self {
        Self {
            speed,
            ..Self::resting(at)
        }
    }

    /// Heads for another end, from where it is and as fast as it moves now.
    pub fn turn(&mut self, to: f64, nominal: f64) {
        self.from = self.at;
        self.push = self.speed;
        self.to = to;
        self.time = 0.0;
        // Nothing to do if it already rests there.
        let resting = to == self.at && self.push == 0.0;
        self.span = if resting {
            0.0
        } else {
            nominal * (0.6 + 0.4 * (to - self.at).abs())
        };
    }

    /// How long it still takes.
    pub fn left(&self) -> f64 {
        self.span - self.time
    }

    /// Moves on. True at the end.
    pub fn step(&mut self, ms: f64) -> bool {
        self.time += ms.max(0.0);
        if self.time >= self.span {
            *self = Self::resting(self.to);
            return true;
        }
        let u = self.time / self.span;
        let (way, rest) = (self.to - self.from, 1.0 - u);
        let at = self.from + way * smooth(u) + self.push * self.span * u * rest * rest;
        self.at = if self.free { at } else { at.clamp(0.0, 1.0) };
        self.speed = 6.0 * way * u * rest / self.span + self.push * rest * (1.0 - 3.0 * u);
        false
    }
}

fn smooth(t: f64) -> f64 {
    t * t * (3.0 - 2.0 * t)
}

pub fn mix(a: f64, b: f64, at: f64) -> f64 {
    a + (b - a) * at
}

/// Slow at both ends, like `ease-in-out` in CSS.
pub fn ease(t: f64) -> f64 {
    bezier([0.42, 0.0, 0.58, 1.0], t)
}

/// Quick at first, for a name that arrives.
pub fn arrive(t: f64) -> f64 {
    bezier([0.22, 1.0, 0.36, 1.0], t)
}

/// `cubic-bezier()` of CSS.
fn bezier([x1, y1, x2, y2]: [f64; 4], t: f64) -> f64 {
    let curve = |a: f64, b: f64, s: f64| {
        let rest = 1.0 - s;
        3.0 * a * s * rest * rest + 3.0 * b * s * s * rest + s * s * s
    };
    let (mut low, mut high) = (0.0, 1.0);
    for _ in 0..30 {
        let middle = (low + high) / 2.0;
        if curve(x1, x2, middle) < t {
            low = middle;
        } else {
            high = middle;
        }
    }
    curve(y1, y2, high)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs in steps of `ms` until the end and returns every place on the way.
    fn run(clock: &mut Clock, ms: f64) -> Vec<f64> {
        let mut places = vec![clock.at];
        loop {
            let over = clock.step(ms);
            places.push(clock.at);
            if over {
                return places;
            }
            assert!(places.len() < 1_000);
        }
    }

    #[test]
    fn a_whole_way_takes_its_time_and_eases() {
        let mut clock = Clock::resting(0.0);
        clock.turn(1.0, OPEN);
        let places = run(&mut clock, 1.0);
        assert_eq!(places.len(), OPEN as usize + 1);
        assert!((places[210] - 0.5).abs() < 1e-9 && places.is_sorted());
        assert_eq!(clock, Clock::resting(1.0));
    }

    #[test]
    fn turning_around_never_jumps() {
        // Every quarter, twice, and ten times in a row.
        let turns = [vec![120], vec![240], vec![360], vec![240, 90], vec![37; 10]];
        for (turns, speed) in turns.iter().flat_map(|t| [(t, 0.0), (t, START / OPEN)]) {
            let mut clock = Clock::moving(0.0, speed);
            let (mut to, mut places) = (1.0, vec![0.0]);
            clock.turn(to, OPEN);
            for wait in turns {
                for _ in 0..*wait {
                    clock.step(1.0);
                    places.push(clock.at);
                }
                to = 1.0 - to;
                clock.turn(to, if to == 1.0 { OPEN } else { PAGE });
            }
            places.extend(&run(&mut clock, 1.0)[1..]);
            let speeds: Vec<_> = places.windows(2).map(|pair| pair[1] - pair[0]).collect();
            for (at, pair) in speeds.windows(2).enumerate() {
                assert!(
                    (pair[1] - pair[0]).abs() < 1.2e-4,
                    "{turns:?} at {at}: {pair:?}"
                );
            }
            assert_eq!(places.last(), Some(&to));
            assert!(places.iter().all(|place| (0.0..=1.0).contains(place)));
        }
    }

    #[test]
    fn a_throw_goes_on_with_the_speed_of_the_finger() {
        for speed in [-0.004, 0.0, 0.002] {
            let mut clock = Clock::moving(0.5, speed);
            clock.turn(0.0, FILE_OUT);
            clock.step(0.1);
            assert!((clock.at - 0.5 - 0.1 * speed).abs() < 1e-5, "{speed}");
            assert_eq!(run(&mut clock, 1.0).last(), Some(&0.0));
        }
    }

    #[test]
    fn a_free_one_goes_past_its_start_and_comes_back() {
        for speed in [0.004, 0.012] {
            let mut clock = Clock::moving(1.0, speed);
            clock.free = true;
            clock.turn(0.0, 280.0);
            let (mut most, mut before) = (1.0_f64, clock);
            while !clock.step(1.0) {
                assert!((clock.speed - before.speed).abs() < 0.001);
                assert!(clock.at != before.at, "it stops at {}", clock.at);
                (most, before) = (most.max(clock.at), clock);
            }
            assert!(most > 1.05 && clock.at == 0.0);
        }
    }

    #[test]
    fn curves_are_those_of_css() {
        for (t, slow, quick) in [
            (0.0, 0.0, 0.0),
            (0.25, 0.129_16, 0.764_86),
            (0.5, 0.5, 0.961_38),
            (1.0, 1.0, 1.0),
        ] {
            assert!((ease(t) - slow).abs() < 1e-3, "{t}: {}", ease(t));
            assert!((arrive(t) - quick).abs() < 1e-3, "{t}: {}", arrive(t));
        }
        assert_eq!(mix(2.0, 4.0, 0.5), 3.0);
    }
}
