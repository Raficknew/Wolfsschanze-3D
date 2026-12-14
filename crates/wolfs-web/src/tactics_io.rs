//! The tactics server over HTTP (port of `src/tactics/client.ts`), as a [`TacticsIo`] whose calls run as promises and
//! report back through a queue the game drains once per frame (`IoQueue`).

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use js_sys::{Object, Reflect};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{AbortController, Headers, PermissionState, PermissionStatus, RequestInit, RequestMode, Response};
use wolfs_game::tactics::LoopbackPermission;
use wolfs_game::tactics::advisor::{DecideOutcome, TacticsIo};
use wolfs_game::tactics::state::DecisionRequest;

use crate::app::{IoQueue, IoResult};

/// The decision server's address.
pub const SERVER: &str = "http://127.0.0.1:8765";

/// Network calls to the decision server. Every request names the loopback address space (Local Network Access), so a
/// page served over HTTPS may reach the HTTP server on 127.0.0.1.
pub struct WebTacticsIo {
    base: String,
    results: Rc<RefCell<Vec<IoResult>>>,
    health: HashMap<u64, AbortController>,
    decide: HashMap<u64, AbortController>,
}

impl Default for WebTacticsIo {
    fn default() -> Self {
        Self::new(SERVER)
    }
}

impl WebTacticsIo {
    pub fn new(base: &str) -> Self {
        Self { base: base.to_string(), results: Rc::default(), health: HashMap::new(), decide: HashMap::new() }
    }

    fn init(method: &str, signal: &web_sys::AbortSignal) -> RequestInit {
        let init = RequestInit::new();
        init.set_method(method);
        init.set_mode(RequestMode::Cors);
        init.set_signal(Some(signal));
        // The DOM bindings may not know `targetAddressSpace` yet.
        let _ = Reflect::set(&init, &JsValue::from_str("targetAddressSpace"), &JsValue::from_str("loopback"));
        init
    }

    fn fetch(&self, path: &str, init: &RequestInit) -> Option<JsFuture> {
        let window = web_sys::window()?;
        Some(JsFuture::from(window.fetch_with_str_and_init(&format!("{}{path}", self.base), init)))
    }

    fn push(results: &Rc<RefCell<Vec<IoResult>>>, r: IoResult) {
        results.borrow_mut().push(r);
    }
}

/// `navigator.permissions.query({ name: 'loopback-network' })`; Unknown where the browser cannot tell.
async fn loopback_permission() -> LoopbackPermission {
    let Some(window) = web_sys::window() else { return LoopbackPermission::Unknown };
    let Ok(permissions) = window.navigator().permissions() else { return LoopbackPermission::Unknown };
    let desc = Object::new();
    if Reflect::set(&desc, &JsValue::from_str("name"), &JsValue::from_str("loopback-network")).is_err() {
        return LoopbackPermission::Unknown;
    }
    let Ok(promise) = permissions.query(&desc) else { return LoopbackPermission::Unknown };
    let Ok(status) = JsFuture::from(promise).await else { return LoopbackPermission::Unknown };
    let Ok(status) = status.dyn_into::<PermissionStatus>() else { return LoopbackPermission::Unknown };
    match status.state() {
        PermissionState::Granted => LoopbackPermission::Granted,
        PermissionState::Denied => LoopbackPermission::Denied,
        PermissionState::Prompt => LoopbackPermission::Prompt,
        _ => LoopbackPermission::Unknown,
    }
}

/// `GET /health`: true only for an ok answer whose JSON body has `ok: true`; any failure is false.
async fn health(request: Option<JsFuture>) -> bool {
    let Some(request) = request else { return false };
    let Ok(res) = request.await else { return false };
    let Ok(res) = res.dyn_into::<Response>() else { return false };
    if !res.ok() {
        return false;
    }
    let Ok(body) = res.json() else { return false };
    let Ok(body) = JsFuture::from(body).await else { return false };
    body.is_object() && Reflect::get(&body, &JsValue::from_str("ok")).is_ok_and(|v| v == JsValue::TRUE)
}

/// `POST /v1/systemone`: the JSON answer (None for a body that is not JSON), a non-ok status, or a failure: an abort
/// when `controller` was aborted, a network failure otherwise.
async fn decide(request: Option<JsFuture>, controller: AbortController) -> DecideOutcome {
    let failed = |c: &AbortController| if c.signal().aborted() { DecideOutcome::Aborted } else { DecideOutcome::Network };
    let Some(request) = request else { return DecideOutcome::Network };
    let res = match request.await.and_then(|r| r.dyn_into::<Response>()) {
        Ok(r) => r,
        Err(_) => return failed(&controller),
    };
    if !res.ok() {
        return DecideOutcome::HttpError(res.status());
    }
    // A failed body read (network, abort) is a failure; a body that is not JSON is an unparsable answer.
    let text = match res.text() {
        Ok(p) => JsFuture::from(p).await,
        Err(e) => Err(e),
    };
    match text.ok().and_then(|t| t.as_string()) {
        Some(t) => DecideOutcome::Answer(serde_json::from_str(&t).ok()),
        None => failed(&controller),
    }
}

impl TacticsIo for WebTacticsIo {
    fn now_ms(&self) -> f64 {
        web_sys::window().and_then(|w| w.performance()).map_or(0.0, |p| p.now())
    }

    fn query_permission(&mut self, probe: u64) {
        let results = self.results.clone();
        spawn_local(async move {
            let perm = loopback_permission().await;
            Self::push(&results, IoResult::Permission(probe, perm));
        });
    }

    fn start_health(&mut self, probe: u64) {
        let Ok(controller) = AbortController::new() else {
            Self::push(&self.results, IoResult::Health(probe, false));
            return;
        };
        let request = self.fetch("/health", &Self::init("GET", &controller.signal()));
        self.health.insert(probe, controller);
        let results = self.results.clone();
        spawn_local(async move {
            let ok = health(request).await;
            Self::push(&results, IoResult::Health(probe, ok));
        });
    }

    fn abort_health(&mut self, probe: u64) {
        if let Some(c) = self.health.remove(&probe) {
            c.abort();
        }
    }

    fn start_decide(&mut self, flight: u64, request: &DecisionRequest) {
        let Ok(controller) = AbortController::new() else {
            Self::push(&self.results, IoResult::Decide(flight, DecideOutcome::Network));
            return;
        };
        let init = Self::init("POST", &controller.signal());
        if let Ok(headers) = Headers::new() {
            let _ = headers.set("Content-Type", "application/json");
            init.set_headers(&headers);
        }
        init.set_body(&JsValue::from_str(&request.to_json()));
        let fetch = self.fetch("/v1/systemone", &init);
        self.decide.insert(flight, controller.clone());
        let results = self.results.clone();
        spawn_local(async move {
            let outcome = decide(fetch, controller).await;
            Self::push(&results, IoResult::Decide(flight, outcome));
        });
    }

    fn abort_decide(&mut self, flight: u64) {
        if let Some(c) = self.decide.remove(&flight) {
            c.abort();
        }
    }
}

impl IoQueue for WebTacticsIo {
    fn drain(&mut self) -> Vec<IoResult> {
        let done = std::mem::take(&mut *self.results.borrow_mut());
        // Finished calls no longer need their abort handles.
        for r in &done {
            match r {
                IoResult::Health(p, _) => {
                    self.health.remove(p);
                }
                IoResult::Decide(f, _) => {
                    self.decide.remove(f);
                }
                IoResult::Permission(..) => {}
            }
        }
        done
    }
}
