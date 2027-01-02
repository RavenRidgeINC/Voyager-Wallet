//! Applies the app to the document: events in, HTML out, history, focus, storage and the clipboard.
mod fetch;
mod frames;
mod parts;
mod planets;
mod sheet;
mod stage;

use js_sys::{Array, Function, Reflect, Uint8Array};
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;
use voyager_live::{Error, Value, history_public, lookup_public};
use wasm_bindgen::{JsCast, JsValue, closure::Closure, prelude::wasm_bindgen};
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{
    AbortController, ClipboardEvent, Document, DragEvent, Element, Event, EventTarget, File,
    FocusOptions, HtmlCanvasElement, HtmlDialogElement, HtmlElement, HtmlInputElement, InputEvent,
    KeyboardEvent, MouseEvent, PointerEvent, PopStateEvent, Storage, StorageEvent, SvgElement,
    Window,
};

use crate::activity::Load;
use crate::app::{App, Effect, Job, Sheet, cut, row};
use crate::motion::{COPIED, PASS, STEP, TOLD, TURN, WAIT};
use crate::pages::shell;
use crate::reason::Reason;
use crate::route::Route;
use crate::sheets::Panel;
use crate::store::{Blocked, Disk, KEY};
use crate::text::ago;
use frames::{Moves, clock, still};
use planets::{ink, paint};
use sheet::{Drag, Look};
use stage::scroll;

struct Local;

impl Local {
    /// Merely asking for the storage throws if the person switched it off.
    fn open() -> Result<Storage, Blocked> {
        window().local_storage().ok().flatten().ok_or(Blocked)
    }
}

impl Disk for Local {
    fn read(&self) -> Result<Option<String>, Blocked> {
        Self::open()?.get_item(KEY).map_err(|_| Blocked)
    }

    fn write(&self, text: &str) -> Result<(), Blocked> {
        Self::open()?.set_item(KEY, text).map_err(|_| Blocked)
    }

    fn clear(&self) -> Result<(), Blocked> {
        Self::open()?.remove_item(KEY).map_err(|_| Blocked)
    }
}

type Shared = Rc<RefCell<Ui>>;

struct Ui {
    app: App<Local>,
    root: Element,
    main: Element,
    /// The page on screen. A new page is a new element.
    page: Element,
    dialog: HtmlDialogElement,
    /// What the page and the sheet showed last, so they are left alone if nothing changed.
    drawn: String,
    drawn_sheet: String,
    /// Whether it was open the last time the page was drawn.
    was_open: bool,
    hints: BTreeMap<&'static str, String>,
    /// Finds the button that opened the sheet, which gets the focus back.
    trigger: Option<Place>,
    /// Steps since Voyager was opened in this tab. Back leaves the page only at zero.
    depth: u32,
    /// The wallet that this step of the history names, for when the page is loaded again.
    kept: u32,
    /// When the browser was asked to go back. Nothing is here once it did.
    stepped: Option<f64>,
    scrolls: HashMap<u32, f64>,
    requests: Vec<(Job, AbortController)>,
    moves: Moves,
    look: Rc<Look>,
    drag: Option<Drag>,
    /// How often the sketch on this page was drawn again during a check. Zero while nothing is awaited.
    hand: u32,
    /// Draws the next frame.
    frame: Option<Function>,
    /// It was asked for already.
    asked: bool,
}

/// Why the page is drawn again.
#[derive(Clone, Copy, PartialEq)]
enum Why {
    Act,
    Close,
    Background,
    Check,
}

/// A selector and which of its matches.
type Place = (String, usize);

// wasm-bindgen writes the exported function around this one. It is the only unsafe code here.
#[allow(unsafe_code)]
#[wasm_bindgen(start)]
pub fn start() {
    std::panic::set_hook(Box::new(|_| {
        let main = document().query_selector("main").ok().flatten();
        if let Some(main) = main {
            main.set_text_content(Some(
                "Voyager stopped working. Reload the page. Your saved accounts are still in this browser.",
            ));
        }
    }));
    let Some(root) = document().get_element_by_id("app") else {
        return;
    };
    root.set_inner_html(shell());
    let part = |selector: &str| root.query_selector(selector).ok().flatten();
    let Some((main, page)) = part("main").zip(parsed("")) else {
        return;
    };
    let dialog = part("dialog").and_then(|dialog| dialog.dyn_into::<HtmlDialogElement>().ok());
    let sheet = part("dialog .sheet").and_then(|sheet| sheet.dyn_into().ok());
    let Some(((dialog, sheet), scrim)) = dialog.zip(sheet).zip(part("dialog .scrim")) else {
        return;
    };
    let history = window().history().ok();
    let state = history.as_ref().and_then(|history| history.state().ok());
    let (depth, wallet) = state.map_or((None, None), |state| remembered(&state));
    if let Some(history) = history {
        let _ = history.set_scroll_restoration(web_sys::ScrollRestoration::Manual);
    }
    let ui = Rc::new(RefCell::new(Ui {
        app: App::new(Local, now()),
        root: root.clone(),
        main,
        page,
        dialog: dialog.clone(),
        drawn: String::new(),
        drawn_sheet: String::new(),
        was_open: false,
        hints: BTreeMap::new(),
        trigger: None,
        depth: depth.unwrap_or(0),
        kept: 0,
        stepped: None,
        scrolls: HashMap::new(),
        requests: Vec::new(),
        moves: Moves::default(),
        look: Rc::new(Look::new(dialog.clone(), sheet, scrim)),
        drag: None,
        hand: 0,
        frame: None,
        asked: false,
    }));
    let moving = ui.clone();
    let frame = Closure::<dyn FnMut(f64)>::new(move |now| {
        if let Ok(mut ui) = moving.try_borrow_mut() {
            ui.asked = false;
            ui.moves.step(now);
            ui.ask();
        }
    });
    if let Ok(mut ui) = ui.try_borrow_mut() {
        let route = here().unwrap_or(Route::Home);
        // The wallet this tab had before it was loaded again.
        if let Some(wallet) = wallet {
            ui.app.reopen(wallet);
        }
        ui.frame = Some(frame.into_js_value().unchecked_into());
        ui.show(route, true, false, false);
        ui.keep();
    }
    listen_to(&ui, &root);
}

