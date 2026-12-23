//! "How was this worked out?" Every number on a payslip carries a small tree: what it is, the formula with the
//! numbers filled in, the numbers that went in (each a tree again), and the rule with its source. The lilac copy
//! shows one level at a time; any input can be opened in turn, and the trail leads back.

use super::{Icon, Shown};
use crate::api;
use crate::format as fmt;
use crate::i18n::{self, lang};
use crate::plural::{Counted, measured};
use crate::t;
use leptos::portal::Portal;
use leptos::prelude::*;

/// A value with its unit, as people read it.
pub fn value(e: &api::Explain) -> String {
    let unit = e.unit.as_str();
    match unit {
        "aed" => fmt::exact_money(lang(), &e.value),
        "rate" => fmt::rate(&e.value),
        "date" => e.date.as_deref().map(|d| fmt::day(lang(), d)).unwrap_or_else(|| e.value.clone()),
        "days" => measured(&e.value, Counted::Day),
        "hours" => measured(&e.value, Counted::Hour),
        "years" => measured(&e.value, Counted::Year),
        _ => fmt::number(&e.value),
    }
}

/// The value of a rule in words ("30 days", "25%"); explanations saved before the API sent words have only the raw one.
pub fn rule_value(rule: &api::RuleRef) -> String {
    let words = i18n::text(&rule.value_text);
    if words.trim().is_empty() { rule.value.clone() } else { words }
}

pub fn verification(status: api::Verification) -> (&'static str, &'static str) {
    match status {
        api::Verification::Verified => ("chip chip-ok", t!("Checked against the source", "تم التحقق من المصدر")),
        api::Verification::Likely => ("chip chip-info", t!("Very likely; check the source", "مرجح جدًا؛ راجع المصدر")),
        api::Verification::Unverified => ("chip chip-warn", t!("Not verified", "غير متحقق منه")),
        api::Verification::Policy => ("chip", t!("Company policy", "سياسة الشركة")),
    }
}

fn node(root: &api::Explain, path: &[usize]) -> api::Explain {
    let mut at = root;
    for i in path {
        match at.inputs.get(*i) {
            Some(n) => at = n,
            None => break,
        }
    }
    at.clone()
}

/// The explanation of one number on lilac paper, over the page: at the end of a wide screen, from below on a phone.
/// `root` is None when it is closed.
#[component]
pub fn ExplainDrawer(root: RwSignal<Option<api::Explain>>) -> impl IntoView {
    let path = RwSignal::new(Vec::<usize>::new());
    Effect::new(move |_| {
        root.track();
        path.set(Vec::new());
    });
    let close = move || root.set(None);
    let open = Memo::new(move |_| root.with(Option::is_some));
    super::over_page(open.into(), "explain", close);
    // A step deeper replaces the button that was pressed: the focus stays in the drawer.
    Effect::new(move |_| {
        path.track();
        if open.get_untracked() {
            crate::dom::focus("explain");
        }
    });
    view! {
        <Portal>
            {move || {
                root.get().map(|r| {
                    view! {
                        <div class="scrim z-50" on:click=move |_| close()></div>
                        <aside
                            id="explain"
                            tabindex="-1"
                            role="dialog"
                            aria-modal="true"
                            aria-labelledby="explain-title"
                            data-testid="explain"
                            class="piece copy-lilac tear-start why why-over drawer-in"
                        >
                            <Why root=r path=path close=Callback::new(move |()| close())/>
                        </aside>
                    }
                })
            }}
        </Portal>
    }
}

