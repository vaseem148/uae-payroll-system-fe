//! The command palette (Ctrl+K or ⌘K): go anywhere, find a person (HR, finance, auditors), switch the language or the
//! theme, sign out, by typing.

use super::Icon;
use crate::api::{self, ApiError};
use crate::i18n::{self, lang};
use crate::session::{Area, use_session};
use crate::t;
use leptos::prelude::*;
use leptos_router::NavigateOptions;
use leptos_router::hooks::{use_location, use_navigate};

#[derive(Clone, Copy)]
pub struct Palette {
    pub open: RwSignal<bool>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    Go(String),
    SwitchLanguage,
    ToggleTheme,
    SignOut,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Command {
    pub label: String,
    /// Extra words that find the command (English, so "payroll" also finds it on Arabic pages).
    pub words: &'static str,
    pub icon: &'static str,
    /// The number of a person, at the end of the row.
    pub code: String,
    pub action: Action,
}

pub fn area_label(a: Area) -> &'static str {
    match a {
        Area::Dashboard => t!("Dashboard", "لوحة المعلومات"),
        Area::Runs => t!("Payroll runs", "مسيرات الرواتب"),
        Area::Employees => t!("Employees", "الموظفون"),
        Area::Leave => t!("Leave", "الإجازات"),
        Area::Eos => t!("End of service", "نهاية الخدمة"),
        Area::Reports => t!("Reports", "التقارير"),
        Area::Imports => t!("Imports", "الاستيراد"),
        Area::Audit => t!("Audit log", "سجل التدقيق"),
        Area::Portal => t!("My pay", "راتبي"),
    }
}

/// The name of an area for this person: whoever only has the portal sees the leave of a team there, and has a page
/// "Leave" of their own.
pub fn area_name(a: Area, staff: bool) -> &'static str {
    if a == Area::Leave && !staff { t!("Team calendar", "تقويم الفريق") } else { area_label(a) }
}

fn area_words(a: Area) -> &'static str {
    match a {
        Area::Dashboard => "home dashboard overview",
        Area::Runs => "payroll runs month calculate approve wps",
        Area::Employees => "employees people staff contracts",
        Area::Leave => "leave holidays calendar approvals",
        Area::Eos => "end of service gratuity eos settlement",
        Area::Reports => "reports register cost provisions journal",
        Area::Imports => "imports csv overtime items",
        Area::Audit => "audit log history",
        Area::Portal => "my pay payslips portal letters",
    }
}

/// Finds commands by any word of their label or keywords, in any order.
pub fn matches(c: &Command, query: &str) -> bool {
    let hay = format!("{} {}", c.label.to_lowercase(), c.words);
    query.split_whitespace().all(|w| hay.contains(&w.to_lowercase()))
}

