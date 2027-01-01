//! Planets drawn as engraved globes, or as a pencil sketch while a balance is unknown.
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use voyager_core::Chain;

/// A filled area when `width` is zero, otherwise a stroked line with flat ends.
/// Points are relative to the centre, y points down.
#[derive(Clone, Debug, PartialEq)]
pub struct Shape {
    pub alpha: f32,
    pub width: f32,
    pub closed: bool,
    pub points: Vec<[f32; 2]>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Planet {
    pub chain: Chain,
    pub radius: f32,
    /// Rotation in radians.
    pub spin: f32,
    /// 0 is a pencil sketch, 1 is a finished engraving.
    pub known: f32,
    /// Light lines on a dark page.
    pub dark: bool,
    /// Changes while Voyager waits for an answer, so the pencil lines are redrawn.
    pub hand: u32,
}

/// How a planet is built. `tilt` leans the pole towards you and `roll` leans it sideways.
struct World {
    tilt: f32,
    roll: f32,
}

fn world(chain: Chain) -> World {
    let (tilt, roll) = match chain {
        Chain::Ethereum => (0.3, -0.46),
        Chain::Base => (0.36, 0.4),
        Chain::Bitcoin => (0.24, -0.2),
        Chain::Solana => (0.4, 0.72),
        Chain::Near => (0.28, 0.14),
        Chain::Monero => (0.32, -0.9),
        Chain::Arbitrum => (0.16, 0.8),
        Chain::Optimism => (0.34, -0.4),
        Chain::Polygon => (0.52, 1.42),
    };
    World { tilt, roll }
}

/// Craters on Monero: longitude, latitude and size.
const PITS: [[f32; 3]; 8] = [
    [0.3, 0.4, 0.3],
    [1.5, -0.3, 0.42],
    [2.6, 0.6, 0.26],
    [3.5, -0.1, 0.36],
    [4.6, 0.35, 0.4],
    [5.5, -0.55, 0.3],
    [0.9, -0.9, 0.28],
    [3.0, -0.8, 0.24],
];

/// Squared distance on the globe, close enough for small features.
fn distance(l: f32, p: f32, l0: f32, p0: f32) -> f32 {
    2.0 * (1.0 - (l - l0).cos()) * p.cos().powi(2) + (p - p0).powi(2)
}

/// How dark the surface is at this longitude and latitude, from 0 to 1.
fn surface(chain: Chain, l: f32, p: f32) -> f32 {
    let wave = |angle: f32| 0.5 + 0.5 * angle.sin();
    match chain {
        Chain::Ethereum => wave(2.0 * l + 3.4 * (p * 1.6).sin() + 1.2 * (l + 2.0 * p).sin()),
        Chain::Base => wave(6.0 * p + 1.1 * (2.0 * l).sin() + 0.5 * (3.0 * l + 2.0 * p).sin()),
        Chain::Bitcoin => match distance(l, p, 0.7, -0.3) {
            spot if spot < 0.07 => 0.1,
            spot if spot < 0.16 => 1.0,
            _ => wave(10.0 * p + 0.5 * (3.0 * l).sin()),
        },
        Chain::Solana => wave(3.0 * l + 5.0 * p),
        Chain::Near if p.abs() > 1.05 => 0.05,
        Chain::Near => {
            let land = (2.0 * l + p).sin() * 0.5
                + (3.0 * l - 2.0 * p + 1.0).sin() * 0.4
                + (4.0 * p).cos() * 0.2;
            (0.5 + 1.5 * land).clamp(0.0, 1.0)
        }
        Chain::Monero => PITS
            .iter()
            .find_map(|&[l0, p0, size]| {
                let (spot, edge) = (distance(l, p, l0, p0), size * size);
                (spot < edge).then_some(if spot > edge * 0.55 { 1.0 } else { 0.0 })
            })
            .unwrap_or(0.55),
        Chain::Arbitrum => wave(6.0 * l + 2.0 * p + FRAC_PI_2),
        Chain::Optimism => wave(7.0 * p + 3.0 * l.sin()),
        Chain::Polygon => 0.5 + 0.5 * (5.0 * l).cos() * (6.0 * p).cos(),
    }
}

/// Shapes in painting order, with nothing behind them. The planet has the given radius. Pencil lines reach 1.3 times as far.
pub fn planet(planet: &Planet) -> Vec<Shape> {
    let finite = |value: f32| if value.is_finite() { value } else { 0.0 };
    let world = world(planet.chain);
    let (sin, cos) = world.roll.sin_cos();
    let mut plate = Plate {
        radius: finite(planet.radius).clamp(1.0, 400.0),
        sin,
        cos,
        shapes: Vec::with_capacity(64),
    };
    let known = finite(planet.known).clamp(0.0, 1.0);
    // Every surface repeats after one turn, so large angles lose no precision below.
    let spin = finite(planet.spin) % TAU;
    if known > 0.01 {
        plate.engrave(planet.chain, &world, spin, known, planet.dark);
        if plate.radius > 44.0 && known > 0.98 {
            plate.deepen(&world, planet.dark);
        }
        let width = (plate.radius * 0.02).max(1.0);
        plate.oval([0.0, 0.0], [plate.radius; 2], None, width, known);
    }
    if known < 0.99 {
        plate.sketch(((1.0 - known) * 2.5).min(1.0), planet.hand);
    }
    plate.shapes
}

/// The direction of a point on the globe, seen from the front.
struct Globe {
    tilt: (f32, f32),
    light: (f32, f32),
}

impl Globe {
    fn new(world: &World, plate: &Plate) -> Self {
        Self {
            tilt: world.tilt.sin_cos(),
            // The light stays at the top left however the planet leans.
            light: (
                -0.55 * plate.cos - 0.6 * plate.sin,
                0.55 * plate.sin - 0.6 * plate.cos,
            ),
        }
    }

