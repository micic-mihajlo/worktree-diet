//! Worktree Diet's page. Rune draws it on a canvas in the browser and mirrors it to the DOM for assistive
//! technology; the executable serves it and answers its API. See src/server.blood.

// There is nothing to run natively: the page exists in the browser and in tests.
#![cfg(any(test, target_arch = "wasm32"))]

mod format;
mod meter;
mod model;
mod page;
mod report;
mod theme;
mod view;

#[cfg(target_arch = "wasm32")]
mod browser;
#[cfg(test)]
mod executable_tests;
#[cfg(test)]
mod fixtures;
#[cfg(test)]
mod page_tests;

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub fn start() {
    let mut app = rune::App::new(view::spec());
    for font in ["Geist-Variable", "GeistMono-Variable", "GeistPixel-Square"] {
        app = app.font_url(&format!("fonts/{font}.woff2"));
    }
    let handle = app.handle();
    let host = std::rc::Rc::new(browser::Browser(handle.clone()));
    app.init(move || page::Page::new(host)).on_ready(move |_| handle.update(|page, tx| page.rescan(tx))).run();
}
