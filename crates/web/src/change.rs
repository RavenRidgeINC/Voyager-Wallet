//! The numbers of a page change. Its progress is 0 on the outer page and 1 on the one further in. Places are pixels in
//! the window. Nothing here knows the document.
use crate::motion::mix;

/// Where the band ends, between its ends on the two pages. It is a little ahead of the rest.
pub fn edge(edges: [f64; 2], k: f64) -> f64 {
    mix(edges[0], edges[1], k + 0.52 * k * (1.0 - k))
}

/// How a text looks on its way.
pub struct Text {
    /// 1 is all there, 0 is gone.
    pub seen: f64,
    pub x: f64,
    pub y: f64,
}

/// How one text gives way to the other: the old one goes to the left, then the new one comes from the right. The
/// heading changes first, so there is always something to read. `down` is how far the edge is below its place on the
/// page of this text. Nothing else knows how texts change.
pub fn text(k: f64, inner: bool, heading: bool, down: f64) -> Text {
    let (middle, by) = if heading { (0.33, 12.0) } else { (0.57, 24.0) };
    let (there, side) = if inner {
        ((k - middle) / 0.22, by)
    } else {
        ((middle - k) / 0.21, -by)
    };
    let left = (1.0 - there.clamp(0.0, 1.0)).powi(2);
    // The heading only follows the edge a part of the way.
    let follow = match (heading, down < 0.0) {
        (false, _) => 1.0,
        (true, true) => 0.72,
        (true, false) => 0.38,
    };
    Text {
        seen: 1.0 - left,
        x: side * left,
        y: down * follow,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

/// A planet by its centre.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Globe {
    pub x: f64,
    pub y: f64,
    pub width: f64,
}

impl Globe {
    /// How deep it is in something that is this far from its place.
    fn depth(self, rect: Rect, x: f64, y: f64) -> f64 {
        let (x, y) = (self.x - x, self.y - y);
        let aside = x - x.clamp(rect.left, rect.right);
        let above = y - y.clamp(rect.top, rect.bottom);
        (self.width / 2.0 - aside.hypot(above)).max(0.0)
    }
}

/// The way of the planet between the bands of the two pages.
#[derive(Clone, Copy, Debug)]
pub struct Way {
    ends: [Globe; 2],
    /// Which pages have a planet.
    there: [bool; 2],
    /// How far it swings out to the right, to keep clear of the texts.
    bend: f64,
}

impl Way {
    /// A page without a planet lets it go over the upper right corner of the window.
    pub fn new(globes: [Option<Globe>; 2], window: f64) -> Option<Self> {
        let one = globes[0].or(globes[1])?;
        let width = one.width * 0.38;
        let gone = Globe {
            x: (window.max(one.x) + 48.0).max(window + width / 2.0 + 4.0),
            y: one.y - 70.0,
            width,
        };
        let there = globes.map(|globe| globe.is_some());
        let bend = match (there, window < 681.0) {
            _ if globes[0] == globes[1] => 0.0,
            ([true, true], true) => 28.0,
            ([true, true], false) => 54.0,
            _ => 0.0,
        };
        Some(Self {
            ends: globes.map(|globe| globe.unwrap_or(gone)),
            there,
            bend,
        })
    }

    pub fn at(&self, k: f64) -> Globe {
        let [a, b] = self.ends;
        // Between two places it gets smaller before it comes down.
        let fall = if self.there == [true; 2] { k * k } else { k };
        Globe {
            x: mix(a.x, b.x, k) + self.bend * 4.0 * k * (1.0 - k),
            y: mix(a.y, b.y, fall),
            width: mix(a.width, b.width, k),
        }
    }

    /// Whether it gets no deeper into the brand or a heading than it is on the pages themselves. `brands` and `texts`
    /// are their places on both pages when nothing moves. The brand goes from one to the other.
    pub fn clear(&self, brands: [Rect; 2], texts: &[Vec<Rect>; 2], edges: [f64; 2]) -> bool {
        // Less than a pixel can't be seen.
        let rests = |page: usize, rect: Rect| {
            1.0 + f64::from(u8::from(self.there[page])) * self.ends[page].depth(rect, 0.0, 0.0)
        };
        let brand = brands[0];
        let near = rests(0, brand).max(rests(1, brands[1]));
        (0..=50).map(|step| f64::from(step) / 50.0).all(|k| {
            let globe = self.at(k);
            let free = |page: usize| {
                let to = text(k, page == 1, true, edge(edges, k) - edges[page]);
                let mut texts = texts[page].iter();
                to.seen == 0.0
                    || texts.all(|rect| globe.depth(*rect, to.x, to.y) < rests(page, *rect))
            };
            let down = edge(brands.map(|brand| brand.top), k) - brand.top;
            globe.depth(brand, 0.0, down) < near && free(0) && free(1)
        })
    }
}

/// How much is seen of the drawing on the page further in, while the planet gets from one place to the other.
pub fn blend(k: f64) -> f64 {
    let t = ((k - 0.55) / 0.4).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A phone of 360 px, with an account that has a balance.
    const EDGES: [f64; 2] = [300.0, 168.0];
    const HERO: Globe = Globe {
        x: 339.0,
        y: 13.0,
        width: 197.4,
    };
    const DETAIL: Globe = Globe {
        x: 298.0,
        y: 118.0,
        width: 81.0,
    };

    fn way() -> impl Iterator<Item = f64> {
        (0..=100).map(|step| f64::from(step) / 100.0)
    }

    #[test]
    fn both_ends_are_the_pages_as_they_are() {
        for (k, page) in [(0.0, 0), (1.0, 1)] {
            assert_eq!(edge(EDGES, k), EDGES[page]);
            for heading in [true, false] {
                let here = text(k, page == 1, heading, 0.0);
                assert_eq!((here.seen, here.x.abs(), here.y), (1.0, 0.0, 0.0));
                assert_eq!(text(k, page == 0, heading, -9.0).seen, 0.0);
            }
        }
        let planet = Way::new([Some(HERO), Some(DETAIL)], 360.0).unwrap();
        assert_eq!((planet.at(0.0), planet.at(1.0)), (HERO, DETAIL));
        assert_eq!((blend(0.55), blend(0.95)), (0.0, 1.0));
    }

    #[test]
    fn two_texts_never_share_a_place_and_one_can_be_read() {
        for k in way() {
            let most = [true, false].map(|heading| {
                let seen = [false, true].map(|inner| text(k, inner, heading, 0.0).seen);
                assert!(seen.contains(&0.0), "{k}: {seen:?}");
                seen[0].max(seen[1])
            });
            assert!(most[0].max(most[1]) > 0.75, "{k}: {most:?}");
        }
        let edges: Vec<_> = way().map(|k| edge(EDGES, k)).collect();
        assert!(edges.windows(2).all(|pair| pair[0] > pair[1]));
    }

    #[test]
    fn a_planet_leaves_the_window_over_the_right_corner() {
        for (globe, window) in [(HERO, 360.0), (DETAIL, 360.0), (HERO, 1_600.0)] {
            for (globes, k) in [([Some(globe), None], 1.0), ([None, Some(globe)], 0.0)] {
                let gone = Way::new(globes, window).unwrap().at(k);
                assert!(gone.x - gone.width / 2.0 > window && gone.x >= globe.x + 48.0);
                assert!(gone.y < globe.y && gone.width < globe.width);
            }
        }
        assert!(Way::new([None; 2], 360.0).is_none());
    }

    #[test]
    fn a_planet_that_would_cross_a_text_is_noticed() {
        let rect = |top, right, bottom| Rect {
            left: 18.0,
            top,
            right,
            bottom,
        };
        let planet = Way::new([Some(HERO), Some(DETAIL)], 360.0).unwrap();
        let clear =
            |brand, total, name| planet.clear([brand; 2], &[vec![total], vec![name]], EDGES);
        let (brand, total, name) = (
            rect(15.0, 166.0, 39.0),
            rect(80.0, 140.0, 110.0),
            rect(92.0, 240.0, 120.0),
        );
        assert!(clear(brand, total, name));
        assert!(!clear(brand, total, rect(54.0, 290.0, 74.0)));
        assert!(!clear(brand, rect(120.0, 330.0, 150.0), name));
        // The page itself has the planet behind these, but not that far.
        assert!(clear(rect(15.0, 260.0, 39.0), total, name));
        assert!(!clear(brand, rect(80.0, 330.0, 110.0), name));
        // A planet that stays, with a text that goes up under it.
        let sky = Way::new([Some(HERO), Some(HERO)], 360.0).unwrap();
        assert_eq!(sky.at(0.5), HERO);
        let clear = |total| sky.clear([brand; 2], &[vec![total], vec![]], EDGES);
        assert!(clear(total) && !clear(rect(120.0, 330.0, 150.0)));
        // A brand that comes back into the window may be in the way too.
        let brands = |outer, inner| planet.clear([outer, inner], &[vec![], vec![]], EDGES);
        let above = |right| rect(-200.0, right, -176.0);
        assert!(brands(above(166.0), brand) && !brands(above(330.0), rect(50.0, 330.0, 74.0)));
    }
}