    /// Position on the disc, depth towards you, and how much light falls on it.
    fn at(&self, (sin_l, cos_l): (f32, f32), (sin_p, cos_p): (f32, f32)) -> ([f32; 2], f32, f32) {
        let (sin_t, cos_t) = self.tilt;
        let x = cos_p * sin_l;
        let y = cos_p * cos_l * sin_t - sin_p * cos_t;
        let z = sin_p * sin_t + cos_p * cos_l * cos_t;
        let lit = (x * self.light.0 + y * self.light.1 + z.max(0.0) * 0.6).clamp(0.0, 1.0);
        ([x, y], z, lit)
    }
}

/// Collects shapes in the planet's own upright frame and leans them into place.
struct Plate {
    radius: f32,
    sin: f32,
    cos: f32,
    shapes: Vec<Shape>,
}

impl Plate {
    fn lean(&self, [x, y]: [f32; 2]) -> [f32; 2] {
        [x * self.cos - y * self.sin, x * self.sin + y * self.cos]
    }

    fn push(&mut self, alpha: f32, width: f32, closed: bool, points: Vec<[f32; 2]>) {
        self.shapes.push(Shape {
            alpha,
            width,
            closed,
            points,
        });
    }

    /// An ellipse, or the part of it between two angles. Straight pieces stay within a tenth of a pixel at double density.
    fn curve(&self, center: [f32; 2], size: [f32; 2], part: Option<[f32; 2]>) -> Vec<[f32; 2]> {
        let [start, end] = part.unwrap_or([0.0, TAU]);
        let step = 2.0 * (0.1 / size[0].max(size[1])).sqrt().min(0.5);
        let steps = ((end - start) / step).ceil().max(1.0);
        let (step_sin, step_cos) = ((end - start) / steps).sin_cos();
        let (mut sin, mut cos) = start.sin_cos();
        // A closed curve joins its last point to the first by itself.
        let count = steps as usize + usize::from(part.is_some());
        let mut points = Vec::with_capacity(count);
        for _ in 0..count {
            points.push(self.lean([center[0] + size[0] * cos, center[1] + size[1] * sin]));
            (sin, cos) = (
                sin * step_cos + cos * step_sin,
                cos * step_cos - sin * step_sin,
            );
        }
        points
    }

    fn oval(
        &mut self,
        center: [f32; 2],
        size: [f32; 2],
        part: Option<[f32; 2]>,
        width: f32,
        alpha: f32,
    ) {
        let points = self.curve(center, size, part);
        self.push(alpha, width, part.is_none(), points);
    }

