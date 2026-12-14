//! The page: canvas and its size, DOM events into the game, the animation frame loop, pointer lock, and drawing each
//! frame's plan with the overlay and the renderer.

use std::cell::RefCell;
use std::rc::Rc;

use js_sys::{Function, Promise, Reflect};
use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Document, Element, Event, HtmlCanvasElement, KeyboardEvent, MouseEvent, VisibilityState, WheelEvent, Window};
use wolfs_audio::WebAudioSink;
use wolfs_game::dev::{Entry, entry_for};
use wolfs_game::image::RgbaImage;
use wolfs_game::tactics::log::LOG_ENTRIES;
use wolfs_game::ui::font::{SCREEN_H, SCREEN_W};
use wolfs_game::viewport::compute_viewport;
use wolfs_overlay::TacticsHeader;
use wolfs_overlay::{OverlayInput, TacticsOverlay, draw_overlay};
use wolfs_render::Frame;
use wolfs_sim::level::ParsedLevel;

use crate::app::{Config, FramePlan, GameApp, Platform, ScreenPlan};
use crate::gpu::{self, Gpu};
use crate::store::browser_store;
use crate::tactics_io::WebTacticsIo;

/// Where the recorded samples are served, relative to the page.
const SAMPLES_BASE_URL: &str = "./";

/// The page as the game sees it.
pub struct WebPlatform {
    window: Window,
    document: Document,
    canvas: HtmlCanvasElement,
}

impl Platform for WebPlatform {
    fn now(&self) -> f64 {
        self.window.performance().map_or(0.0, |p| p.now()) / 1000.0
    }

    fn locked(&self) -> bool {
        let canvas: &Element = self.canvas.as_ref();
        self.document.pointer_lock_element().as_ref() == Some(canvas)
    }

    /// `requestPointerLock` can throw or return a promise that rejects (no user activation, Esc is not one, or
    /// Chrome's ~1 s refusal after the user left the lock); both are swallowed.
    fn request_lock(&mut self) {
        let Ok(f) = Reflect::get(&self.canvas, &JsValue::from_str("requestPointerLock")) else { return };
        let Ok(f) = f.dyn_into::<Function>() else { return };
        if let Ok(r) = f.call0(&self.canvas)
            && let Ok(p) = r.dyn_into::<Promise>()
        {
            let swallow = Closure::<dyn FnMut(JsValue)>::new(|_| {});
            let _ = p.catch(&swallow);
            swallow.forget();
        }
    }

    fn exit_lock(&mut self) {
        self.document.exit_pointer_lock();
    }

    fn random(&mut self) -> f64 {
        js_sys::Math::random()
    }

    fn debug(&self, msg: &str) {
        web_sys::console::debug_1(&JsValue::from_str(msg));
    }
}

type App = GameApp<WebPlatform, WebTacticsIo>;
/// The animation-frame callback, kept where it can re-request itself.
type FrameSlot = Rc<RefCell<Option<Closure<dyn FnMut(f64)>>>>;

/// The game, its GPU (once opened) and the overlay image.
struct Runner {
    app: App,
    gpu: Option<Gpu>,
    overlay: RgbaImage,
    /// The level the renderer has built, so a new one is handed over once.
    level: Option<Rc<ParsedLevel>>,
}

impl Runner {
    fn frame(&mut self, now_ms: f64) {
        let plan = self.app.frame(now_ms);
        let (w, h) = (self.app.platform.canvas.width(), self.app.platform.canvas.height());
        if let Some(gpu) = self.gpu.as_mut() {
            gpu.resize(w, h);
        }
        self.draw(&plan, now_ms / 1000.0);
    }

