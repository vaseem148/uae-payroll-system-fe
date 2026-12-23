//! The building blocks of every page: icons, cards, chips, money, skeletons, empty states, errors, dialogs, toasts.

pub mod ask;
pub mod coupons;
pub mod explain;
pub mod palette;
pub mod ribbon;

use crate::api::{self, ApiError};
use crate::format as fmt;
use crate::i18n::{self, lang};
use crate::t;
use leptos::portal::Portal;
use leptos::prelude::*;

/// Line icons drawn on a 24-unit grid, stroked with the current colour.
pub fn icon_path(name: &str) -> &'static str {
    match name {
        "home" => "M3 10.5 12 3l9 7.5M5 9v12h5v-6h4v6h5V9",
        "runs" => "M9 3.5h6v3H9zM7 5H5v16h14V5h-2M8.5 13l2.5 2.5 4.5-4.5",
        "people" => {
            "M16 20v-1.5A3.5 3.5 0 0 0 12.5 15h-5A3.5 3.5 0 0 0 4 18.5V20M10 11a3.5 3.5 0 1 0 0-7 3.5 3.5 0 0 0 0 7M20 20v-1.5a3.5 3.5 0 0 0-2.5-3.35M15.5 4.15a3.5 3.5 0 0 1 0 6.7"
        }
        "calendar" => "M4 6h16v15H4zM4 10h16M8 3v4M16 3v4M8 14h2M14 14h2M8 17.5h2",
        "hourglass" => "M6 3h12M6 21h12M7 3v3l5 6-5 6v3M17 3v3l-5 6 5 6v3",
        "chart" => "M4 20V4M4 20h16M8.5 16v-5M13 16V8M17.5 16v-3",
        "shield" => "M12 3l8 3v6c0 4.5-3.4 8.2-8 9-4.6-.8-8-4.5-8-9V6zM9 12l2 2 4-4",
        "user" => "M12 12a4 4 0 1 0 0-8 4 4 0 0 0 0 8M4 21v-1a6 6 0 0 1 6-6h4a6 6 0 0 1 6 6v1",
        "info" => "M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18M12 11v5M12 8h.01",
        "upload" => "M12 15V4M7 9l5-5 5 5M4 15v5h16v-5",
        "search" => "M11 18a7 7 0 1 0 0-14 7 7 0 0 0 0 14M20 20l-4-4",
        "x" => "M6 6l12 12M18 6 6 18",
        "check" => "M5 12.5 10 17l9-10",
        "alert" => "M12 4 2.5 20h19zM12 10v4M12 17h.01",
        "next" => "M9 6l6 6-6 6",
        "back" => "M15 6l-6 6 6 6",
        "sort" => "M7 5v14M3.5 15.5 7 19l3.5-3.5M13 6h8M13 12h6M13 18h4",
        "down" => "M6 9l6 6 6-6",
        "sun" => {
            "M12 16a4 4 0 1 0 0-8 4 4 0 0 0 0 8M12 2v2M12 20v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2 12h2M20 12h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4"
        }
        "moon" => "M20 14.5A8 8 0 0 1 9.5 4 8 8 0 1 0 20 14.5",
        "logout" => "M15 4h4v16h-4M10 8l-4 4 4 4M6 12h10",
        "download" => "M12 4v11M7 10l5 5 5-5M4 20h16",
        "file" => "M6 3h8l4 4v14H6zM14 3v4h4M9 13h6M9 17h6",
        "plus" => "M12 5v14M5 12h14",
        "menu" => "M4 7h16M4 12h16M4 17h16",
        "lock" => "M6 11h12v10H6zM8 11V8a4 4 0 0 1 8 0v3",
        "bank" => "M3 9l9-5 9 5M5 10v8M9.5 10v8M14.5 10v8M19 10v8M3 21h18",
        "send" => "M21 3 10 14M21 3l-7 18-4-7-7-4z",
        "trash" => "M4 7h16M9 7V4h6v3M6.5 7l1 13h9l1-13M10.5 11v5M13.5 11v5",
        "undo" => "M9 14 4 9l5-5M4 9h11a5 5 0 0 1 0 10h-3",
        "refresh" => "M20 11a8 8 0 0 0-14.9-3M4 4v4h4M4 13a8 8 0 0 0 14.9 3M20 20v-4h-4",
        "globe" => {
            "M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18M3 12h18M12 3c2.5 2.7 3.8 5.7 3.8 9s-1.3 6.3-3.8 9c-2.5-2.7-3.8-5.7-3.8-9S9.5 5.7 12 3"
        }
        "command" => "M9 6a3 3 0 1 0-3 3h12a3 3 0 1 0-3-3v12a3 3 0 1 0 3-3H6a3 3 0 1 0 3 3z",
        "wallet" => "M4 7h15v13H4zM4 7l11-3v3M15 13.5h4",
        "eye" => "M2 12s3.5-7 10-7 10 7 10 7-3.5 7-10 7S2 12 2 12M12 15a3 3 0 1 0 0-6 3 3 0 0 0 0 6",
        "clock" => "M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18M12 7v5l3 2",
        "coins" => {
            "M12 8c4.4 0 8-1.3 8-3s-3.6-3-8-3-8 1.3-8 3 3.6 3 8 3M4 5v6c0 1.7 3.6 3 8 3s8-1.3 8-3V5M4 11v6c0 1.7 3.6 3 8 3s8-1.3 8-3v-6"
        }
        "building" => "M4 21V4h10v17M14 9h6v12M8 8h2M8 12h2M8 16h2M3 21h18",
        "spark" => "M12 3v4M12 17v4M3 12h4M17 12h4M5.6 5.6l2.8 2.8M15.6 15.6l2.8 2.8M5.6 18.4l2.8-2.8M15.6 8.4l2.8-2.8",
        _ => "M12 12h.01",
    }
}

