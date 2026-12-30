//! The only code that sends anything. It asks one provider, without cookies, and reads at most 1 MiB.
use js_sys::{Reflect, Uint8Array};
use std::cell::Cell;
use std::rc::Rc;
use voyager_core::Chain;
use voyager_live::Value;
use wasm_bindgen::{JsCast, JsValue, closure::Closure};
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    AbortController, Headers, ReadableStreamDefaultReader, ReferrerPolicy, RequestCache,
    RequestCredentials, RequestInit, RequestMode, RequestRedirect, Response,
};

use crate::reason::Reason;

const LIMIT: usize = 1 << 20;
const TIMEOUT_MS: i32 = 10_000;

pub async fn request(
    chain: Chain,
    url: &str,
    body: Option<Value>,
    abort: &AbortController,
) -> Result<Value, Reason> {
    // The page's policy allows only the providers as well. This keeps a mistake here from reaching another one.
    let home = format!("https://{}", chain.provider());
    let path = url.strip_prefix(&home).ok_or(Reason::Unknown)?;
    if !path.is_empty() && !path.starts_with('/') {
        return Err(Reason::Unknown);
    }
    let window = web_sys::window().ok_or(Reason::Unknown)?;
    let late = Rc::new(Cell::new(false));
    let (stop, over) = (abort.clone(), late.clone());
    let expired = Closure::once(move || {
        over.set(true);
        stop.abort();
    });
    let timer = window.set_timeout_with_callback_and_timeout_and_arguments_0(
        expired.as_ref().unchecked_ref(),
        TIMEOUT_MS,
    )?;
    let answer = send(&window, url, body, abort).await;
    window.clear_timeout_with_handle(timer);
    let answer = answer.map_err(|why| {
        if !window.navigator().on_line() {
            Reason::Offline
        } else if late.get() {
            Reason::Slow
        } else {
            why
        }
    });
    serde_json::from_slice(&answer?).map_err(|_| Reason::Unknown)
}

/// The browser doesn't tell a page why a request failed.
impl From<JsValue> for Reason {
    fn from(_: JsValue) -> Self {
        Self::Unknown
    }
}

async fn send(
    window: &web_sys::Window,
    url: &str,
    body: Option<Value>,
    abort: &AbortController,
) -> Result<Vec<u8>, Reason> {
    let options = RequestInit::new();
    options.set_mode(RequestMode::Cors);
    options.set_credentials(RequestCredentials::Omit);
    options.set_cache(RequestCache::NoStore);
    options.set_redirect(RequestRedirect::Error);
    options.set_referrer_policy(ReferrerPolicy::NoReferrer);
    options.set_signal(Some(&abort.signal()));
    if let Some(json) = body {
        let headers = Headers::new()?;
        headers.set("Content-Type", "application/json")?;
        options.set_method("POST");
        options.set_headers(&headers);
        options.set_body(&json.to_string().into());
    }
    let response = JsFuture::from(window.fetch_with_str_and_init(url, &options)).await?;
    let response: Response = response.dyn_into()?;
    if response.status() != 200 {
        return Err(Reason::status(response.status()));
    }
    let stream = response.body().ok_or(Reason::Unknown)?;
    let reader = stream.get_reader();
    let reader: ReadableStreamDefaultReader = reader.dyn_into().map_err(JsValue::from)?;
    let mut data = Vec::new();
    loop {
        let part = JsFuture::from(reader.read()).await?;
        if Reflect::get(&part, &"done".into())?.is_truthy() {
            return Ok(data);
        }
        let part: Uint8Array = Reflect::get(&part, &"value".into())?.dyn_into()?;
        if data.len() + part.length() as usize > LIMIT {
            abort.abort();
            return Err(Reason::Unknown);
        }
        data.extend(part.to_vec());
    }
}