    /// Lines along the parallels that swell where the planet is dark.
    fn engrave(&mut self, chain: Chain, world: &World, spin: f32, known: f32, dark: bool) {
        let radius = self.radius;
        let globe = Globe::new(world, self);
        let (sin_t, cos_t) = globe.tilt;
        let lines = (radius / 1.75).clamp(13.0, 44.0).round();
        let steps = match radius {
            r if r < 44.0 => 18.0,
            r if r < 100.0 => 30.0,
            _ => 46.0,
        };
        let half = radius / lines * 0.96;
        for line in 0..lines as usize {
            // Engraved from the top down, each line from the left.
            let line = line as f32;
            let cut = (known * (lines + 8.0) - (lines - 1.0 - line)).clamp(0.0, 8.0) / 8.0;
            let sin_p = -1.0 + (2.0 * line + 1.0) / lines;
            let (cos_p, p) = ((1.0 - sin_p * sin_p).sqrt(), sin_p.asin());
            let edge = -(sin_p * sin_t) / (cos_p * cos_t);
            if cut == 0.0 || edge >= 1.0 {
                continue;
            }
            let reach = if edge <= -1.0 { PI } else { edge.acos() };
            let count = (steps * cut).ceil() as usize + 1;
            let mut points = vec![[0.0; 2]; 2 * count];
            for index in 0..count {
                let l = -reach + 2.0 * reach * index as f32 / steps;
                let ([x, y], z, lit) = globe.at(l.sin_cos(), (sin_p, cos_p));
                let shade = if dark {
                    0.12 + 0.95 * lit
                } else {
                    1.02 - 0.9 * lit
                };
                let tone = 0.06 + 0.6 * shade + 0.55 * (surface(chain, l + spin, p) - 0.4);
                let depth = 0.25 + 0.75 * z.max(0.0).sqrt();
                let swell = half * tone.clamp(0.07, 1.0) * depth;
                points[index] = self.lean([x * radius, y * radius - swell]);
                points[2 * count - 1 - index] = self.lean([x * radius, y * radius + swell]);
            }
            self.push(1.0, 0.0, true, points);
        }
    }

    /// A second set of lines across the darkest part, the way an engraver deepens a shadow.
    fn deepen(&mut self, world: &World, dark: bool) {
        const STEPS: usize = 27;
        let radius = self.radius;
        let globe = Globe::new(world, self);
        let latitudes: [_; STEPS] =
            std::array::from_fn(|index| (index as f32 * 2.9 / 26.0 - 1.45).sin_cos());
        let mut run = Vec::with_capacity(STEPS);
        for meridian in -15_i8..=15 {
            let longitude = (f32::from(meridian) * 0.1).sin_cos();
            for (index, latitude) in latitudes.into_iter().enumerate() {
                let ([x, y], z, lit) = globe.at(longitude, latitude);
                let deep = if dark { lit > 0.8 } else { 1.0 - lit > 0.86 };
                let shown = z > 0.04 && deep;
                if shown {
                    run.push(self.lean([x * radius, y * radius]));
                }
                if !shown || index == STEPS - 1 {
                    if run.len() > 1 {
                        self.push(1.0, (radius * 0.009).max(0.7), false, run.clone());
                    }
                    run.clear();
                }
            }
        }
    }

    /// What Voyager does not know yet is a loose pencil sketch.
    fn sketch(&mut self, alpha: f32, hand: u32) {
        let radius = self.radius;
        // A different but repeatable wobble for every line and every redraw.
        let wobble = |line: u32| {
            let value = ((f64::from(line) + 1.0 + f64::from(hand) * 13.7) * 127.1).sin();
            let value = value * 43_758.545_3;
            (value - value.floor() - 0.5) as f32
        };
        let thin = (radius * 0.012).max(0.7);
        for [from, to] in [
            [
                [-radius * 1.22, radius * 0.03 * wobble(40)],
                [radius * 1.2, radius * 0.04 * wobble(41)],
            ],
            [
                [radius * 0.03 * wobble(42), -radius * 1.26],
                [radius * 0.04 * wobble(43), radius * 1.22],
            ],
        ] {
            let points = vec![self.lean(from), self.lean(to)];
            self.push(alpha * 0.5, thin, false, points);
        }
        for line in 0..7_u8 {
            let along = f32::from(line);
            let (sin, cos) = ((0.3 + along * 0.1) * 1.3).sin_cos();
            let (x, y) = (radius * cos * 0.93, radius * sin * 0.93);
            let length = radius * (0.3 + 0.1 * wobble(50 + u32::from(line)) - 0.03 * along);
            let points = vec![
                self.lean([x, y]),
                self.lean([x - length, y + length * 0.16]),
            ];
            self.push(alpha * 0.5, thin, false, points);
        }
        for pass in 0..3 {
            let line = pass * 7;
            let center = [
                wobble(line) * radius * 0.06,
                wobble(line + 1) * radius * 0.06,
            ];
            let size = [
                radius * (1.0 + wobble(line + 2) * 0.07),
                radius * (1.0 + wobble(line + 3) * 0.07),
            ];
            let start = wobble(line + 4) * 6.0;
            let sweep = TAU * (0.8 + 0.19 * (wobble(line + 5) + 0.5));
            let width = radius * if pass == 1 { 0.028 } else { 0.017 };
            let part = Some([start, start + sweep]);
            self.oval(center, size, part, width.max(1.0), alpha * 0.95);
        }
    }
}

#[cfg(test)]
mod tests;