#[component]
pub fn Icon(name: &'static str, #[prop(optional)] class: &'static str) -> impl IntoView {
    let class = if class.is_empty() { "h-5 w-5 shrink-0" } else { class };
    view! {
        <svg
            class=class
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            stroke-width="1.75"
            stroke-linecap="round"
            stroke-linejoin="round"
            aria-hidden="true"
        >
            <path d=icon_path(name)></path>
        </svg>
    }
}

/// The brand mark: the parts of a pay standing in a pay envelope, an envelope and a bar chart in one. The pocket is
/// white on the lining and violet on paper.
#[component]
pub fn Mark(#[prop(optional)] class: &'static str, #[prop(optional)] on_paper: bool) -> impl IntoView {
    let class = if class.is_empty() { "h-[30px] w-[30px] shrink-0" } else { class };
    let pocket = if on_paper { "var(--brand)" } else { "#fff" };
    view! {
        <svg class=class viewBox="0 0 16 16" aria-hidden="true">
            <path fill="#cbb1ec" d="M2 5h4v9H2z"></path>
            <path fill="#f191b5" d="M6 1h4v13H6z"></path>
            <path fill="#f4cd3a" d="M10 3h4v11h-4z"></path>
            <path fill=pocket d="M0 7l8 4.5L16 7v9H0z"></path>
        </svg>
    }
}

/// Grey shapes while something loads, in the places of a sheet: its title, a large amount where there is one, rows.
#[component]
pub fn Skeleton(#[prop(default = 3)] rows: usize, #[prop(optional)] cards: bool) -> impl IntoView {
    view! {
        <div class="sheet pad" aria-busy="true" aria-live="polite">
            <span class="sr-only">{t!("Loading", "جارٍ التحميل")}</span>
            <div class="skeleton h-3 w-40"></div>
            <div class="skeleton mt-3 h-7 w-64 max-w-full"></div>
            {cards
                .then(|| {
                    view! {
                        <div class="skeleton mt-10 h-14 w-96 max-w-full"></div>
                        <div class="skeleton mt-6 h-[30px]"></div>
                    }
                })}
            <div class="mt-8 space-y-4">
                {(0..rows).map(|_| view! { <div class="skeleton h-9"></div> }).collect_view()}
            </div>
        </div>
    }
}

/// Nothing to show yet, said kindly, with what to do next.
#[component]
pub fn Empty(
    title: &'static str,
    #[prop(optional)] body: &'static str,
    #[prop(default = "spark")] icon: &'static str,
    #[prop(optional)] children: Option<Children>,
) -> impl IntoView {
    view! {
        <div class="empty">
            <Icon name=icon class="mb-1 h-6 w-6 text-brand"/>
            <p class="font-semibold text-ink">{title}</p>
            {(!body.is_empty()).then(|| view! { <p class="small muted max-w-md">{body}</p> })}
            {children.map(|c| view! { <div class="mt-3">{c()}</div> })}
        </div>
    }
}