/// The same explanation as the lilac copy beside a white sheet. It is a part of the page, not a dialog: the focus stays
/// free, and Escape folds it and gives the focus back to the amount.
#[component]
pub fn ExplainBeside(root: RwSignal<Option<api::Explain>>) -> impl IntoView {
    let path = RwSignal::new(Vec::<usize>::new());
    let from = StoredValue::new_local(None::<web_sys::HtmlElement>);
    let inside = || {
        let focused = crate::dom::focused()?;
        focused.closest("#explain").ok().flatten()
    };
    Effect::new(move |_| {
        root.track();
        path.set(Vec::new());
        if inside().is_none() {
            from.set_value(crate::dom::focused());
        }
    });
    let close = move || {
        root.set(None);
        if let Some(Some(e)) = from.try_get_value() {
            let _ = e.focus();
        }
    };
    let keys = window_event_listener(leptos::ev::keydown, move |ev| {
        if ev.key() == "Escape" && !ev.default_prevented() && root.with_untracked(Option::is_some) {
            ev.prevent_default();
            close();
        }
    });
    on_cleanup(move || keys.remove());
    Effect::new(move |_| {
        // A step deeper replaces the button that was pressed.
        if !path.get().is_empty() || inside().is_some() {
            crate::dom::focus("explain");
        }
    });
    move || {
        root.get().map(|r| {
            view! {
                <aside
                    id="explain"
                    tabindex="-1"
                    aria-labelledby="explain-title"
                    data-testid="explain"
                    class="piece copy-lilac tear-start why why-side copy-out outline-none"
                >
                    <Why root=r path=path close=Callback::new(move |()| close())/>
                </aside>
            }
        })
    }
}