fn listen_to(ui: &Shared, root: &Element) {
    let on =
        |target: &EventTarget, name: &'static str, react: fn(&mut Ui, &Event) -> Vec<Effect>| {
            let ui = ui.clone();
            listen(target, name, move |event| {
                // Moving the focus can fire another event while this one is handled. Nothing depends on it.
                let effects = match ui.try_borrow_mut() {
                    Ok(mut ui) => {
                        ui.app.now = now();
                        react(&mut ui, &event)
                    }
                    Err(_) => return,
                };
                run(&ui, effects);
            });
        };
    on(root, "click", |ui, event| {
        let button = closest(event, "[data-act]");
        // A button that is pressed with the keyboard or by a screen reader is meant as it is.
        let tap = event.dyn_ref::<MouseEvent>();
        let tap = tap.filter(|tap| tap.detail() > 0 && !ui.dialog.open());
        let button = match tap {
            Some(tap) => ui.tapped(button, tap.client_x().into(), tap.client_y().into()),
            None => button,
        };
        let Some(button) = button else {
            return Vec::new();
        };
        let data = |name: &str| button.get_attribute(name).unwrap_or_default();
        if ui.app.sheet.is_none() {
            ui.trigger = ui.place(&button);
        }
        ui.app.act(&data("data-act"), &data("data-id"))
    });
    // Some browsers leave out the line breaks of a pasted or dragged text. Then a phrase with one word per line has no gaps left.
    for way in ["paste", "drop"] {
        on(root, way, |ui, event| {
            let pasted = event.dyn_ref::<ClipboardEvent>();
            let dragged = event.dyn_ref::<DragEvent>();
            let data = pasted
                .and_then(ClipboardEvent::clipboard_data)
                .or_else(|| dragged.and_then(DragEvent::data_transfer));
            let text = data.and_then(|data| data.get_data("text").ok());
            match (field(event), text) {
                (Some((field, ..)), Some(text)) if voyager_formats::inspect(cut(&text)).secret => {
                    event.prevent_default();
                    ui.app.input(&field, &text, true)
                }
                _ => Vec::new(),
            }
        });
    }
    on(root, "input", |ui, event| {
        let Some((field, value, _)) = field(event) else {
            return Vec::new();
        };
        let kind = event.dyn_ref::<InputEvent>().map(InputEvent::input_type);
        let pasted = matches!(kind.as_deref(), Some("insertFromPaste" | "insertFromDrop"));
        ui.app.input(&field, &value, pasted)
    });
    on(root, "change", |ui, event| match field(event) {
        Some((field, value, checked)) => ui.app.change(&field, &value, checked),
        None => Vec::new(),
    });
    on(root, "submit", |ui, event| {
        event.prevent_default();
        let form = closest(event, "[data-form]").and_then(|form| form.get_attribute("data-form"));
        ui.app.submit(&form.unwrap_or_default())
    });
    // The browser keeps everything behind the sheet out of reach. This keeps Tab from leaving the page.
    on(root, "keydown", |ui, event| {
        let key = event.dyn_ref::<KeyboardEvent>();
        if let Some(key) = key.filter(|key| key.key() == "Tab" && ui.dialog.open()) {
            // A menu on wide screens has a Close button that nobody sees and that takes no focus.
            let seen = |control: &Element| control.get_client_rects().length() > 0;
            let controls: Vec<_> = all(&ui.dialog, "a, button, input").filter(seen).collect();
            let (first, last) = (controls.first().cloned(), controls.last().cloned());
            let (edge, other) = if key.shift_key() {
                (first, last)
            } else {
                (last, first)
            };
            let here = document().active_element();
            let on_sheet = here
                .as_ref()
                .is_some_and(|here| here.class_list().contains("sheet"));
            if let Some(other) = other.filter(|_| here == edge || (on_sheet && key.shift_key())) {
                event.prevent_default();
                focus(&other, true);
            }
        }
        Vec::new()
    });
    if let Ok(Some(dialog)) = root.query_selector("dialog") {
        // Escape and the Back gesture of phones. The sheet leaves the way it came.
        on(&dialog, "cancel", |ui, event| {
            event.prevent_default();
            ui.app.act("close", "")
        });
        // Some browsers close it all the same, without a word to the app.
        on(&dialog, "close", |ui, _| {
            if ui.app.sheet.is_some() && !ui.dialog.open() {
                ui.app.act("close", "")
            } else {
                Vec::new()
            }
        });
        on(&dialog, "pointerdown", |ui, event| {
            if let Some(event) = event.dyn_ref() {
                ui.grab(event);
            }
            Vec::new()
        });
        on(&dialog, "pointermove", |ui, event| {
            if let Some(event) = event.dyn_ref() {
                ui.pull(event);
            }
            Vec::new()
        });
        on(&dialog, "pointerup", |ui, event| {
            ui.release(event.dyn_ref::<PointerEvent>())
        });
        on(&dialog, "pointercancel", |ui, _| ui.release(None));
        on(&window(), "blur", |ui, _| ui.release(None));
    }
    on(&window(), "scroll", |ui, _| {
        ui.scrolled();
        Vec::new()
    });
    // Places are measured once, and planets are drawn for one size and colour. They learn about others here.
    on(&window(), "resize", |ui, _| {
        ui.release(None);
        ui.moves.finish();
        paint(&ui.root, false);
        Vec::new()
    });
    // After every event, everything that moves ends if it should. Here nothing else is to do.
    on(&document(), "visibilitychange", |_, _| Vec::new());
    if let Ok(Some(less)) = window().match_media("(prefers-reduced-motion: reduce)") {
        on(&less, "change", |_, _| Vec::new());
    }
    if let Ok(Some(dark)) = window().match_media("(prefers-color-scheme: dark)") {
        on(&dark, "change", |ui, _| {
            paint(&ui.root, true);
            Vec::new()
        });
    }
    on(&window(), "popstate", |ui, event| {
        ui.stepped = None;
        let state = event.dyn_ref::<PopStateEvent>().map(PopStateEvent::state);
        let depth = state.and_then(|state| remembered(&state).0);
        let link = here();
        let (depth, route) = (depth.unwrap_or(0), link.unwrap_or(Route::Home));
        // This step of the history may name a wallet that isn't open any more.
        ui.kept = 0;
        // `Up` has shown this page already.
        if (depth, route) != (ui.depth, ui.app.route) {
            // Some browsers move the page themselves while a finger swipes back.
            let moved = Reflect::get(event, &"hasUAVisualTransition".into());
            ui.leave();
            ui.depth = depth;
            ui.show(
                route,
                false,
                true,
                !moved.is_ok_and(|moved| moved.is_truthy()),
            );
        }
        if link.is_none() {
            // Somebody wrote or pasted something else into the address of the page. It doesn't stay there.
            ui.link(route, true);
        }
        Vec::new()
    });
    on(&window(), "storage", |ui, event| {
        let event = event.dyn_ref::<StorageEvent>();
        let key = event.and_then(StorageEvent::key);
        if key.is_none_or(|key| key == KEY) {
            let text = event.and_then(StorageEvent::new_value);
            ui.app.changed_elsewhere(text.is_none())
        } else {
            Vec::new()
        }
    });
    // A page that was put away does not hear from other tabs.
    on(&window(), "pageshow", |ui, _| {
        ui.app.changed_elsewhere(false)
    });
    // Some browsers end the requests of a page before they say that it is gone.
    on(&window(), "beforeunload", |ui, _| ui.app.stop(false));
    on(&window(), "pagehide", |ui, _| ui.app.stop(true));
    let picker = root.query_selector("input[type=file]").ok().flatten();
    if let Some(picker) = picker.and_then(|picker| picker.dyn_into::<HtmlInputElement>().ok()) {
        let ui = ui.clone();
        let input = picker.clone();
        // It is clicked from inside the page's own click listener, which can't run twice at once.
        listen(&picker, "click", |event| event.stop_propagation());
        listen(&picker, "change", move |_| {
            let file = input.files().and_then(|files| files.get(0));
            input.set_value("");
            if let Some(file) = file {
                spawn_local(open(ui.clone(), file));
            }
        });
    }
    let ui = ui.clone();
    let tick = Closure::<dyn FnMut()>::new(move || {
        if let Ok(mut ui) = ui.try_borrow_mut() {
            ui.app.now = now();
            ui.age();
        }
    });
    let _ = window().set_interval_with_callback_and_timeout_and_arguments_0(
        tick.as_ref().unchecked_ref(),
        30_000,
    );
    tick.forget();
}