/// A failure, said plainly, with a way to try again. Errors are never swallowed: every failed load ends here.
#[component]
pub fn ErrorPanel(error: ApiError, #[prop(optional)] retry: Option<Callback<()>>) -> impl IntoView {
    let message = i18n::problem(&error);
    let code = error.code().to_owned();
    view! {
        <div role="alert" class="stop relative flex flex-col gap-3 sm:flex-row sm:items-center">
            <div class="flex items-start gap-3">
                <Icon name="alert" class="mt-0.5 h-5 w-5 shrink-0"/>
                <div>
                    <p class="font-semibold">{t!("This could not be loaded", "تعذر تحميل هذا")}</p>
                    <p class="text-ink" data-testid="error-message">{message}</p>
                    <p class="code mt-1">{code}</p>
                </div>
            </div>
            {retry
                .map(|r| {
                    view! {
                        <button class="btn btn-ghost sm:ms-auto" on:click=move |_| r.run(())>
                            <Icon name="refresh" class="h-4 w-4"/>
                            {t!("Try again", "حاول مرة أخرى")}
                        </button>
                    }
                })}
        </div>
    }
}

/// An error under a form, next to what can be done about it.
#[component]
pub fn FormError(error: RwSignal<Option<ApiError>>) -> impl IntoView {
    let shown = NodeRef::<leptos::html::Div>::new();
    // In a long form the refused field may be out of sight: it is marked and gets the focus.
    Effect::new(move |_| {
        let field = error.with(|e| e.as_ref().and_then(|e| e.field().map(str::to_owned)));
        if let Some(message) = shown.get() {
            crate::dom::point_at(&message, field.as_deref());
        }
    });
    move || {
        error.get().map(|e| {
            view! {
                <div node_ref=shown role="alert" class="stop form-error small flex items-start gap-2" data-testid="form-error">
                    <Icon name="alert" class="mt-0.5 h-4 w-4 shrink-0"/>
                    <div class="min-w-0">
                        <p class="font-medium">{i18n::problem(&e)}</p>
                        {
                            let lines = i18n::problem_lines(&e, 8);
                            let more = e.problems().len().saturating_sub(lines.len());
                            (!lines.is_empty()).then(|| view! {
                                <ul class="mt-1 list-disc space-y-0.5 ps-4 text-xs" data-testid="form-problems">
                                    {lines.into_iter().map(|l| view! { <li class="break-words">{l}</li> }).collect_view()}
                                    {(more > 0).then(|| view! { <li>{format!("{} {more} {}", t!("…and", "…و"), t!("more", "أخرى"))}</li> })}
                                </ul>
                            })
                        }
                    </div>
                </div>
            }
        })
    }
}

/// The head of a sheet: the title of the page with its actions. `data` for a title that is a name or a month.
#[component]
pub fn PageHeader(
    title: String,
    #[prop(optional, into)] subtitle: Option<String>,
    #[prop(optional, into)] eyebrow: Option<String>,
    #[prop(optional)] data: bool,
    #[prop(optional)] children: Option<Children>,
) -> impl IntoView {
    dom_title(&title);
    view! {
        <header class="head">
            <div class="min-w-0">
                {eyebrow.map(|e| view! { <p class="over mb-1">{e}</p> })}
                <h1 class=if data { "data break-words" } else { "" }>{title}</h1>
                {subtitle.map(|s| view! { <p class="muted mt-1 max-w-3xl">{s}</p> })}
            </div>
            {children.map(|c| view! { <div class="flex flex-wrap items-center gap-2">{c()}</div> })}
        </header>
    }
}

pub fn dom_title(title: &str) {
    crate::dom::set_title(&format!("{title} · {}", t!("Ratib", "راتب")));
}