/// What stands on the lilac copy: the trail, the number, its formula, what went in, and the rule with its source.
#[component]
fn Why(root: api::Explain, path: RwSignal<Vec<usize>>, close: Callback<()>) -> impl IntoView {
    let r = StoredValue::new(root);
    view! {
        <div class="why-in">
            <span class="grip" aria-hidden="true"></span>
            <div class="flex items-start justify-between gap-3">
                <p class="text-[1.0625rem] font-bold text-brand">{t!("How this was worked out", "كيف تم احتساب هذا")}</p>
                <button
                    class="btn-icon -me-2 -mt-2"
                    aria-label=t!("Close", "إغلاق")
                    data-testid="explain-close"
                    on:click=move |_| close.run(())
                >
                    <Icon name="x" class="h-[18px] w-[18px]"/>
                </button>
            </div>
            <nav class="small muted mt-1 flex flex-wrap items-center gap-x-1.5 gap-y-1" class:hidden=move || path.with(Vec::is_empty) aria-label=t!("Trail", "المسار")>
                {move || {
                    let p = path.get();
                    let root = r.get_value();
                    let mut crumbs = vec![(0usize, i18n::text(&root.label))];
                    let mut at = &root;
                    for (depth, i) in p.iter().enumerate() {
                        if let Some(n) = at.inputs.get(*i) {
                            crumbs.push((depth + 1, i18n::text(&n.label)));
                            at = n;
                        }
                    }
                    let last = crumbs.len() - 1;
                    crumbs
                        .into_iter()
                        .map(|(depth, label)| {
                            let current = depth == last;
                            view! {
                                {(depth > 0).then(|| view! { <span class="flip inline-block" aria-hidden="true">"›"</span> })}
                                <button
                                    class=if current { "text-start text-ink" } else { "explainable !font-medium text-start" }
                                    disabled=current
                                    on:click=move |_| path.update(|p| p.truncate(depth))
                                >
                                    {label}
                                </button>
                            }
                        })
                        .collect_view()
                }}
            </nav>
            {move || {
                let n = node(&r.get_value(), &path.get());
                let inputs = n.inputs.clone();
                view! {
                    <h2 id="explain-title" class="mt-5">{i18n::text(&n.label)}</h2>
                    <p class="amount num mb-[18px] mt-2" style="--as:2.25rem" data-testid="explain-value">{Shown(&value(&n))}</p>
                    {n.formula.as_ref().map(|f| {
                        view! {
                            <p class="label">{t!("Formula", "المعادلة")}</p>
                            <p class="formula num" data-testid="explain-formula" dir="ltr">{fmt::formula(&i18n::text(f))}</p>
                        }
                    })}
                    {(!inputs.is_empty()).then(|| {
                        view! {
                            <p class="label mb-1 mt-5">{t!("Made of", "يتكون من")}</p>
                            <ul class="made-of">
                                {inputs
                                    .iter()
                                    .enumerate()
                                    .map(|(i, input)| {
                                        let deeper = !input.inputs.is_empty() || input.formula.is_some() || input.rule.is_some();
                                        let label = i18n::text(&input.label);
                                        let shown = value(input);
                                        view! {
                                            <li>
                                                <button disabled=!deeper data-testid="explain-input" class="disabled:cursor-default" on:click=move |_| path.update(|p| p.push(i))>
                                                    <span>{label}</span>
                                                    <span class="flex shrink-0 items-center gap-1.5">
                                                        <span class=if deeper { "num explainable" } else { "num font-semibold" }>{Shown(&shown)}</span>
                                                        {deeper.then(|| view! { <Icon name="next" class="flip h-[15px] w-[15px]"/> })}
                                                    </span>
                                                </button>
                                            </li>
                                        }
                                    })
                                    .collect_view()}
                            </ul>
                        }
                    })}
                    {n.note.as_ref().map(|note| view! { <p class="note mt-3.5">{i18n::text(note)}</p> })}
                    {n.rule.as_ref().map(|rule| {
                        let (tone, label) = verification(rule.source.status);
                        let source = match lang() {
                            i18n::Lang::En => rule.source.en.clone(),
                            i18n::Lang::Ar => rule.source.ar.clone(),
                        };
                        view! {
                            <div class="mt-[18px] border-t-2 border-brand pt-3" data-testid="explain-rule">
                                <p class="label !mb-0.5">{t!("Rule", "القاعدة")}</p>
                                <p class="flex justify-between gap-3.5 font-semibold">
                                    <span>{i18n::text(&rule.label)}</span>
                                    <span class="num d">{rule_value(rule)}</span>
                                </p>
                                <p class="small muted mb-2 mt-1">{source}</p>
                                <div class="flex flex-wrap items-center gap-x-3 gap-y-2">
                                    <span class=tone>{label}</span>
                                    {rule.source.url.clone().map(|u| {
                                        view! {
                                            <a class="link small" href=u target="_blank" rel="noopener noreferrer">{t!("Read the source", "اقرأ المصدر")}</a>
                                        }
                                    })}
                                    <span class="code break-all" dir="ltr">{format!("{} · {}", rule.set, rule.path)}</span>
                                </div>
                            </div>
                        }
                    })}
                }
            }}
            <p class="muted mt-5 text-xs">
                {t!("Explanations follow UAE rules as the app reads them. They are not legal advice.", "تتبع الشروح قواعد دولة الإمارات كما يفهمها التطبيق، وهي ليست استشارة قانونية.")}
            </p>
        </div>
    }
}

/// A number that opens its explanation when clicked.
#[component]
pub fn Explained(
    explain: api::Explain,
    open: RwSignal<Option<api::Explain>>,
    #[prop(into)] text: String,
    #[prop(optional)] class: &'static str,
) -> impl IntoView {
    let explain = StoredValue::new(explain);
    let label = format!(
        "{}: {}",
        t!("How was this worked out", "كيف تم احتساب هذا"),
        explain.with_value(|e| i18n::text(&e.label))
    );
    // The amount whose explanation is open stays marked.
    let mine = Memo::new(move |_| open.with(|o| explain.with_value(|e| o.as_ref() == Some(e))));
    view! {
        <button
            class=format!("explainable num {class}")
            aria-label=label
            aria-expanded=move || mine.get().to_string()
            title=t!("How was this worked out?", "كيف تم احتساب هذا؟")
            data-testid="explainable"
            on:click=move |_| open.set(Some(explain.get_value()))
        >
            {Shown(&text)}
        </button>
    }
}