/// Carries out what the app decided, in order.
fn run(shared: &Shared, effects: Vec<Effect>) {
    let (mut checks, mut loads) = (Vec::new(), Vec::new());
    let Ok(mut ui) = shared.try_borrow_mut() else {
        return;
    };
    let mut effects = effects.into_iter();
    while let Some(effect) = effects.next() {
        let turns = matches!(effect, Effect::Go(_) | Effect::Replace(_) | Effect::Up(_));
        if turns && ui.stepping() {
            // This page would get a wrong place in the browser's history, so it waits until the step back is done.
            let (shared, rest) = (shared.clone(), std::iter::once(effect).chain(effects));
            let rest = rest.collect();
            later(TURN, move || run(&shared, rest));
            return;
        }
        match effect {
            // The second tap of two on the same row.
            Effect::Go(route) if route == ui.app.route => {}
            Effect::Go(route) => {
                ui.leave();
                ui.depth += 1;
                let depth = ui.depth;
                ui.scrolls.retain(|step, _| *step < depth);
                ui.link(route, false);
                ui.show(route, false, true, true);
            }
            Effect::Replace(route) => {
                let depth = ui.depth;
                ui.scrolls.remove(&depth);
                ui.show(route, true, true, false);
                ui.enter_name();
            }
            Effect::Up(route) if ui.depth > 0 => {
                ui.step_back(1);
                ui.depth -= 1;
                ui.show(route, false, true, false);
            }
            Effect::Up(route) => ui.show(route, true, true, false),
            // So is the second tap of two on Back. It would go back twice.
            Effect::Back(_) if ui.stepping() || ui.returning() => {}
            Effect::Back(steps) if ui.depth >= steps => ui.step_back(steps),
            Effect::Back(steps) => {
                let start = ui.app.route;
                let parent = (0..steps).fold(start, |route, _| route.parent());
                ui.show(parent, true, true, true);
            }
            Effect::Draw => ui.draw(Why::Act),
            Effect::List => {
                let line = ui.moves.line.clock();
                ui.draw(Why::Act);
                ui.underline(line);
            }
            Effect::Close => {
                if ui.dialog.open() {
                    ui.present(false);
                } else {
                    ui.dismiss();
                }
                ui.draw(Why::Close);
            }
            Effect::Enter(id) => ui.enter_row(id),
            Effect::Leave(html, at) => ui.leave_row(&html, at),
            Effect::Refresh => ui.draw(Why::Background),
            Effect::Progress => ui.draw(Why::Check),
            Effect::Onward(from, to) => {
                let here = document().active_element();
                let waits = here.is_some_and(|here| here.matches(from).unwrap_or(false));
                ui.draw(Why::Check);
                if let Some(element) = ui.find(&to).filter(|_| waits) {
                    focus(&element, false);
                }
            }
            Effect::Hints => ui.write_hints(),
            Effect::Put(name, text) => ui.put(name, &text),
            Effect::Shut(name) => {
                if let Some(field) = ui.find(&format!("[data-f={name}]"))
                    && let Some(field) = field.dyn_ref::<HtmlElement>()
                {
                    let _ = field.blur();
                }
            }
            Effect::Unfold(symbol) => ui.unfold(&symbol),
            Effect::Focus(selector) => {
                if let Some(element) = ui.find(&selector) {
                    focus(&element, true);
                }
            }
            Effect::Say(text) => ui.say(&text),
            Effect::Tell(text) => ui.toast(&text, TOLD),
            Effect::Check(jobs) => checks.extend(jobs),
            Effect::Load(load) => loads.push(load),
            Effect::Copy(text, said) => spawn_local(copy(shared.clone(), text, said)),
            Effect::PickFile => {
                let picker = ui.root.query_selector("input[type=file]").ok().flatten();
                if let Some(picker) = picker.and_then(|p| p.dyn_into::<HtmlElement>().ok()) {
                    // Opening the dialog does not wait for the person.
                    drop(ui);
                    picker.click();
                    return;
                }
            }
        }
    }
    // Nobody waits for these any more.
    let Ui { app, requests, .. } = &mut *ui;
    requests.retain(|(job, abort)| {
        let wanted = app.wanted(job);
        if !wanted {
            abort.abort();
        }
        wanted
    });
    // One provider answers one question at a time. Different providers don't wait for each other.
    let mut lines: Vec<Vec<Job>> = Vec::new();
    for job in checks {
        match lines.iter_mut().find(|line| line[0].chain == job.chain) {
            Some(line) => line.push(job),
            None => lines.push(vec![job]),
        }
    }
    ui.keep();
    ui.ask();
    let sketching = ui.hand == 0 && ui.awaited().is_some();
    drop(ui);
    if sketching {
        sketch(shared);
    }
    for line in lines {
        let jobs = line.clone();
        notice(shared, move |app| app.waiting(&jobs));
        spawn_local(check(shared.clone(), line));
    }
    for asked in loads {
        let slow = asked.clone();
        notice(shared, move |app| app.loading(&slow));
        spawn_local(load(shared.clone(), asked));
    }
}