pub fn status_label(s: api::Status) -> &'static str {
    match s {
        api::Status::Draft => t!("Draft", "مسودة"),
        api::Status::Calculated => t!("Calculated", "محتسب"),
        api::Status::InReview => t!("In review", "قيد المراجعة"),
        api::Status::Approved => t!("Approved", "معتمد"),
        api::Status::Paid => t!("Paid", "مدفوع"),
        api::Status::Locked => t!("Locked", "مقفل"),
    }
}

/// The state of a run or payslip as a coloured chip: always with its word, never by colour alone.
#[component]
pub fn StatusChip(status: api::Status) -> impl IntoView {
    let (tone, icon) = match status {
        api::Status::Draft => ("chip", ""),
        api::Status::Calculated => ("chip chip-info", ""),
        api::Status::InReview => ("chip chip-warn", ""),
        api::Status::Approved => ("chip chip-signed", "check"),
        api::Status::Paid => ("chip chip-ok", "check"),
        api::Status::Locked => ("chip chip-ink", "lock"),
    };
    view! {
        <span class=tone data-status=status.as_str()>
            {(!icon.is_empty()).then(|| view! { <Icon name=icon class="h-3 w-3"/> })}
            {status_label(status)}
        </span>
    }
}

/// A chip for the API's free-text states ("pending", "approved", "error", ...).
#[component]
pub fn StateChip(state: String) -> impl IntoView {
    if let Some(status) = api::Status::ALL.into_iter().find(|s| s.as_str() == state) {
        return view! { <StatusChip status=status/> }.into_any();
    }
    let (tone, label) = match state.as_str() {
        "pending" | "queued" | "running" => ("chip chip-warn", t!("Pending", "قيد الانتظار")),
        "approved" => ("chip chip-ok", t!("Approved", "موافق عليه")),
        "rejected" => ("chip chip-danger", t!("Rejected", "مرفوض")),
        "cancelled" => ("chip", t!("Cancelled", "ملغى")),
        "withdrawn" => ("chip", t!("Withdrawn", "مسحوب")),
        "done" | "applied" => ("chip chip-ok", t!("Done", "تم")),
        "failed" => ("chip chip-danger", t!("Failed", "فشل")),
        "error" => ("chip chip-danger", t!("Error", "خطأ")),
        "warning" => ("chip chip-warn", t!("Warning", "تنبيه")),
        "info" => ("chip chip-info", t!("Note", "ملاحظة")),
        _ => ("chip", ""),
    };
    let text = if label.is_empty() { state.replace('_', " ") } else { label.to_owned() };
    view! { <span class=tone data-state=state>{text}</span> }.into_any()
}

/// An amount of money, with tabular digits and the currency in the page's language.
#[component]
pub fn Money(#[prop(into)] raw: String, #[prop(optional)] class: &'static str) -> impl IntoView {
    let negative = fmt::is_negative(&raw);
    let class = format!("num {}{}", if negative { "text-danger " } else { "" }, class);
    view! { <span class=class>{Shown(&fmt::money(lang(), &raw))}</span> }
}

/// An amount without its currency, for a column that says it once.
#[component]
pub fn Bare(#[prop(into)] raw: String) -> impl IntoView {
    let class = if fmt::is_negative(&raw) { "num text-danger" } else { "num" };
    view! { <span class=class>{fmt::amount(&raw)}</span> }
}

/// A field to look for something, with its glass.
#[component]
pub fn SearchField(
    value: RwSignal<String>,
    placeholder: &'static str,
    label: &'static str,
    #[prop(optional)] testid: &'static str,
    #[prop(optional)] class: &'static str,
) -> impl IntoView {
    view! {
        <div class=format!("relative {class}")>
            <Icon name="search" class="pointer-events-none absolute start-3 top-1/2 h-4 w-4 -translate-y-1/2 text-ink-3"/>
            <input
                class="field !ps-9"
                type="search"
                placeholder=placeholder
                aria-label=label
                data-testid=testid
                prop:value=move || value.get()
                on:input=move |ev| value.set(event_target_value(&ev))
            />
        </div>
    }
}

/// A figure in a line of facts: the number, and below it what it counts.
#[component]
pub fn Stat(
    label: &'static str,
    #[prop(into)] value: String,
    #[prop(optional, into)] hint: Option<String>,
    #[prop(optional)] testid: &'static str,
) -> impl IntoView {
    view! {
        <div data-testid=testid>
            <dd class="num">{Shown(&value)}</dd>
            <dt>{label}{hint.map(|h| view! { " · " {h} })}</dt>
        </div>
    }
}

