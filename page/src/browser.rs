//! The browser side: API requests, and dates in the user's own locale.

use js_sys::futures::{JsFuture, spawn_local};
use js_sys::{Array, Intl, Object, Promise, Reflect};
use rune::AppHandle;
use serde::de::DeserializeOwned;
use wasm_bindgen::{JsCast, JsValue};

use crate::page::{Host, Page, Request};
use crate::report::{MUTATION_TOKEN_HEADER, MoveRequest, Refused, Reply};

pub struct Browser(pub AppHandle<Page>);

impl Host for Browser {
    fn send(&self, request: Request) {
        let page = self.0.clone();
        spawn_local(async move {
            let outcome = fetch::<Reply>(&request).await;
            page.update(move |page, tx| page.answer(outcome, tx));
        });
    }

    fn date(&self, ms: i64) -> String {
        format(ms, &[("dateStyle", "medium")])
    }

    fn time(&self, ms: i64) -> String {
        format(ms, &[("hour", "numeric"), ("minute", "2-digit")])
    }

    fn reduced_motion(&self) -> bool {
        web_sys::window()
            .and_then(|window| window.match_media("(prefers-reduced-motion: reduce)").ok().flatten())
            .is_some_and(|query| query.matches())
    }
}

fn format(ms: i64, options: &[(&str, &str)]) -> String {
    let chosen = Object::new();
    for (name, value) in options {
        // Setting a property on a fresh plain object can't fail.
        let _ = Reflect::set(&chosen, &(*name).into(), &(*value).into());
    }
    let formatted = Intl::DateTimeFormat::new(&Array::new(), &chosen)
        .format()
        .call1(&JsValue::UNDEFINED, &JsValue::from_f64(ms as f64));
    formatted.ok().and_then(|text| text.as_string()).unwrap_or_default()
}

const UNREACHABLE: &str = "Couldn’t reach Worktree Diet. Is it still running?";

async fn fetch<T: DeserializeOwned>(request: &Request) -> Result<T, String> {
    let unreachable = |_: JsValue| UNREACHABLE.to_owned();
    let window = web_sys::window().ok_or(UNREACHABLE)?;
    let sent: Promise = match request {
        Request::Report => window.fetch_with_str("/api/report"),
        Request::Move { token, target } => {
            let headers = web_sys::Headers::new().map_err(unreachable)?;
            headers.set("content-type", "application/json").map_err(unreachable)?;
            headers.set(MUTATION_TOKEN_HEADER, token).map_err(unreachable)?;
            let body = MoveRequest { worktree_path: &target.path, directories: &target.directories };
            let init = web_sys::RequestInit::new();
            init.set_method("POST");
            init.set_headers_headers(&headers);
            init.set_body(&JsValue::from(serde_json::to_string(&body).map_err(|error| error.to_string())?));
            window.fetch_with_str_and_init("/api/move-to-trash", &init)
        }
    };
    let response: web_sys::Response = JsFuture::from(sent).await.map_err(unreachable)?.unchecked_into();
    let text = JsFuture::from(response.text().map_err(unreachable)?).await.map_err(unreachable)?;
    let text = text.as_string().unwrap_or_default();
    if response.ok() {
        return serde_json::from_str(&text).map_err(|error| format!("Couldn’t read the reply: {error}"));
    }
    Err(serde_json::from_str::<Refused>(&text)
        .map_or_else(|_| format!("Request failed ({})", response.status()), |refused| refused.message))
}