/// A quick answer needs no word about waiting.
fn notice(ui: &Shared, react: impl FnOnce(&mut App<Local>) -> Vec<Effect> + 'static) {
    let ui = ui.clone();
    later(WAIT, move || {
        let effects = match ui.try_borrow_mut() {
            Ok(mut ui) => {
                ui.app.now = now();
                react(&mut ui.app)
            }
            Err(_) => return,
        };
        run(&ui, effects);
    });
}

/// The first answer about an account takes a while, so its sketch is drawn once more, until the answer is there.
fn sketch(shared: &Shared) {
    let Ok(mut ui) = shared.try_borrow_mut() else {
        return;
    };
    let Some(planet) = ui.awaited() else {
        ui.hand = 0;
        return;
    };
    ui.hand += 1;
    ink(&planet, 0.0, ui.hand);
    let shared = shared.clone();
    later(PASS, move || sketch(&shared));
}

/// One request for this job, if somebody still waits for it. `reason` is why nothing comes of it, if so.
async fn ask(
    ui: &Shared,
    job: &Job,
    (url, body): (&str, Option<Value>),
    limits: fetch::Limits,
    reason: &mut Reason,
) -> Result<Value, Error> {
    let abort = AbortController::new().map_err(|_| Error::Unavailable)?;
    {
        let mut ui = ui.try_borrow_mut().map_err(|_| Error::Unavailable)?;
        if !ui.app.wanted(job) {
            return Err(Error::Unavailable);
        }
        ui.requests.retain(|(other, _)| other != job);
        ui.requests.push((job.clone(), abort.clone()));
    }
    let answer = fetch::request(job.chain, url, body, &abort, limits).await;
    *reason = match &answer {
        Ok(answer) => Reason::answer(job.chain, answer),
        Err(reason) => *reason,
    };
    answer.map_err(|_| Error::Unavailable)
}