/// What everything over the page needs for the keyboard: the focus goes into it when it opens (the element has this
/// `id`), Tab stays inside, Escape closes it, and afterwards the focus is back where it was.
pub fn over_page(open: Signal<bool>, id: &'static str, close: impl Fn() + 'static) {
    let before = StoredValue::new_local(None::<web_sys::HtmlElement>);
    Effect::new(move |was: Option<bool>| {
        let now = open.get();
        if now && was != Some(true) {
            before.set_value(crate::dom::focused());
            crate::dom::over_push(id);
            // As soon as it is on the page, which is before the next key arrives: a timer would come after the keys of
            // somebody who types on after Ctrl+K.
            leptos::task::spawn_local(async move {
                for _ in 0..3 {
                    if crate::dom::focus_into(id) {
                        return;
                    }
                    leptos::task::tick().await;
                }
                gloo_timers::future::TimeoutFuture::new(0).await;
                crate::dom::focus_into(id);
            });
        } else if !now && was == Some(true) {
            crate::dom::over_pop(id);
            if let Some(Some(e)) = before.try_update_value(Option::take) {
                let _ = e.focus();
            }
        }
        now
    });
    let close = StoredValue::new_local(close);
    let back = window_event_listener(leptos::ev::popstate, move |_| {
        if open.get_untracked() && !crate::dom::over_here(id) {
            close.with_value(|c| c());
        }
    });
    on_cleanup(move || back.remove());
    let keys = window_event_listener(leptos::ev::keydown, move |ev| {
        if !open.get_untracked() || ev.default_prevented() {
            return;
        }
        if ev.key() == "Escape" {
            ev.prevent_default();
            close.with_value(|c| c());
        } else {
            crate::dom::keep_tab_inside(id, &ev);
        }
    });
    on_cleanup(move || keys.remove());
}

/// Does something each time a dialog opens: what was typed for one person must not wait there for the next.
pub fn on_open(open: RwSignal<bool>, reset: impl Fn() + 'static) {
    Effect::new(move |_| {
        if open.get() {
            reset();
        }
    });
}

/// Whether the window is at least this wide, also while its width changes.
pub fn at_least(px: u32) -> Signal<bool> {
    let now = move || crate::dom::matches(&format!("(min-width: {px}px)"));
    let wide = RwSignal::new(now());
    let resize = window_event_listener(leptos::ev::resize, move |_| {
        let now = now();
        if wide.get_untracked() != now {
            wide.set(now);
        }
    });
    on_cleanup(move || resize.remove());
    wide.into()
}

/// A dialog over the page. Escape and the backdrop close it; focus goes to the first field and stays inside.
#[component]
pub fn Modal(
    open: RwSignal<bool>,
    #[prop(into)] title: Signal<String>,
    #[prop(optional)] wide: bool,
    #[prop(optional)] testid: &'static str,
    children: ChildrenFn,
) -> impl IntoView {
    let children = StoredValue::new(children);
    over_page(open.into(), "dialog", move || open.set(false));
    // Closes only when the press began on the backdrop too: selecting text may end outside of the dialog.
    let pressed = StoredValue::new(false);
    // At the end of the page, so that no sheet cuts it or lies over it.
    view! {
        <Portal>
            {move || {
                open.get().then(|| {
                    let width = if wide { "max-w-2xl" } else { "max-w-lg" };
                    view! {
                        <div
                            class="scrim z-50 flex items-end justify-center sm:items-center sm:p-6"
                            on:mousedown=move |ev| pressed.set_value(ev.target() == ev.current_target())
                            on:click=move |_| if pressed.get_value() { open.set(false) }
                        >
                            <div
                                id="dialog"
                                tabindex="-1"
                                role="dialog"
                                aria-modal="true"
                                aria-labelledby="modal-title"
                                data-testid=testid
                                class=format!("dialog sheet rise max-h-[92dvh] w-full {width} overflow-y-auto px-5 pb-5 pt-5 shadow-over outline-none sm:px-7 sm:pt-6")
                                on:click=|ev| ev.stop_propagation()
                            >
                                <div class="mb-4 flex items-start justify-between gap-4">
                                    <h2 id="modal-title">{move || title.get()}</h2>
                                    <button class="btn-icon -me-2 -mt-2" aria-label=t!("Close", "إغلاق") on:click=move |_| open.set(false)>
                                        <Icon name="x" class="h-5 w-5"/>
                                    </button>
                                </div>
                                {children.with_value(|c| c())}
                            </div>
                        </div>
                    }
                })
            }}
        </Portal>
    }
}

