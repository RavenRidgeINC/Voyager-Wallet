//! One page gives way to another. The new page is the real one from the start. The old one stays in front of it as a
//! picture that nobody can reach, until the change is over. Everything is measured once, before the first frame.
use std::rc::Rc;
use wasm_bindgen::JsCast;
use web_sys::{CanvasRenderingContext2d, Element, HtmlCanvasElement, HtmlElement, Node};

use super::{Ui, all, document, element, find, out_of_reach, plain, set, window};
use crate::change::{self, Globe, Rect, Text, Way, blend};
use crate::motion::{Clock, OPEN, PAGE, START};
use crate::pages::CUTS;
use crate::route::Route;

/// What moves of one page.
struct Side {
    header: Element,
    bar: Element,
    lead: Option<Element>,
    body: Element,
    /// The big planet with its orbits.
    sky: Option<Element>,
    /// Where its band ends when nothing moves.
    edge: f64,
}

/// The planet on its way, in the band. It has the drawings of both pages in one size.
struct Planet {
    way: Way,
    layer: HtmlElement,
    drawings: Vec<HtmlCanvasElement>,
}

/// What becomes of the planets.
enum Lamp {
    Moves(Planet),
    /// There is no room to pass the texts, so every planet comes and goes with its heading, both at their place.
    Stays,
    /// Both pages have the same one at the same place, or none.
    Rests,
}

pub struct Stage {
    /// The outer page and the one further in.
    routes: [Route; 2],
    sides: [Side; 2],
    /// Which of them is the new one.
    live: usize,
    view: Element,
    old: Element,
    /// The band, as far down as it is right now. The pages in front of it are see-through meanwhile.
    track: HtmlElement,
    lamp: Lamp,
    /// Where the bar with the brand ends on each page. It is higher up on a page that was scrolled.
    bars: [f64; 2],
    /// How far down the new page was scrolled when it was measured.
    scroll: f64,
}

pub fn scroll() -> f64 {
    window().scroll_y().unwrap_or(0.0)
}

fn rect(element: &Element) -> Rect {
    let rect = element.get_bounding_client_rect();
    Rect {
        left: rect.left(),
        top: rect.top(),
        right: rect.right(),
        bottom: rect.bottom(),
    }
}

/// The places of all texts and buttons in here.
fn texts(node: &Node, places: &mut Vec<Rect>) {
    let children = node.child_nodes();
    for child in (0..children.length()).filter_map(|at| children.item(at)) {
        if let Some(button) = child
            .dyn_ref::<Element>()
            .filter(|e| e.tag_name() == "BUTTON")
        {
            places.push(rect(button));
        } else if child.node_type() != Node::TEXT_NODE {
            texts(&child, places);
        } else if let Ok(range) = document().create_range()
            && range.select_node_contents(&child).is_ok()
            && let Some(lines) = range.get_client_rects()
        {
            let lines = (0..lines.length()).filter_map(|at| lines.item(at));
            places.extend(lines.map(|line| Rect {
                left: line.left(),
                top: line.top(),
                right: line.right(),
                bottom: line.bottom(),
            }));
        }
    }
}

/// The canvas of the planet in this band, the share of it that the globe takes, and where the globe is.
fn globe(header: &Element) -> Option<(HtmlCanvasElement, f64, Globe)> {
    let canvas: HtmlCanvasElement = find(header, ".hero, .detail")?.dyn_into().ok()?;
    let share = match (
        canvas.class_name().as_str(),
        canvas.has_attribute("data-sketch"),
    ) {
        ("hero", _) => 0.94,
        (_, true) => 0.74,
        (_, false) => 0.92,
    };
    let place = canvas.get_bounding_client_rect();
    let globe = Globe {
        x: place.left() + place.width() / 2.0,
        y: place.top() + place.height() / 2.0,
        width: place.width() * share,
    };
    Some((canvas, share, globe))
}

fn show(text: &Element, Text { seen, x, y }: Text) {
    set(text, "opacity", &seen.to_string());
    set(text, "transform", &format!("translate({x}px,{y}px)"));
}

impl Side {
    fn new(view: &Element) -> Option<Self> {
        let header = find(view, "header")?;
        Some(Self {
            bar: find(&header, ".bar")?,
            lead: find(&header, ".lead"),
            body: find(view, ".in")?,
            sky: find(&header, ".sky"),
            edge: rect(&header).bottom,
            header,
        })
    }
}