    fn draw(&mut self, plan: &FramePlan, now: f64) {
        let Some(gpu) = self.gpu.as_mut() else { return };
        let app = &self.app;
        let world = app.session.as_ref().map(|s| &s.world);
        if let Some(w) = world
            && self.level.as_ref().is_none_or(|l| !Rc::ptr_eq(l, &w.level))
        {
            gpu.renderer.set_level(&gpu.device, &gpu.queue, &w.level);
            self.level = Some(w.level.clone());
        }
        let view = plan.world.as_ref();
        let shown = view.and(world);
        let time = view.map_or(now, |v| v.time);
        self.overlay.clear();
        let screen_info = plan.screen.as_ref().map(ScreenPlan::info);
        let tactics = plan.tactics_log.then(|| TacticsOverlay {
            header: TacticsHeader {
                status: app.tactics_status(),
                squads: app.fighting_squads(),
                total: app.tactics_log.total(),
            },
            entries: app.tactics_log.recent(LOG_ENTRIES),
        });
        let out = draw_overlay(
            &mut self.overlay,
            &OverlayInput {
                world: shown,
                time,
                hud: shown.is_some(),
                crosshair: view.is_some_and(|v| v.crosshair),
                hit: view.and_then(|v| v.hit),
                message: view.and_then(|v| v.message),
                wince: view.is_some_and(|v| v.wince),
                screen: screen_info.as_ref().map(|info| (&app.ui, info)),
                frame_time_ms: plan.frame_time_ms,
                tactics_log: tactics,
            },
        );
        let frame = Frame {
            world: shown,
            time,
            dyn_lights: view.map_or(&[], |v| v.dyn_lights.as_slice()),
            death: view.and_then(|v| v.death),
            overlay: Some(&self.overlay),
            dim: out.dim,
            iris: plan.iris,
            gamma: plan.gamma,
        };
        gpu.draw(&frame);
    }
}

fn js_err(msg: &str) -> JsValue {
    JsValue::from_str(msg)
}

/// Sizes the canvas to the largest 320:184 box that fits the window (`compute_viewport`); its buffer is the box in
/// device pixels, so the 3D view renders at full resolution.
fn resize(window: &Window, canvas: &HtmlCanvasElement) {
    let w = window.inner_width().ok().and_then(|v| v.as_f64()).unwrap_or(0.0);
    let h = window.inner_height().ok().and_then(|v| v.as_f64()).unwrap_or(0.0);
    let dpr = window.device_pixel_ratio();
    let v = compute_viewport(w, h, if dpr > 0.0 { dpr } else { 1.0 });
    let style = canvas.style();
    let _ = style.set_property("width", &format!("{}px", v.css_w));
    let _ = style.set_property("height", &format!("{}px", v.css_h));
    canvas.set_width(((f64::from(SCREEN_W) * v.scale).round() as u32).max(1));
    canvas.set_height(((f64::from(SCREEN_H) * v.scale).round() as u32).max(1));
}

/// The pointer in framebuffer pixels (the 320x184 screen the menus are laid out on).
fn fb_point(canvas: &HtmlCanvasElement, e: &MouseEvent) -> (f64, f64) {
    let r = canvas.get_bounding_client_rect();
    if r.width() <= 0.0 || r.height() <= 0.0 {
        return (-1.0, -1.0);
    }
    let x = ((f64::from(e.client_x()) - r.left()) * f64::from(SCREEN_W) / r.width()).floor();
    let y = ((f64::from(e.client_y()) - r.top()) * f64::from(SCREEN_H) / r.height()).floor();
    (x, y)
}

fn listen<E: JsCast + 'static>(target: &web_sys::EventTarget, kind: &str, runner: &Rc<RefCell<Runner>>, f: fn(&mut Runner, E)) {
    let runner = runner.clone();
    let cb = Closure::<dyn FnMut(Event)>::new(move |e: Event| {
        if let Ok(e) = e.dyn_into::<E>() {
            f(&mut runner.borrow_mut(), e);
        }
    });
    let _ = target.add_event_listener_with_callback(kind, cb.as_ref().unchecked_ref());
    cb.forget();
}