async fn check(ui: Shared, jobs: Vec<Job>) {
    for job in jobs {
        let mut reason = Reason::Unknown;
        let mut request = async |url: &str, body: Option<Value>| {
            ask(&ui, &job, (url, body), fetch::BALANCE, &mut reason).await
        };
        let wanted = ui.try_borrow_mut().is_ok_and(|mut ui| ui.app.wanted(&job));
        if !wanted {
            continue;
        }
        let answer = lookup_public(job.chain, &job.address, now(), &mut request).await;
        let effects = match ui.try_borrow_mut() {
            Ok(mut ui) => {
                ui.app.now = now();
                ui.requests.retain(|(other, _)| other != &job);
                ui.app.answer(&job, answer.map_err(|_| reason))
            }
            Err(_) => return,
        };
        run(&ui, effects);
    }
}

async fn load(ui: Shared, load: Load) {
    let (job, mut reason) = (&load.job, Reason::Unknown);
    let mut request = async |url: &str, body: Option<Value>| {
        ask(&ui, job, (url, body), fetch::HISTORY, &mut reason).await
    };
    let after = load.after.as_deref();
    let answer = history_public(job.chain, &job.address, after, &mut request).await;
    let effects = match ui.try_borrow_mut() {
        Ok(mut ui) => {
            ui.app.now = now();
            ui.requests.retain(|(other, _)| other != job);
            ui.app.loaded(&load, answer.map_err(|_| reason))
        }
        Err(_) => return,
    };
    run(&ui, effects);
}

/// Reads one byte more than allowed at most, so a huge file is refused without loading it.
async fn open(ui: Shared, file: File) {
    let limit = voyager_formats::MAX_SNAPSHOT_BYTES as f64;
    let part = file.slice_with_f64_and_f64(0.0, limit + 1.0);
    let bytes = match part {
        Ok(part) => JsFuture::from(part.array_buffer()).await.ok(),
        Err(_) => None,
    };
    let text = bytes.and_then(|bytes| String::from_utf8(Uint8Array::new(&bytes).to_vec()).ok());
    let effects = match ui.try_borrow_mut() {
        Ok(mut ui) => {
            ui.app.now = now();
            ui.app.file(text.as_deref())
        }
        Err(_) => return,
    };
    run(&ui, effects);
}

