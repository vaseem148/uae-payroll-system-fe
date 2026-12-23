//! Ratib's web app: Leptos (client-side rendering), compiled to WebAssembly by Trunk.

mod api;
mod app;
mod dom;
mod format;
mod i18n;
mod pages;
mod plural;
mod session;
mod ui;

fn main() {
    console_error_panic_hook::set_once();
    // The mark of index.html stood in while the app was on its way.
    if let Some(boot) = leptos::prelude::document().get_element_by_id("boot") {
        boot.remove();
    }
    leptos::mount::mount_to_body(app::App);
}