impl Lamp {
    fn new(sides: &[Side; 2], old: usize, track: &Element, brands: [Rect; 2]) -> Self {
        let globes = [0, 1].map(|page| globe(&sides[page].header));
        let places = [0, 1].map(|page| globes[page].as_ref().map(|(_, _, globe)| *globe));
        let Some(way) = Way::new(places, f64::from(track.client_width())) else {
            return Self::Rests;
        };
        let headings = [0, 1].map(|page| {
            let mut places = Vec::new();
            if let Some(lead) = &sides[page].lead {
                texts(lead, &mut places);
            }
            places
        });
        if !way.clear(brands, &headings, [sides[0].edge, sides[1].edge]) {
            return Self::Stays;
        }
        if places[0] == places[1] {
            if let Some(sky) = &sides[old].sky {
                set(sky, "visibility", "hidden");
            }
            return Self::Rests;
        }
        Planet::new(
            way,
            globes.map(|globe| globe.map(|(canvas, share, _)| (canvas, share))),
        )
        .map_or(Self::Stays, |planet| {
            let _ = track.prepend_with_node_1(&planet.layer);
            Self::Moves(planet)
        })
    }
}

impl Planet {
    fn new(way: Way, canvases: [Option<(HtmlCanvasElement, f64)>; 2]) -> Option<Self> {
        let layer = element("globe", "")?;
        let mut drawings: Vec<HtmlCanvasElement> = Vec::new();
        let mut skies = 0;
        for (canvas, share) in canvases.iter().flatten() {
            set(canvas, "visibility", "hidden");
            // Both have the big one, so one drawing is enough.
            skies += usize::from(canvas.class_name() == "hero");
            if skies == 2 {
                continue;
            }
            let copy: HtmlCanvasElement =
                document().create_element("canvas").ok()?.dyn_into().ok()?;
            copy.set_width(canvas.width());
            copy.set_height(canvas.height());
            let context = copy.get_context("2d").ok()??;
            let context: CanvasRenderingContext2d = context.dyn_into().ok()?;
            context
                .draw_image_with_html_canvas_element(canvas, 0.0, 0.0)
                .ok()?;
            set(&copy, "transform", &format!("scale({})", 1.0 / share));
            let _ = layer.append_child(&copy);
            drawings.push(copy);
        }
        Some(Self {
            way,
            layer,
            drawings,
        })
    }

    fn draw(&self, k: f64, edge: f64) {
        let Globe { x, y, width } = self.way.at(k);
        let (x, y) = (x - SIZE / 2.0, y - edge - SIZE / 2.0);
        let scale = width / SIZE;
        let place = format!("translate({x}px,{y}px) scale({scale})");
        set(&self.layer, "transform", &place);
        if let [outer, inner] = &self.drawings[..] {
            let blend = blend(k);
            set(outer, "opacity", &(1.0 - blend).to_string());
            set(inner, "opacity", &blend.to_string());
        }
    }
}

/// The size of `.globe` in the style sheet.
const SIZE: f64 = 340.0;

impl Stage {
    fn edges(&self) -> [f64; 2] {
        [self.sides[0].edge, self.sides[1].edge]
    }

    /// How the heading or the rest of a page looks on its way.
    fn text(&self, page: usize, heading: bool, k: f64) -> Text {
        let down = change::edge(self.edges(), k) - self.sides[page].edge;
        let text = change::text(k, page == 1, heading, down);
        if heading && matches!(self.lamp, Lamp::Stays) {
            return Text {
                x: 0.0,
                y: 0.0,
                ..text
            };
        }
        text
    }

    fn draw(&self, k: f64) {
        let edge = change::edge(self.edges(), k);
        set(&self.track, "transform", &format!("translateY({edge}px)"));
        for (page, side) in self.sides.iter().enumerate() {
            // Below its own band too, where a heading may come from.
            let cut = side.edge - edge;
            set(&side.header, "clip-path", &format!("inset(0 0 {cut}px)"));
            // Only the brand of the new page is seen, on its way from where the old one was.
            let bar = change::edge(self.bars, k) - self.bars[page];
            set(&side.bar, "transform", &format!("translateY({bar}px)"));
            show(&side.body, self.text(page, false, k));
            if let Some(lead) = &side.lead {
                let text = self.text(page, true, k);
                // Nothing passes in front of the brand.
                let cut = (bar - text.y).max(0.0);
                set(lead, "clip-path", &format!("inset({cut}px 0 0)"));
                show(lead, text);
            }
            match (&side.sky, &self.lamp) {
                (Some(sky), Lamp::Stays) => {
                    set(sky, "opacity", &self.text(page, true, k).seen.to_string());
                }
                (Some(sky), Lamp::Moves(_)) => {
                    // The orbits go early and come late.
                    let far = if page == 1 { 1.0 - k } else { k };
                    let seen = (1.0 - 4.0 * far).max(0.0);
                    if let Some(orbits) = find(sky, "svg") {
                        set(&orbits, "opacity", &format!("calc(var(--alpha)*{seen})"));
                    }
                }
                _ => {}
            }
        }
        if let Lamp::Moves(planet) = &self.lamp {
            planet.draw(k, edge);
        }
    }

