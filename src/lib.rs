pub mod app;
pub mod auth;
pub mod components;
pub mod drive;
pub mod migrate;
pub mod models;

#[cfg(feature = "ssr")]
pub mod server;

#[cfg(feature = "hydrate")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn hydrate() {
    use app::*;
    console_error_panic_hook::set_once();
    leptos::mount_to_body(App);
}