#[component]
pub fn PaletteHost(toggle_theme: Callback<()>, sign_out: Callback<()>) -> impl IntoView {
    let palette = expect_context::<Palette>();
    let session = use_session();
    let navigate = use_navigate();
    let location = use_location();
    let query = RwSignal::new(String::new());
    let selected = RwSignal::new(0usize);

    let commands = Memo::new(move |_| {
        let mut list = Vec::new();
        session.me.with(|m| {
            if let Some(me) = m {
                let team = me.employee.as_ref().map(|e| e.team_size).unwrap_or(0);
                for a in Area::ALL {
                    if a.allowed(&me.roles, me.employee.is_some(), team) {
                        list.push(Command {
                            label: area_name(a, session.staff()).to_owned(),
                            words: area_words(a),
                            icon: a.icon(),
                            code: String::new(),
                            action: Action::Go(a.path().to_owned()),
                        });
                    }
                }
            }
        });
        list.push(Command {
            label: t!("About Ratib and its rules", "عن راتب وقواعده").to_owned(),
            words: "about rules sources legal",
            icon: "info",
            code: String::new(),
            action: Action::Go("/about".into()),
        });
        list.push(Command {
            label: format!("{} {}", t!("Switch to", "التبديل إلى"), lang().other().name()),
            words: "language arabic english switch",
            icon: "globe",
            code: String::new(),
            action: Action::SwitchLanguage,
        });
        list.push(Command {
            label: t!("Light or dark theme", "المظهر الفاتح أو الداكن").to_owned(),
            words: "theme dark light mode",
            icon: "moon",
            code: String::new(),
            action: Action::ToggleTheme,
        });
        list.push(Command {
            label: t!("Sign out", "تسجيل الخروج").to_owned(),
            words: "sign out logout",
            icon: "logout",
            code: String::new(),
            action: Action::SignOut,
        });
        list
    });
    // People by name, number or job title, for the roles that see everybody, once two letters are typed.
    let people = RwSignal::new(Vec::<Command>::new());
    let people_error = RwSignal::new(None::<ApiError>);
    let asked = StoredValue::new(0u32);
    Effect::new(move |_| {
        let q = query.get().trim().to_owned();
        let wanted = palette.open.get() && q.chars().count() >= 2 && session.staff();
        asked.update_value(|n| *n += 1);
        let turn = asked.get_value();
        // The people found for other letters go at once: Enter must not open one of them.
        people.set(Vec::new());
        people_error.set(None);
        if !wanted {
            return;
        }
        leptos::task::spawn_local(async move {
            gloo_timers::future::TimeoutFuture::new(200).await;
            if asked.try_get_value() != Some(turn) {
                return;
            }
            let query =
                api::GetEmployeesQuery { q: Some(q), branch: None, department: None, status: Some("all".into()) };
            let found = api::get_employees(&query).await;
            if asked.try_get_value() != Some(turn) {
                return;
            }
            match found {
                Ok(list) => {
                    people_error.set(None);
                    people.set(
                        list.into_iter()
                            .take(6)
                            .map(|e| Command {
                                label: format!("{} · {}", i18n::text(&e.name), i18n::text(&e.job_title)),
                                words: "",
                                icon: "user",
                                code: e.employee_no,
                                action: Action::Go(format!("/employees/{}", e.id)),
                            })
                            .collect(),
                    );
                }
                Err(e) => {
                    people.set(Vec::new());
                    people_error.set(Some(e));
                }
            }
        });
    });
    let shown = Memo::new(move |_| {
        let q = query.get();
        let mut list = commands.get().into_iter().filter(|c| matches(c, &q)).collect::<Vec<_>>();
        list.extend(people.get());
        list
    });

    // The address takes the place of the palette's own entry in the history.
    let over_it = || NavigateOptions { replace: crate::dom::over_here("palette"), ..Default::default() };
    let run = {
        let navigate = navigate.clone();
        move |c: Command| {
            palette.open.set(false);
            query.set(String::new());
            match c.action {
                Action::Go(path) => navigate(&i18n::href(&path), over_it()),
                Action::SwitchLanguage => {
                    let to = i18n::switch_href(&location.pathname.get_untracked(), &location.search.get_untracked());
                    navigate(&to, over_it());
                }
                Action::ToggleTheme => toggle_theme.run(()),
                Action::SignOut => sign_out.run(()),
            }
        }
    };
    let run = StoredValue::new_local(run);

    super::on_open(palette.open, move || selected.set(0));
    super::over_page(palette.open.into(), "palette", move || palette.open.set(false));

    move || {
        palette.open.get().then(|| {
            view! {
                <div class="scrim z-[70] flex items-start justify-center px-3 pt-[9vh] sm:px-4 sm:pt-[12vh]" on:click=move |_| palette.open.set(false)>
                    <div
                        id="palette"
                        role="dialog"
                        aria-modal="true"
                        aria-label=t!("Command palette", "لوحة الأوامر")
                        data-testid="palette"
                        class="sheet rise w-full max-w-xl overflow-hidden !shadow-over"
                        on:click=|ev| ev.stop_propagation()
                    >
                        <div class="flex items-center gap-3 border-b-2 border-brand px-[18px]">
                            <Icon name="search" class="h-5 w-5 shrink-0 text-ink-2"/>
                            <input
                                id="palette-input"
                                class="h-14 w-full bg-transparent text-[1.0625rem] font-medium text-ink outline-none placeholder:text-ink-3"
                                placeholder=move || if session.staff() { t!("Go to a page or a person…", "انتقل إلى صفحة أو شخص…") } else { t!("Go to, switch, sign out…", "انتقل إلى، بدّل، اخرج…") }
                                aria-label=t!("Search commands", "ابحث في الأوامر")
                                autocomplete="off"
                                prop:value=move || query.get()
                                on:input=move |ev| {
                                    query.set(event_target_value(&ev));
                                    selected.set(0);
                                }
                                on:keydown=move |ev| {
                                    let count = shown.with_untracked(Vec::len);
                                    match ev.key().as_str() {
                                        "ArrowDown" => {
                                            ev.prevent_default();
                                            if count > 0 {
                                                selected.update(|s| *s = (*s + 1) % count);
                                            }
                                        }
                                        "ArrowUp" => {
                                            ev.prevent_default();
                                            if count > 0 {
                                                selected.update(|s| *s = (*s + count - 1) % count);
                                            }
                                        }
                                        "Enter" => {
                                            ev.prevent_default();
                                            let pick = shown.with_untracked(|l| l.get(selected.get_untracked()).cloned());
                                            if let Some(c) = pick {
                                                run.with_value(|r| r(c));
                                            }
                                        }
                                        _ => {}
                                    }
                                }
                            />
                            <span class="kbd">"Esc"</span>
                        </div>
                        <ul class="max-h-[50vh] overflow-y-auto py-1.5" role="listbox">
                            {move || {
                                let list = shown.get();
                                if let Some(e) = people_error.get()
                                    && list.is_empty()
                                {
                                    return view! { <li class="px-3 py-6 text-center text-danger">{i18n::problem(&e)}</li> }.into_any();
                                }
                                if list.is_empty() {
                                    return view! { <li class="muted px-3 py-6 text-center">{t!("Nothing matches.", "لا توجد نتائج مطابقة.")}</li> }.into_any();
                                }
                                list.into_iter()
                                    .enumerate()
                                    .map(|(i, c)| {
                                        let icon = c.icon;
                                        let label = c.label.clone();
                                        let code = c.code.clone();
                                        let c = StoredValue::new(c);
                                        view! {
                                            <li role="option" aria-selected=move || (selected.get() == i).to_string()>
                                                <button
                                                    class="menu w-full text-start"
                                                    class:on=move || selected.get() == i
                                                    on:mouseenter=move |_| selected.set(i)
                                                    on:click=move |_| run.with_value(|r| r(c.get_value()))
                                                >
                                                    <Icon name=icon class="h-[18px] w-[18px] shrink-0"/>
                                                    <span class="min-w-0">{label}</span>
                                                    {(!code.is_empty()).then(|| view! { <span class="code ms-auto">{code}</span> })}
                                                </button>
                                            </li>
                                        }
                                    })
                                    .collect_view()
                                    .into_any()
                            }}
                        </ul>
                        <div class="dotted-top small muted flex items-center gap-4 px-[18px] py-2.5">
                            <span><span class="kbd">"↑"</span> <span class="kbd">"↓"</span> " " {t!("to move", "للتنقل")}</span>
                            <span><span class="kbd">"Enter"</span> " " {t!("to open", "للفتح")}</span>
                            <span class="ms-auto"><span class="kbd">"Ctrl"</span> " " <span class="kbd">"K"</span></span>
                        </div>
                    </div>
                </div>
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_are_found_by_any_word() {
        let c = Command {
            label: "Payroll runs".into(),
            words: "payroll runs month wps",
            icon: "runs",
            code: String::new(),
            action: Action::Go("/runs".into()),
        };
        assert!(matches(&c, ""));
        assert!(matches(&c, "wps"));
        assert!(matches(&c, "RUNS pay"));
        assert!(!matches(&c, "leave"));
        let ar = Command {
            label: "مسيرات الرواتب".into(),
            words: "payroll runs",
            icon: "runs",
            code: String::new(),
            action: Action::Go("/runs".into()),
        };
        assert!(matches(&ar, "الرواتب"));
        assert!(matches(&ar, "payroll"));
    }
}
