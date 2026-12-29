use super::*;

const ROUND: Planet = Planet {
    chain: Chain::Ethereum,
    radius: 50.0,
    spin: 1.25,
    known: 1.0,
    dark: false,
    hand: 3,
};

fn draw(chain: Chain, change: impl FnOnce(&mut Planet)) -> Vec<Shape> {
    let mut settings = Planet { chain, ..ROUND };
    change(&mut settings);
    planet(&settings)
}

fn size(shape: &Shape) -> f32 {
    let reach = |[x, y]: &[f32; 2]| x.hypot(*y);
    shape.points.iter().map(reach).fold(0.0, f32::max)
}

#[test]
fn engraved_lines_match_the_draft() {
    let mut checked = 0;
    for line in include_str!("draft.txt").lines().skip(1) {
        let fields: Vec<_> = line.split(' ').collect();
        let shapes = draw(Chain::parse(fields[0]).unwrap(), |planet| {
            planet.known = fields[1].parse().unwrap();
            planet.dark = fields[2] == "true";
        });
        let lines: Vec<_> = shapes.iter().filter(|shape| shape.width == 0.0).collect();
        assert_eq!(lines.len(), fields[3].parse().unwrap(), "{line}");
        let points = &lines[fields[4].parse::<usize>().unwrap()].points;
        for (quarter, expected) in fields[5..].iter().enumerate() {
            let (x, y) = expected.split_once(',').unwrap();
            let point = points[quarter * (points.len() - 1) / 4];
            assert!(
                (point[0] - x.parse::<f32>().unwrap()).abs() < 0.002,
                "{line}"
            );
            assert!(
                (point[1] - y.parse::<f32>().unwrap()).abs() < 0.002,
                "{line}"
            );
        }
        checked += 1;
    }
    assert_eq!(checked, 24);
}

#[test]
fn every_input_gives_finite_shapes_within_reach() {
    let odd = [
        0.0,
        -0.0,
        0.5,
        1.0,
        -1.0,
        0.005,
        60.0,
        1e9,
        f32::MIN_POSITIVE,
        f32::MAX,
        f32::MIN,
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
    ];
    let check = |settings: Planet| {
        let radius = if settings.radius.is_finite() {
            settings.radius.clamp(1.0, 400.0)
        } else {
            1.0
        };
        let shapes = planet(&settings);
        assert!(!shapes.is_empty());
        for shape in shapes {
            assert!(shape.width.is_finite() && shape.width >= 0.0);
            assert!((0.0..=1.0).contains(&shape.alpha), "{settings:?}");
            assert!(shape.points.len() >= 2);
            assert!(shape.width > 0.0 || shape.closed);
            assert!(size(&shape) <= radius * 1.3, "{settings:?}");
            assert!(shape.points.iter().flatten().all(|value| value.is_finite()));
        }
    };
    for chain in Chain::ALL {
        for value in odd {
            for dark in [false, true] {
                let base = Planet {
                    chain,
                    dark,
                    ..ROUND
                };
                check(Planet {
                    radius: value,
                    ..base
                });
                check(Planet {
                    spin: value,
                    ..base
                });
                check(Planet {
                    known: value,
                    ..base
                });
                check(Planet {
                    hand: u32::MAX,
                    known: 0.4,
                    ..base
                });
            }
        }
    }
}

#[test]
fn curves_stay_close_to_the_true_circle_without_wasting_points() {
    for (radius, most) in [(1.0, 20), (25.0, 55), (60.0, 80), (400.0, 210)] {
        let shapes = draw(Chain::Solana, |planet| planet.radius = radius);
        let circle = shapes
            .iter()
            .find(|shape| shape.width > 0.0 && shape.closed)
            .unwrap();
        assert!(circle.points.len() <= most, "{}", circle.points.len());
        let points = circle
            .points
            .iter()
            .zip(circle.points.iter().cycle().skip(1));
        for (a, b) in points {
            assert!((a[0].hypot(a[1]) - radius).abs() < radius * 1e-4);
            let middle = ((a[0] + b[0]) / 2.0).hypot((a[1] + b[1]) / 2.0);
            assert!(radius - middle < 0.06);
        }
    }
}

#[test]
fn an_unknown_planet_is_only_a_sketch_that_changes_with_the_hand() {
    for chain in Chain::ALL {
        let sketch = draw(chain, |planet| planet.known = 0.0);
        assert!(sketch.iter().all(|line| line.width > 0.0 && !line.closed));
        assert_eq!(sketch.len(), 12);
        assert_eq!(sketch, draw(chain, |planet| planet.known = 0.0));
        assert_eq!(
            sketch,
            draw(chain, |planet| (planet.known, planet.spin) = (0.0, 9.0))
        );
        assert_ne!(
            sketch,
            draw(chain, |planet| (planet.known, planet.hand) = (0.0, 4))
        );
    }
}

#[test]
fn a_full_turn_looks_the_same() {
    for chain in Chain::ALL {
        let (now, later) = (
            draw(chain, |_| ()),
            draw(chain, |planet| planet.spin += TAU),
        );
        assert_ne!(now, draw(chain, |planet| planet.spin += 1.0));
        assert_eq!(now.len(), later.len());
        for (a, b) in now.iter().zip(&later) {
            for (a, b) in a.points.iter().flatten().zip(b.points.iter().flatten()) {
                assert!((a - b).abs() < 0.01);
            }
        }
    }
}