/// Tabs as links (the tab is in the address, so it survives a reload and a language switch). They never scroll: on a
/// phone they are an even grid, one row up to six, else four in a row.
#[component]
pub fn Tabs(
    tabs: Vec<(&'static str, &'static str)>,
    current: Signal<String>,
    #[prop(into)] base: String,
) -> impl IntoView {
    let cols = if tabs.len() > 6 { 4 } else { tabs.len() };
    view! {
        <nav class="tabs" style=format!("--cols:{cols}") aria-label=t!("Sections", "الأقسام")>
            {tabs
                .into_iter()
                .map(|(key, label)| {
                    let href = i18n::href(&format!("{base}?tab={key}"));
                    view! {
                        <a
                            href=href
                            class="tab"
                            data-testid=format!("tab-{key}")
                            aria-current=move || (current.get() == key).then_some("page")
                        >
                            <Icon name=tab_icon(key) class="h-[19px] w-[19px] shrink-0"/>
                            <span>{label}</span>
                        </a>
                    }
                })
                .collect_view()}
        </nav>
    }
}

// Toasts ------------------------------------------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
pub struct Toast {
    pub id: u64,
    pub ok: bool,
    pub text: String,
}

#[derive(Clone, Copy)]
pub struct Toasts {
    list: RwSignal<Vec<Toast>>,
    next: RwSignal<u64>,
}

impl Toasts {
    pub fn new() -> Self {
        Self { list: RwSignal::new(Vec::new()), next: RwSignal::new(1) }
    }

    fn push(self, ok: bool, text: String) {
        let id = self.next.get_untracked();
        self.next.set(id + 1);
        self.list.update(|l| {
            l.push(Toast { id, ok, text });
            if l.len() > 4 {
                l.remove(0);
            }
        });
        leptos::task::spawn_local(async move {
            gloo_timers::future::TimeoutFuture::new(if ok { 4_000 } else { 8_000 }).await;
            self.list.update(|l| l.retain(|t| t.id != id));
        });
    }
}

impl Toasts {
    pub fn ok(self, text: impl Into<String>) {
        self.push(true, text.into());
    }

    /// A failure, in words; it stays longer than a success.
    pub fn error(self, err: &ApiError) {
        self.push(false, i18n::problem(err));
    }

    /// A failure in the browser itself (a file that cannot be read or saved).
    pub fn fail(self, text: impl Into<String>) {
        self.push(false, text.into());
    }
}

/// The toasts of the app. Take the handle while the component is made: inside an async block there is no owner to
/// find the context from.
pub fn use_toasts() -> Toasts {
    expect_context::<Toasts>()
}

#[component]
pub fn ToastHost() -> impl IntoView {
    let toasts = expect_context::<Toasts>();
    view! {
        <div class="pointer-events-none fixed inset-x-0 bottom-20 z-[60] flex flex-col items-center gap-2 px-4 sm:items-end xl:bottom-6" aria-live="polite">
            <For each=move || toasts.list.get() key=|t| t.id let:toast>
                <div
                    class=if toast.ok { "toast" } else { "toast toast-error" }
                    role=if toast.ok { "status" } else { "alert" }
                    data-testid=if toast.ok { "toast" } else { "toast-error" }
                >
                    <Icon name=if toast.ok { "check" } else { "alert" } class="h-4 w-4 shrink-0"/>
                    <span>{toast.text.clone()}</span>
                    <button
                        class="on-lining ms-auto grid h-6 w-6 shrink-0 place-items-center"
                        aria-label=t!("Dismiss", "إخفاء")
                        on:click=move |_| toasts.list.update(|l| l.retain(|t| t.id != toast.id))
                    >
                        <Icon name="x" class="h-4 w-4"/>
                    </button>
                </div>
            </For>
        </div>
    }
}