    /// Leaves nothing but the new page as it is.
    fn clear(&self) {
        self.track.remove();
        self.old.remove();
        let _ = self.view.class_list().remove_1("moving");
        for part in all(&self.view, "[style]") {
            plain(&part);
        }
    }
}

impl Ui {
    /// Changes from the page `old`, which was at `from`. If that one was still on its way from this page, everything
    /// turns around where it is.
    pub(super) fn travel(&mut self, old: Element, from: Route, before: Option<(Rc<Stage>, Clock)>) {
        let (view, to) = (self.page.clone(), self.app.route);
        let further = to.rank() > from.rank();
        let live = usize::from(further);
        let (routes, sides) = if further {
            ([from, to], [Side::new(&old), Side::new(&view)])
        } else {
            ([to, from], [Side::new(&view), Side::new(&old)])
        };
        let ([Some(outer), Some(inner)], Some(track)) = (sides, element("track", CUTS)) else {
            old.remove();
            return;
        };
        let sides = [outer, inner];
        let _ = self.main.append_child(&track);
        set(
            &track,
            "height",
            &format!("{}px", sides[0].edge.max(sides[1].edge)),
        );
        let ms = if further && routes[0].lists(routes[1]) {
            OPEN
        } else {
            PAGE
        };
        let same = |stage: &Stage| {
            let near = |at: usize| (stage.sides[at].edge - sides[at].edge).abs() < 1.0;
            stage.routes == routes && near(0) && near(1)
        };
        let (start, way) = if further { (0.0, 1.0) } else { (1.0, -1.0) };
        let clock = before
            .filter(|(stage, _)| same(stage))
            .map_or(Clock::moving(start, way * START / ms), |(_, clock)| clock);
        let brands = [0, 1].map(|page| find(&sides[page].header, ".logo").map(|logo| rect(&logo)));
        let bars = [0, 1].map(|page| rect(&sides[page].bar).bottom);
        let lamp = match brands {
            [Some(outer), Some(inner)] => Lamp::new(&sides, 1 - live, &track, [outer, inner]),
            _ => Lamp::Stays,
        };
        for page in [&view, &old] {
            let _ = page.class_list().add_1("moving");
        }
        let stage = Rc::new(Stage {
            routes,
            sides,
            live,
            view,
            old,
            track,
            lamp,
            bars,
            scroll: scroll(),
        });
        let (drawn, over) = (stage.clone(), stage.clone());
        self.moves
            .page
            .begin(stage, clock, move |k| drawn.draw(k), move |_| over.clear());
        self.moves.page.turn(further, ms);
    }

    /// Whether the page before is still on its way in.
    pub(super) fn returning(&self) -> bool {
        self.moves.page.get().is_some_and(|stage| stage.live == 0)
    }

    /// The button that a tap means. While a page arrives, `button` counts if it can be seen already. Otherwise it is
    /// the one that will be at this place in the window.
    pub(super) fn tapped(&self, button: Option<Element>, x: f64, y: f64) -> Option<Element> {
        let page = &self.moves.page;
        let Some((stage, clock)) = page.get().zip(page.clock()) else {
            return button;
        };
        let side = &stage.sides[stage.live];
        let look = |button: &Element| {
            let lead = side.lead.as_ref();
            if side.body.contains(Some(button)) {
                stage.text(stage.live, false, clock.at)
            } else if lead.is_some_and(|lead| lead.contains(Some(button))) {
                stage.text(stage.live, true, clock.at)
            } else {
                Text {
                    seen: 1.0,
                    x: 0.0,
                    y: 0.0,
                }
            }
        };
        button.filter(|button| look(button).seen > 0.5).or_else(|| {
            all(&stage.view, "[data-act]").find(|button| {
                let (place, off) = (rect(button), look(button));
                let (x, y) = (x + off.x, y + off.y);
                (place.left..place.right).contains(&x) && (place.top..place.bottom).contains(&y)
            })
        })
    }

    /// Everything was measured for one scroll position. Whoever scrolls on sees the page at its place.
    pub(super) fn scrolled(&mut self) {
        let stage = self.moves.page.get();
        if stage.is_some_and(|stage| (stage.scroll - scroll()).abs() > 1.0) {
            self.moves.settle();
        }
    }

    /// The page stays where it is in the window, but only as a picture.
    pub(super) fn picture(&self, page: &Element, scroll: f64, width: i32) {
        let _ = page.class_list().add_1("old");
        out_of_reach(page, true);
        set(page, "top", &format!("{}px", -scroll));
        set(page, "width", &format!("{width}px"));
    }
}