async fn copy(ui: Shared, text: String, [done, failed]: [&'static str; 2]) {
    // Browsers offer the clipboard only on secure pages.
    let navigator = window().navigator();
    let there = Reflect::get(&navigator, &"clipboard".into()).is_ok_and(|c| c.is_object());
    let copied = there
        && JsFuture::from(navigator.clipboard().write_text(&text))
            .await
            .is_ok();
    if copied {
        if let Ok(ui) = ui.try_borrow() {
            ui.toast(done, COPIED);
        }
    } else {
        // It is on screen wherever it can be copied.
        run(&ui, vec![Effect::Tell(failed.into())]);
    }
}

impl Ui {
    /// Asks for a frame if something moves.
    fn ask(&mut self) {
        if still() {
            self.moves.finish();
        }
        if let Some(frame) = &self.frame
            && self.moves.any()
            && !self.asked
        {
            self.asked = window().request_animation_frame(frame).is_ok();
        }
    }

    /// The planet of the account on this page, while its first balance is awaited.
    fn awaited(&self) -> Option<HtmlCanvasElement> {
        let account = self.app.here().filter(|_| !still())?;
        if account.reading.is_some() || !self.app.busy(account.id) {
            return None;
        }
        self.planet()
    }

    fn planet(&self) -> Option<HtmlCanvasElement> {
        find(&self.page, ".detail")?.dyn_into().ok()
    }

    /// A short word on screen about something that leaves no other trace.
    fn toast(&self, text: &str, ms: f64) {
        let Some(toast) = element("toast", "") else {
            return;
        };
        self.say(text);
        for old in all(&self.root, ".toast") {
            old.remove();
        }
        toast.set_text_content(Some(text));
        let _ = toast.set_attribute("aria-hidden", "true");
        let above: &Element = if self.dialog.open() {
            &self.dialog
        } else {
            &self.root
        };
        let _ = above.append_child(&toast);
        later(ms, move || toast.remove());
    }

    /// Goes back in the browser's history. The browser does that a moment later and then says so.
    fn step_back(&mut self, steps: u32) {
        if let Ok(history) = window().history()
            && history.go_with_delta(-(steps as i32)).is_ok()
        {
            self.stepped = Some(clock());
        }
    }

    fn stepping(&self) -> bool {
        self.stepped.is_some_and(|since| clock() - since < STEP)
    }

    /// Remembers how far down this page was read.
    fn leave(&mut self) {
        self.scrolls.insert(self.depth, scroll());
    }

    /// What the browser keeps with this step of its history: its depth and the wallet of this tab.
    fn state(&self) -> JsValue {
        Array::of2(&self.depth.into(), &self.app.vault.open.into()).into()
    }

    /// Writes the wallet down once it is another one. A step back on its way would put it in the wrong place.
    fn keep(&mut self) {
        if self.kept == self.app.vault.open || self.stepping() {
            return;
        }
        if let Ok(history) = window().history()
            && history.replace_state(&self.state(), "").is_ok()
        {
            self.kept = self.app.vault.open;
        }
    }

    fn link(&self, route: Route, replace: bool) {
        let Ok(history) = window().history() else {
            return;
        };
        let (state, link) = (self.state(), route.hash());
        let _ = if replace {
            history.replace_state_with_url(&state, "", Some(&link))
        } else {
            history.push_state_with_url(&state, "", Some(&link))
        };
    }

    /// Without `moving` the page is simply there, for example after an account was added or removed.
    fn show(&mut self, route: Route, replace: bool, focus: bool, moving: bool) {
        let from = self.app.route;
        let shown = self.app.visit(route);
        if route == Route::Review && shown == Route::Send && self.depth > 0 {
            // The form of this review is gone. An empty one is one step back.
            self.step_back(1);
            self.depth -= 1;
        } else if replace || shown != route {
            self.link(shown, true);
        }
        document().set_title(shown.title());
        self.dismiss();
        self.was_open = false;
        let before = self.moves.page.get().zip(self.moves.page.clock());
        self.moves.settle();
        self.drawn = self.app.page();
        let Some(view) = parsed(&self.drawn) else {
            return;
        };
        let moving = moving && from != shown && !still();
        let old = std::mem::replace(&mut self.page, view);
        if moving {
            self.picture(&old, scroll(), self.main.client_width());
            let _ = self.main.append_child(&self.page);
        } else {
            self.main.replace_children_with_node_1(&self.page);
        }
        self.hints.clear();
        self.write_hints();
        scroll_to(self.scrolls.get(&self.depth).copied().unwrap_or(0.0));
        if moving {
            self.travel(old, from, before);
        }
        if focus {
            // Back in the list, the focus is where it was before.
            let row = from
                .account()
                .filter(|_| shown.top())
                .and_then(|id| self.find(&row(id)));
            self.focus_heading(row);
        }
    }

    /// Brings the page and its sheet up to date. Nobody loses what they are typing to something in the background.
    fn draw(&mut self, why: Why) {
        let keep = document()
            .active_element()
            .and_then(|here| self.place(&here));
        let background = matches!(why, Why::Background | Why::Check);
        let html = self.app.page();
        let new = html != self.drawn && !(background && self.app.route.form());
        let panel = self.app.panel();
        match why {
            Why::Close => {}
            // On the page of its account, a check only changes texts, and they move along.
            Why::Check if !new || self.app.route.account().is_some() => {}
            _ => self.moves.settle(),
        }
        if new {
            self.patch(html, why == Why::Check);
        }
        let renaming = background && matches!(self.app.sheet, Some(Sheet::Rename | Sheet::Wallet));
        let open = self.dialog.open();
        match panel {
            Some(panel) if !open || (panel.html != self.drawn_sheet && !renaming) => {
                self.lay(panel);
            }
            Some(_) => {}
            // One that is on its way out may show what was just hidden.
            None if open || !background && why != Why::Close => self.dismiss(),
            None => {}
        }
        self.write_hints();
        let closed = self.was_open && !self.dialog.open();
        self.was_open = self.dialog.open();
        let keep = if closed { self.trigger.take() } else { keep };
        if closed || self.lost() {
            let there = keep.and_then(|(selector, nth)| {
                let within = if self.dialog.open() {
                    &self.dialog
                } else {
                    &self.page
                };
                all(within, &selector).nth(nth)
            });
            self.focus_heading(there);
        }
    }

    /// Writes only what is different, so the band and a page that is still moving stay as they are.
    fn patch(&mut self, html: String, check: bool) {
        let old = std::mem::replace(&mut self.drawn, html);
        self.hints.clear();
        // The planet is drawn again, but it stays the same element.
        let band = |html: &str| {
            let band = html.split("</header>").next().unwrap_or_default();
            band.replace(" data-sketch", "")
        };
        let new = parsed(&self.drawn).and_then(|new| find(&new, ".in"));
        let parts = find(&self.page, ".in").zip(new);
        let Some((body, new)) = parts.filter(|_| band(&old) == band(&self.drawn)) else {
            self.moves.settle();
            self.page.set_inner_html(&self.drawn);
            return;
        };
        body.set_inner_html("");
        while let Some(child) = new.first_child() {
            let _ = body.append_child(&child);
        }
        let account = self.app.here();
        let unknown = account.is_some_and(|account| account.reading.is_none());
        if let Some(planet) = self.planet()
            && planet.has_attribute("data-sketch") != unknown
        {
            let _ = planet.toggle_attribute_with_force("data-sketch", unknown);
            if check && !unknown && !still() {
                self.engrave(planet);
            } else {
                ink(&planet, if unknown { 0.0 } else { 1.0 }, 0);
            }
        }
    }

    /// Fills the sheet and opens it if it isn't open yet.
    fn lay(&mut self, panel: Panel) {
        let (look, open) = (self.look.clone(), self.dialog.open());
        let same = self.drawn_sheet == panel.html;
        // The same sheet is still on its way out, so it turns around. The steps of a balance file share one panel.
        // Everything else starts from nothing.
        let steps = look.slides.get() && panel.slides;
        let back = !open && (same || steps) && self.moves.sheet.get().is_some();
        if !back || !same {
            if !open && !back {
                self.dismiss();
                let _ = self.dialog.show_modal();
            }
            let before = look.height();
            look.sheet.set_inner_html(&panel.html);
            self.drawn_sheet = panel.html;
            for hint in ["rename", "online", "wallet"] {
                self.hints.remove(hint);
            }
            look.slides.set(panel.slides);
            for (class, on) in [("menu", panel.menu), ("slides", panel.slides)] {
                let _ = look.sheet.class_list().toggle_with_force(class, on);
            }
            self.hang(&look.sheet, panel.menu);
            paint(&self.dialog, false);
            if steps && (open || back) {
                self.fit(before);
            }
        }
        if !open {
            self.present(true);
        }
        // Only a field that is all there is to do gets the keyboard at once.
        let input = find(&look.sheet, "[data-f=rename]");
        focus(input.as_ref().unwrap_or(&look.sheet), false);
    }

    /// On wide screens a menu hangs from its button. On phones the style sheet ignores this.
    fn hang(&self, sheet: &Element, menu: bool) {
        let button = self.trigger.as_ref().filter(|_| menu);
        let button = button.and_then(|(selector, nth)| all(&self.page, selector).nth(*nth));
        let (mut top, mut right) = (String::new(), String::new());
        if let Some((button, sheet)) = button.zip(sheet.dyn_ref::<HtmlElement>()) {
            let (place, page) = (button.get_bounding_client_rect(), &self.dialog);
            let space = f64::from(page.client_height() - sheet.offset_height()) - 12.0;
            top = format!("{}px", place.bottom().min(space).max(12.0));
            right = format!("{}px", f64::from(page.client_width()) - place.right() - 4.0);
        }
        set(sheet, "--top", &top);
        set(sheet, "--right", &right);
    }

    /// Whether what had the focus is gone from the page.
    fn lost(&self) -> bool {
        let here = document().active_element();
        here.is_none_or(|here| !self.root.contains(Some(&here)))
    }

    /// Focuses this control, or the title of the sheet or page if there is none.
    fn focus_heading(&self, instead: Option<Element>) {
        let title = if self.dialog.open() { ".sheet" } else { "h1" };
        if let Some(element) = instead.or_else(|| self.find(title)) {
            focus(&element, false);
        }
    }

    /// Looks in the open sheet first, then on the page.
    fn find(&self, selector: &str) -> Option<Element> {
        let in_sheet = self
            .dialog
            .open()
            .then(|| self.dialog.query_selector(selector));
        let in_sheet = in_sheet.and_then(|found| found.ok().flatten());
        in_sheet.or_else(|| self.page.query_selector(selector).ok().flatten())
    }

    /// Finds this control again after everything around it was drawn anew.
    fn place(&self, element: &Element) -> Option<Place> {
        let data = |name: &str| element.get_attribute(name);
        let selector = if let Some(field) = data("data-f") {
            let radio = element.dyn_ref::<HtmlInputElement>();
            let radio = radio.filter(|input| input.type_() == "radio");
            let value = radio.map(|input| format!(r#"[value="{}"]"#, input.value()));
            format!(r#"[data-f="{field}"]{}"#, value.unwrap_or_default())
        } else {
            let id = data("data-id").unwrap_or_default();
            format!(r#"[data-act="{}"][data-id="{id}"]"#, data("data-act")?)
        };
        let within = element.closest("dialog, main").ok()??;
        let nth = all(&within, &selector).position(|other| other == *element)?;
        Some((selector, nth))
    }

    /// Writes the texts around the fields that changed. The fields themselves are never touched.
    fn write_hints(&mut self) {
        let plain = |html: &str| html.replace(" checked", "");
        for (name, html) in self.app.hints() {
            // The browser already shows a tick. Writing it again would only take the focus away.
            if self
                .hints
                .get(name)
                .is_some_and(|last| plain(last) == plain(&html))
            {
                continue;
            }
            let Some(place) = self.find(&format!("[data-h={name}]")) else {
                continue;
            };
            let here = document().active_element();
            let here = here.filter(|here| place.contains(Some(here)));
            let keep = here.as_ref().and_then(|here| self.place(here));
            place.set_inner_html(&html);
            self.hints.insert(name, html);
            if here.is_some() {
                // The last button of a form has no name of its own.
                let selector = keep.map_or_else(|| "button".into(), |(selector, _)| selector);
                if let Ok(Some(element)) = place.query_selector(&selector) {
                    focus(&element, false);
                }
            }
        }
        paint(&self.root, false);
    }

    fn put(&self, name: &str, text: &str) {
        if let Some(input) = self.find(&format!("[data-f={name}]"))
            && let Some(input) = input.dyn_ref::<HtmlInputElement>()
        {
            input.set_value(text);
        }
    }

    /// Screen readers only listen to what is not behind an open sheet.
    fn say(&self, text: &str) {
        let place = if self.dialog.open() {
            "dialog [role=status]"
        } else {
            "main ~ [role=status]"
        };
        if let Ok(Some(status)) = self.root.query_selector(place) {
            status.set_text_content(Some(text));
        }
    }

    /// "2 min ago" gets old by itself.
    fn age(&self) {
        for element in all(&self.root, "[data-ago]") {
            let then = element
                .get_attribute("data-ago")
                .and_then(|then| then.parse().ok());
            if let Some(text) = then.map(|then| ago(then, self.app.now))
                && element.text_content().as_ref() != Some(&text)
            {
                element.set_text_content(Some(&text));
            }
        }
    }
}

// The page can't run without these two, and every browser with WebAssembly has them.
fn window() -> Window {
    js_sys::global().unchecked_into()
}

fn document() -> Document {
    Reflect::get(&js_sys::global(), &"document".into())
        .unwrap_or(JsValue::UNDEFINED)
        .unchecked_into()
}

/// Unix seconds.
fn now() -> u64 {
    (js_sys::Date::now() / 1000.0) as u64
}

/// The depth and wallet of a step of the history. Steps of a version without wallets have the depth alone.
fn remembered(state: &JsValue) -> (Option<u32>, Option<u32>) {
    let number = |value: JsValue| value.as_f64().map(|number| number as u32);
    if Array::is_array(state) {
        let state = Array::from(state);
        (number(state.get(0)), number(state.get(1)))
    } else {
        (number(state.clone()), None)
    }
}

fn here() -> Option<Route> {
    Route::parse(&window().location().hash().ok()?)
}

fn matches(query: &str) -> bool {
    let list = window().match_media(query).ok().flatten();
    list.is_some_and(|list| list.matches())
}

/// A new element, not in the document yet.
fn element(class: &str, html: &str) -> Option<HtmlElement> {
    let element = document().create_element("div").ok()?;
    element.set_class_name(class);
    element.set_inner_html(html);
    element.dyn_into().ok()
}

fn parsed(html: &str) -> Option<Element> {
    element("view", html).map(Element::from)
}

/// Written through the DOM, because the policy of the page allows no styles in HTML. An empty value takes it away.
fn set(element: &Element, name: &str, value: &str) {
    if let Some(element) = element.dyn_ref::<HtmlElement>() {
        let _ = element.style().set_property(name, value);
    } else if let Some(element) = element.dyn_ref::<SvgElement>() {
        let _ = element.style().set_property(name, value);
    }
}

/// Takes all of them away again.
fn plain(element: &Element) {
    let _ = element.remove_attribute("style");
}

/// What leaves can be seen for a moment, but takes no focus and no taps, and screen readers don't know it any more.
fn out_of_reach(element: &Element, on: bool) {
    let _ = element.toggle_attribute_with_force("inert", on);
    let _ = if on {
        element.set_attribute("aria-hidden", "true")
    } else {
        element.remove_attribute("aria-hidden")
    };
}

fn scroll_to(place: f64) {
    window().scroll_to_with_x_and_y(0.0, place);
}

fn later(ms: f64, then: impl FnOnce() + 'static) {
    let then = Closure::once_into_js(then);
    let then = then.unchecked_ref();
    let _ = window().set_timeout_with_callback_and_timeout_and_arguments_0(then, ms as i32);
}

fn find(root: &Element, selector: &str) -> Option<Element> {
    root.query_selector(selector).ok().flatten()
}

fn all(root: &Element, selector: &str) -> impl Iterator<Item = Element> + use<> {
    let list = root.query_selector_all(selector).ok();
    let count = list.as_ref().map_or(0, web_sys::NodeList::length);
    (0..count).filter_map(move |index| list.as_ref()?.item(index)?.dyn_into().ok())
}

fn closest(event: &Event, selector: &str) -> Option<Element> {
    let target: Element = event.target()?.dyn_into().ok()?;
    target.closest(selector).ok().flatten()
}

/// Name, value and tick of the field an event came from.
fn field(event: &Event) -> Option<(String, String, bool)> {
    let target: Element = event.target()?.dyn_into().ok()?;
    let name = target.get_attribute("data-f")?;
    let input = target.dyn_ref::<HtmlInputElement>()?;
    Some((name, input.value(), input.checked()))
}

fn focus(element: &Element, scroll: bool) {
    if let Some(element) = element.dyn_ref::<HtmlElement>() {
        let options = FocusOptions::new();
        options.set_prevent_scroll(!scroll);
        let _ = element.focus_with_options(&options);
    }
}

fn style(element: &Element, property: &str) -> String {
    let style = window().get_computed_style(element).ok().flatten();
    let value = style.and_then(|style| style.get_property_value(property).ok());
    value.unwrap_or_default()
}

/// These listeners stay for as long as the page is open.
fn listen(target: &EventTarget, name: &str, react: impl FnMut(Event) + 'static) {
    let react = Closure::<dyn FnMut(Event)>::new(react);
    let _ = target.add_event_listener_with_callback(name, react.as_ref().unchecked_ref());
    react.forget();
}