/// A short "x ago"-free date and time in the page's language.
pub fn when(raw: &str) -> String {
    fmt::moment(lang(), raw)
}

/// A day ("14 Dec 2026") in the page's language.
pub fn day(raw: &str) -> String {
    fmt::day(lang(), raw)
}

pub fn period(raw: &str) -> String {
    fmt::period(lang(), raw)
}

pub fn money(raw: &str) -> String {
    fmt::money(lang(), raw)
}

/// Grey rows inside a sheet that is already there.
#[component]
pub fn SkeletonRows(#[prop(default = 3)] rows: usize) -> impl IntoView {
    view! {
        <div class="space-y-4 py-4" aria-busy="true" aria-live="polite">
            <span class="sr-only">{t!("Loading", "جارٍ التحميل")}</span>
            {(0..rows).map(|_| view! { <div class="skeleton h-8"></div> }).collect_view()}
        </div>
    }
}

/// A formatted amount, with its currency set smaller and lighter: the digits are what people read.
#[allow(non_snake_case)]
pub fn Shown(text: &str) -> AnyView {
    match fmt::split_currency(text) {
        Some((currency, digits, true)) => {
            view! { <span class="cur">{currency.to_owned()}</span> " " <span class="d">{digits.to_owned()}</span> }
                .into_any()
        }
        Some((currency, digits, false)) => {
            view! { <span class="d">{digits.to_owned()}</span> " " <span class="cur">{currency.to_owned()}</span> }
                .into_any()
        }
        None => text.to_owned().into_any(),
    }
}

/// The letters on a person's face: the first letters of their first two names, past the article of a family name
/// ("Al Nuaimi", or its two letters in Arabic).
pub fn initials(name: &str) -> String {
    let words: Vec<&str> = name
        .split_whitespace()
        .filter(|w| !matches!(*w, "Al" | "El"))
        .map(|w| w.strip_prefix("\u{627}\u{644}").filter(|rest| rest.chars().count() > 1).unwrap_or(w))
        .collect();
    let letters = words.iter().filter_map(|w| w.chars().next()).filter(|c| c.is_alphabetic()).take(2);
    // Two Arabic letters would join into a word that is not there: they stand apart.
    letters.fold(String::new(), |mut all, c| {
        if !all.is_empty() && !c.is_ascii() {
            all.push('\u{200c}');
        }
        all.push(c);
        all
    })
}

/// A person in a list: their letters, their name, and a second line.
#[component]
pub fn Face(#[prop(into)] name: String) -> impl IntoView {
    view! { <span class="face" aria-hidden="true">{initials(&name)}</span> }
}

/// A rubber stamp. It is decoration: the same fact stands beside it in plain text.
#[component]
pub fn Stamp(text: &'static str, #[prop(optional)] class: &'static str) -> impl IntoView {
    view! { <span class=format!("stamp stamp-in {class}") aria-hidden="true">{text}</span> }
}

/// The spinner of a working button: it stands where the icon was, so the button keeps its width.
#[component]
pub fn Spinner() -> impl IntoView {
    view! { <span class="h-4 w-4 shrink-0 animate-spin rounded-full border-2 border-current border-t-transparent" aria-hidden="true"></span> }
}

/// The icon of a tab, shown above its name on a phone.
pub fn tab_icon(key: &str) -> &'static str {
    match key {
        "home" => "home",
        "overview" => "user",
        "payslips" | "register" | "contracts" => "file",
        "leave" | "calendar" => "calendar",
        "letters" => "send",
        "gratuity" => "hourglass",
        "exit" => "logout",
        "team" => "people",
        "inputs" | "provisions" => "coins",
        "requests" => "clock",
        "holidays" => "sun",
        "cost" => "chart",
        "journal" => "wallet",
        "wps" => "bank",
        _ => "info",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_face_shows_the_names_not_the_article() {
        assert_eq!(initials("Shamma Al Nuaimi"), "SN");
        assert_eq!(initials("Omar Haddad"), "OH");
        assert_eq!(initials("Ali"), "A");
        assert_eq!(
            initials("\u{633}\u{639}\u{64a}\u{62f} \u{627}\u{644}\u{645}\u{632}\u{631}"),
            "\u{633}\u{200c}\u{645}"
        );
    }
}
