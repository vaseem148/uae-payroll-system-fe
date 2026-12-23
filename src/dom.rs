//! The few places where the app talks to the browser directly.

use wasm_bindgen::JsCast;

pub fn storage_get(key: &str) -> Option<String> {
    web_sys::window()?.local_storage().ok()??.get_item(key).ok()?
}

pub fn storage_set(key: &str, value: &str) {
    if let Some(s) = web_sys::window().and_then(|w| w.local_storage().ok().flatten()) {
        let _ = s.set_item(key, value);
    }
}

pub fn storage_remove(key: &str) {
    if let Some(s) = web_sys::window().and_then(|w| w.local_storage().ok().flatten()) {
        let _ = s.remove_item(key);
    }
}

/// Whether a media query holds now.
pub fn matches(query: &str) -> bool {
    web_sys::window().and_then(|w| w.match_media(query).ok().flatten()).is_some_and(|m| m.matches())
}

pub fn prefers_dark() -> bool {
    matches("(prefers-color-scheme: dark)")
}

fn root() -> Option<web_sys::Element> {
    web_sys::window()?.document()?.document_element()
}

/// `lang` and `dir` live on <html>, so the whole page (scrollbars, form controls) follows them.
pub fn set_lang(lang: &str, dir: &str) {
    if let Some(root) = root() {
        let _ = root.set_attribute("lang", lang);
        let _ = root.set_attribute("dir", dir);
    }
}

pub fn set_theme(theme: &str) {
    if let Some(root) = root() {
        let _ = root.set_attribute("data-theme", theme);
    }
}