fn add_listeners(window: &Window, document: &Document, canvas: &HtmlCanvasElement, runner: &Rc<RefCell<Runner>>) {
    let win: &web_sys::EventTarget = window.as_ref();
    let doc: &web_sys::EventTarget = document.as_ref();
    let cnv: &web_sys::EventTarget = canvas.as_ref();
    listen::<KeyboardEvent>(win, "keydown", runner, |r, e| {
        if r.app.on_key_down(&e.code(), e.repeat()) {
            e.prevent_default();
        }
    });
    listen::<KeyboardEvent>(win, "keyup", runner, |r, e| r.app.on_key_up(&e.code()));
    listen::<MouseEvent>(win, "mousemove", runner, |r, e| {
        let p = fb_point(&r.app.platform.canvas, &e);
        r.app.on_mouse_move(f64::from(e.movement_x()), p);
    });
    // The canvas listener runs before the window's (target phase first), as the game input's did.
    listen::<MouseEvent>(cnv, "mousedown", runner, |r, e| r.app.on_canvas_mouse_down(e.button()));
    listen::<MouseEvent>(win, "mousedown", runner, |r, e| {
        let p = fb_point(&r.app.platform.canvas, &e);
        r.app.on_mouse_down(e.button(), p);
    });
    listen::<MouseEvent>(win, "mouseup", runner, |r, e| r.app.on_mouse_up(e.button()));
    listen::<WheelEvent>(cnv, "wheel", runner, |r, e| r.app.on_wheel(e.delta_y(), e.time_stamp()));
    listen::<Event>(doc, "pointerlockchange", runner, |r, _| r.app.on_pointer_lock_change());
    listen::<Event>(win, "blur", runner, |r, _| r.app.on_blur());
    listen::<Event>(doc, "visibilitychange", runner, |r, _| {
        if r.app.platform.document.visibility_state() == VisibilityState::Hidden {
            r.app.on_blur();
        }
    });
    listen::<Event>(win, "resize", runner, |r, _| resize(&r.app.platform.window, &r.app.platform.canvas));
}

fn request_frame(window: &Window, f: &Closure<dyn FnMut(f64)>) {
    let _ = window.request_animation_frame(f.as_ref().unchecked_ref());
}

/// Builds the game on the page's `#game` canvas, starts the frame loop and opens the GPU (asynchronously; until then
/// the game runs and nothing is drawn).
pub fn start() -> Result<(), JsValue> {
    console_error_panic_hook::set_once();
    let window = web_sys::window().ok_or_else(|| js_err("no window"))?;
    let document = window.document().ok_or_else(|| js_err("no document"))?;
    let search = window.location().search().unwrap_or_default();
    if entry_for(&search) == Entry::Sprites {
        web_sys::console::warn_1(&js_err("?dev=sprites: the sprite sheet is not part of the Rust build; starting the game"));
    }
    let canvas = document
        .get_element_by_id("game")
        .ok_or_else(|| js_err("#game canvas not found"))?
        .dyn_into::<HtmlCanvasElement>()?;
    if let Some(body) = document.body() {
        body.style().set_css_text("margin:0;background:#000;overflow:hidden;");
    }
    canvas.style().set_css_text("position:absolute;left:50%;top:50%;transform:translate(-50%,-50%);");
    resize(&window, &canvas);

    let now_ms = window.performance().map_or(0.0, |p| p.now());
    let platform = WebPlatform { window: window.clone(), document: document.clone(), canvas: canvas.clone() };
    let app = GameApp::new(
        platform,
        Config::from_search(&search),
        Box::new(browser_store()),
        Box::new(WebAudioSink::new(SAMPLES_BASE_URL)),
        WebTacticsIo::default(),
        now_ms,
    );
    let runner = Rc::new(RefCell::new(Runner {
        app,
        gpu: None,
        overlay: RgbaImage::new(SCREEN_W as u32, SCREEN_H as u32),
        level: None,
    }));
    add_listeners(&window, &document, &canvas, &runner);

    {
        let runner = runner.clone();
        let (w, h) = (canvas.width(), canvas.height());
        wasm_bindgen_futures::spawn_local(async move {
            match gpu::init(canvas, w, h).await {
                Ok(g) => runner.borrow_mut().gpu = Some(g),
                Err(e) => web_sys::console::error_1(&js_err(&format!("GPU unavailable: {e}"))),
            }
        });
    }

    let slot: FrameSlot = Rc::new(RefCell::new(None));
    let next = slot.clone();
    let win = window.clone();
    *slot.borrow_mut() = Some(Closure::new(move |now_ms: f64| {
        if let Some(f) = next.borrow().as_ref() {
            request_frame(&win, f);
        }
        runner.borrow_mut().frame(now_ms);
    }));
    if let Some(f) = slot.borrow().as_ref() {
        request_frame(&window, f);
    }
    Ok(())
}