/// The message of a refused form and the field it is about: the field is marked and gets the focus, or, when the form
/// does not have it by name, the message scrolls into sight.
pub fn point_at(message: &web_sys::Element, field: Option<&str>) {
    let form = message.closest("form").ok().flatten();
    let named = |selector: &str| form.as_ref().and_then(|f| f.query_selector(selector).ok().flatten());
    if let Some(old) = named("[name][aria-invalid=true]") {
        let _ = old.remove_attribute("aria-invalid");
    }
    // Only names as the API writes them, never something that would be a selector of its own.
    let field = field
        .map(|f| f.rsplit('.').next().unwrap_or(f))
        .filter(|f| !f.is_empty() && f.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'))
        .and_then(|f| named(&format!("[name={f}]")));
    match field.and_then(|f| f.dyn_into::<web_sys::HtmlElement>().ok()) {
        Some(f) => {
            let _ = f.set_attribute("aria-invalid", "true");
            let _ = f.focus();
        }
        None => message.scroll_into_view_with_bool(false),
    }
}

/// Opens an address of the app from scratch: nothing of the page that was there stays.
pub fn open(path: &str) {
    if let Some(w) = web_sys::window() {
        let _ = w.location().assign(path);
    }
}

pub fn reload() {
    if let Some(w) = web_sys::window() {
        let _ = w.location().reload();
    }
}

thread_local! {
    /// How far down each address was read.
    static READ_TO: std::cell::RefCell<std::collections::HashMap<String, f64>> = std::cell::RefCell::default();
}

fn address() -> Option<String> {
    let l = web_sys::window()?.location();
    Some(format!("{}{}", l.pathname().ok()?, l.search().ok()?))
}

/// Keeps how far the page at this address was read.
pub fn note_scroll() {
    if let (Some(at), Some(w)) = (address(), web_sys::window()) {
        READ_TO.with_borrow_mut(|m| m.insert(at, w.scroll_y().unwrap_or(0.0)));
    }
}

/// The back button leads to the row somebody came from, not to the top of the list. The browser does this by itself
/// only for a page that is complete at once; here the list has to come from the server first.
pub fn scroll_back() {
    let Some(at) = address() else { return };
    let Some(to) = READ_TO.with_borrow(|m| m.get(&at).copied()).filter(|y| *y > 0.0) else { return };
    leptos::task::spawn_local(async move {
        // Until the page is long enough, for two seconds at most, or until somebody goes on.
        for _ in 0..40 {
            gloo_timers::future::TimeoutFuture::new(50).await;
            let Some(w) = web_sys::window().filter(|_| address().as_ref() == Some(&at)) else { return };
            let view = w.inner_height().ok().and_then(|h| h.as_f64()).unwrap_or(0.0);
            if root().is_some_and(|r| f64::from(r.scroll_height()) >= to + view - 1.0) {
                w.scroll_to_with_x_and_y(0.0, to);
                return;
            }
        }
    });
}

/// The entry of the browser's history that stands for something lying over the page, by the id of that something.
fn over_state(id: &str) -> wasm_bindgen::JsValue {
    wasm_bindgen::JsValue::from_str(&format!("over:{id}"))
}

/// What opens over the page gets an entry of its own, so that the back button of a phone closes it and stays here.
pub fn over_push(id: &str) {
    if let Some(h) = web_sys::window().and_then(|w| w.history().ok()) {
        let _ = h.push_state_with_url(&over_state(id), "", None);
    }
}

/// Whether the entry of `id` is the one the browser stands on.
pub fn over_here(id: &str) -> bool {
    web_sys::window().and_then(|w| w.history().ok()?.state().ok()).is_some_and(|s| s == over_state(id))
}

/// Takes the entry of `id` away again when it was closed in another way than with the back button. The pause lets an
/// address that the same click leads to come first: then there is nothing to take away.
pub fn over_pop(id: &'static str) {
    leptos::task::spawn_local(async move {
        gloo_timers::future::TimeoutFuture::new(60).await;
        if over_here(id)
            && let Some(h) = web_sys::window().and_then(|w| w.history().ok())
        {
            let _ = h.back();
        }
    });
}

pub fn set_title(title: &str) {
    if let Some(d) = web_sys::window().and_then(|w| w.document()) {
        d.set_title(title);
    }
}

/// Lets the browser save bytes as a file.
pub fn save_bytes(bytes: &[u8], kind: &str, name: &str) -> Result<(), String> {
    let window = web_sys::window().ok_or("no window")?;
    let document = window.document().ok_or("no document")?;
    let array = js_sys::Uint8Array::from(bytes);
    let parts = js_sys::Array::of1(&array);
    let options = web_sys::BlobPropertyBag::new();
    options.set_type(kind);
    let blob = web_sys::Blob::new_with_u8_array_sequence_and_options(&parts, &options).map_err(|_| "blob")?;
    let href = web_sys::Url::create_object_url_with_blob(&blob).map_err(|_| "url")?;
    let a: web_sys::HtmlAnchorElement = document.create_element("a").map_err(|_| "a")?.dyn_into().map_err(|_| "a")?;
    a.set_href(&href);
    a.set_download(name);
    a.set_attribute("data-download", name).map_err(|_| "attr")?;
    if let Some(body) = document.body() {
        let _ = body.append_child(&a);
        a.click();
        let _ = body.remove_child(&a);
    }
    // The browser has the file once the click is handled; the address can go a moment later.
    let href2 = href.clone();
    leptos::task::spawn_local(async move {
        gloo_timers::future::TimeoutFuture::new(30_000).await;
        let _ = web_sys::Url::revoke_object_url(&href2);
    });
    Ok(())
}

/// The text of a file the person picked.
pub async fn read_file(file: web_sys::File) -> Result<String, String> {
    let promise = file.text();
    let value = wasm_bindgen_futures::JsFuture::from(promise).await.map_err(|_| "cannot read the file".to_owned())?;
    value.as_string().ok_or_else(|| "not a text file".to_owned())
}

/// The element that has the focus.
pub fn focused() -> Option<web_sys::HtmlElement> {
    web_sys::window()?.document()?.active_element()?.dyn_into().ok()
}

fn elements(inside: &web_sys::Element, selector: &str) -> Vec<web_sys::HtmlElement> {
    let Ok(list) = inside.query_selector_all(selector) else { return Vec::new() };
    (0..list.length()).filter_map(|i| list.item(i)?.dyn_into().ok()).collect()
}

fn by_id(id: &str) -> Option<web_sys::Element> {
    web_sys::window()?.document()?.get_element_by_id(id)
}

/// Puts the focus into what just opened over the page: on its first field, or on itself. False when it is not there yet.
pub fn focus_into(id: &str) -> bool {
    let Some(root) = by_id(id) else { return false };
    let field = elements(&root, "input:not([disabled]), select:not([disabled]), textarea:not([disabled])");
    field.into_iter().next().or_else(|| root.dyn_into().ok()).is_some_and(|e: web_sys::HtmlElement| e.focus().is_ok())
}

/// Tab goes round inside what lies over the page, instead of to the page behind it.
pub fn keep_tab_inside(id: &str, ev: &web_sys::KeyboardEvent) {
    if ev.key() != "Tab" {
        return;
    }
    let Some(root) = by_id(id) else { return };
    let all = elements(
        &root,
        "a[href], button:not([disabled]), input:not([disabled]), select:not([disabled]), textarea:not([disabled]), summary",
    );
    let (Some(first), Some(last)) = (all.first(), all.last()) else { return };
    let now = focused();
    let on = |e: &web_sys::HtmlElement| now.as_ref() == Some(e);
    let outside = now.as_ref().is_none_or(|e| !root.contains(Some(e)));
    let on_root = now.as_ref().is_some_and(|e| e.id() == id);
    let to = if ev.shift_key() {
        (on(first) || outside || on_root).then_some(last)
    } else {
        (on(last) || outside).then_some(first)
    };
    if let Some(e) = to {
        ev.prevent_default();
        let _ = e.focus();
    }
}

pub fn focus(id: &str) {
    if let Some(e) = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.get_element_by_id(id))
        .and_then(|e| e.dyn_into::<web_sys::HtmlElement>().ok())
    {
        let _ = e.focus();
    }
}
