//! The employee portal, made for a phone first: my payslips, my leave (balance, asking, withdrawing), my letters,
//! "what if I left on this day", and for managers the team's requests.

use super::ask_leave::{Draft, LeaveFields};
use super::employee::{BalanceCard, Letters};
use super::eos::Estimate;
use super::{Loaded, kind_label, leave_kind, query};
use crate::api::{self, ApiError};
use crate::format as fmt;
use crate::i18n::{self, lang};
use crate::plural::{Counted, counted_i, measured};
use crate::session::use_session;
use crate::t;
use crate::ui::explain::ExplainDrawer;
use crate::ui::ribbon::{self, Key, Legend, Part, PayRibbon};
use crate::ui::{
    Bare, Empty, ErrorPanel, FormError, Icon, Money, Skeleton, SkeletonRows, Spinner, Stamp, StateChip, StatusChip,
    Tabs, day, dom_title, period, use_toasts, when,
};
use leptos::prelude::*;

fn greeting() -> &'static str {
    let hour = ((js_sys::Date::new_0().get_utc_hours() + 4) % 24) as u8;
    match hour {
        4..=11 => t!("Good morning", "صباح الخير"),
        12..=17 => t!("Good afternoon", "مساء الخير"),
        _ => t!("Good evening", "مساء الخير"),
    }
}

/// The pages of the portal with their names: the tabs, and the phone's bar and menu.
pub fn sections(manages: bool) -> Vec<(&'static str, &'static str)> {
    let mut all = vec![
        ("home", t!("Home", "الرئيسية")),
        ("payslips", t!("Payslips", "القسائم")),
        ("leave", t!("Leave", "الإجازات")),
        ("letters", t!("Letters", "الخطابات")),
        ("gratuity", t!("What if I leave", "ماذا لو غادرت")),
    ];
    if manages {
        all.push(("team", t!("My team", "فريقي")));
    }
    all
}

#[component]
pub fn Portal() -> impl IntoView {
    let session = use_session();
    let Some(me) = session.me.get_untracked() else {
        return view! { <Skeleton rows=4/> }.into_any();
    };
    let Some(employee) = me.employee.clone() else {
        return view! {
            <div class="sheet pad">
                <Empty
                    title=t!("There is no employee record for this account", "لا يوجد سجل موظف لهذا الحساب")
                    body=t!("The portal shows your own payslips and leave; this sign-in is not linked to an employee.", "تعرض البوابة قسائمك وإجازاتك؛ وهذا الحساب غير مرتبط بموظف.")
                    icon="user"
                />
            </div>
        }
        .into_any();
    };
    let tab = query("tab");
    let current = Signal::derive(move || {
        let t = tab.get();
        if t.is_empty() { "home".to_owned() } else { t }
    });
    let manages = employee.team_size > 0;
    let tabs = sections(manages);
    let names = tabs.clone();
    // On a phone the bar below leads through the portal, unless it belongs to the work of HR, finance or audit.
    let only_portal = !session.staff();
    let first = i18n::text(&employee.name).split_whitespace().next().unwrap_or_default().to_owned();
    let subtitle = format!("{} · {}", i18n::text(&employee.job_title), i18n::text(&employee.department));
    dom_title(&first);
    let employee = StoredValue::new(employee);
    let page = Memo::new(move |_| match current.get().as_str() {
        t @ ("payslips" | "leave" | "letters" | "gratuity") => t.to_owned(),
        "team" if manages => "team".to_owned(),
        _ => "home".to_owned(),
    });
    let slips: Loaded<Vec<api::MyPayslip>> = Loaded::new(api::get_me_payslips);
    // On the first page the envelope stands beside the tabs; the other pages take the whole width.
    view! {
        <div class="portal" data-wide=move || (page.get() != "home").then_some("") data-bar=only_portal.then_some("")>
            {move || (only_portal && page.get() != "home").then(|| {
                let name = names.iter().find(|(key, _)| *key == page.get()).map(|(_, name)| *name);
                view! { <header class="only-phone hello titled on-lining"><h1>{name}</h1></header> }
            })}
            <header class="hello greeting on-lining">
                <p class="text-base font-semibold">{greeting()}</p>
                <h1 class="data break-words">{first}</h1>
                <p class="mt-0.5">{subtitle}</p>
            </header>
            {move || (page.get() == "home").then(|| view! { <LastPayslip slips=slips/> })}
            <div class="portal-tabs on-lining"><Tabs tabs=tabs.clone() current=page.into() base="/me"/></div>
            <div class="portal-page">
                {move || match page.get().as_str() {
                    "payslips" => view! { <MyPayslips slips=slips/> }.into_any(),
                    "leave" => view! { <MyLeave id=employee.with_value(|e| e.id.clone())/> }.into_any(),
                    "letters" => view! { <MyLetters/> }.into_any(),
                    "gratuity" => view! { <WhatIf join=employee.with_value(|e| e.join_date.clone())/> }.into_any(),
                    "team" => view! { <super::leave::Requests/> }.into_any(),
                    _ => view! { <Home e=employee.get_value() slips=slips/> }.into_any(),
                }}
            </div>
        </div>
    }
    .into_any()
}

#[component]
fn Home(e: api::MeEmployee, slips: Loaded<Vec<api::MyPayslip>>) -> impl IntoView {
    let balance: Loaded<api::Balance> =
        Loaded::new(|| api::get_me_leave_balance(&api::GetMeLeaveBalanceQuery { as_of: None }));
    let holidays: Loaded<Vec<api::HolidayView>> = Loaded::new(|| async {
        let year: i32 = fmt::uae_today().get(..4).and_then(|y| y.parse().ok()).unwrap_or(2026);
        let mut list = api::get_holidays(&api::GetHolidaysQuery { year: Some(year) }).await?;
        list.extend(api::get_holidays(&api::GetHolidaysQuery { year: Some(year + 1) }).await?);
        Ok(list)
    });
    let action = |href: String, icon: &'static str, label: &'static str, testid: &'static str| {
        view! {
            <a href=href data-testid=testid>
                <Icon name=icon class="h-5 w-5"/>
                <span>{label}</span>
            </a>
        }
    };
    view! {
        <div class="sheet quick">
            {action(i18n::href("/me?tab=leave"), "calendar", t!("Ask for leave", "اطلب إجازة"), "portal-ask-leave")}
            {action(i18n::href("/me?tab=letters"), "file", t!("Salary certificate", "شهادة راتب"), "portal-letters")}
            {action(i18n::href("/me?tab=gratuity"), "hourglass", t!("What if I leave", "ماذا لو غادرت"), "portal-whatif")}
            {action(i18n::href("/me?tab=payslips"), "wallet", t!("All payslips", "كل القسائم"), "portal-payslips")}
        </div>
        <section class="sheet box stubs-box">
            <div class="flex items-baseline justify-between gap-3">
                <h2>{t!("Payslips", "القسائم")}</h2>
                <a class="link small" href=i18n::href("/me?tab=payslips")>{t!("All payslips", "كل القسائم")}</a>
            </div>
            {move || match slips.get() {
                None => view! { <div class="skeleton mt-3 h-[62px]"></div> }.into_any(),
                Some(Err(_)) => view! { <p class="muted mt-3">{t!("Cannot load the payslips.", "تعذر تحميل القسائم.")}</p> }.into_any(),
                Some(Ok(mut list)) => {
                    list.sort_by(|a, b| b.period.cmp(&a.period));
                    if list.len() < 2 {
                        return view! { <p class="muted mt-3">{t!("Earlier months appear here.", "تظهر الأشهر السابقة هنا.")}</p> }.into_any();
                    }
                    view! {
                        <div class="stubs mt-3">
                            {list.into_iter().skip(1).take(4).map(|s| {
                                let month = fmt::ymd(&format!("{}-01", s.period.get(..7).unwrap_or_default())).map(|(_, m, _)| m).unwrap_or(1);
                                let full = period(&s.period);
                                view! {
                                    <a href=i18n::href(&format!("/payslips/{}", s.id)) title=full>
                                        <b>{fmt::month_short(lang(), month)}</b>
                                        <Bare raw=s.net.clone()/>
                                        <span class="mt-2 block"><PayRibbon parts=ribbon::of_mine(&s) height=6/></span>
                                    </a>
                                }
                            }).collect_view()}
                        </div>
                    }.into_any()
                }
            }}
        </section>
        {move || match balance.get() {
            None => view! { <div class="sheet box"><div class="skeleton h-5 w-40"></div><div class="skeleton mt-3 h-9 w-52"></div><div class="skeleton mt-2 h-5 w-36"></div></div> }.into_any(),
            Some(Err(err)) => view! { <ErrorPanel error=err retry=Callback::new(move |_| balance.refetch())/> }.into_any(),
            Some(Ok(b)) => view! {
                <a class="sheet box block" href=i18n::href("/me?tab=leave") data-testid="portal-balance">
                    <h2>{t!("Annual leave left", "الإجازة السنوية المتبقية")}</h2>
                    <DaysLeft raw=b.annual_balance.clone()/>
                    <p class="small muted">{format!("{} {} · {} {}", fmt::number(&b.annual_taken), t!("taken since you joined", "مأخوذة منذ التحاقك"), fmt::number(&b.annual_pending), t!("waiting", "قيد الانتظار"))}</p>
                </a>
            }.into_any(),
        }}
        <div class="grid gap-[14px] sm:grid-cols-2">
            <section class="sheet box">
                <h2>{t!("Next public holidays", "العطل الرسمية القادمة")}</h2>
                {move || match holidays.get() {
                    None => view! { <SkeletonRows rows=3/> }.into_any(),
                    Some(Err(_)) => view! { <p class="muted mt-2">{t!("Cannot load the holidays.", "تعذر تحميل العطل.")}</p> }.into_any(),
                    Some(Ok(list)) => {
                        let today = fmt::uae_today();
                        let next: Vec<api::HolidayView> = list.into_iter().filter(|h| h.day >= today).take(3).collect();
                        if next.is_empty() {
                            view! { <p class="muted mt-2">{t!("None on file yet.", "لا توجد عطل مسجلة بعد.")}</p> }.into_any()
                        } else {
                            view! {
                                <ul class="rows mt-1.5">
                                    {next.into_iter().map(|h| view! {
                                        <li class="flex flex-wrap items-center justify-between gap-x-3 gap-y-1">
                                            <span>{i18n::text(&h.name)}</span>
                                            <span class="flex items-center gap-2">
                                                <span class="num muted">{day(&h.day)}</span>
                                                {(!h.confirmed).then(|| view! { <span class="chip chip-warn">{t!("expected", "متوقعة")}</span> })}
                                            </span>
                                        </li>
                                    }).collect_view()}
                                </ul>
                            }.into_any()
                        }
                    }
                }}
            </section>
            <section class="sheet box">
                <h2>{t!("Your job", "وظيفتك")}</h2>
                <dl class="rows pairs mt-1.5">
                    <div><dt>{t!("Employee number", "الرقم الوظيفي")}</dt><dd class="num">{e.employee_no.clone()}</dd></div>
                    <div><dt>{t!("Branch", "الفرع")}</dt><dd>{i18n::text(&e.branch)}</dd></div>
                    <div><dt>{t!("Manager", "المدير")}</dt><dd>{e.manager.as_ref().map(i18n::text).unwrap_or_else(|| "—".into())}</dd></div>
                    <div><dt>{t!("Joined", "تاريخ الالتحاق")}</dt><dd class="num">{day(&e.join_date)}</dd></div>
                </dl>
            </section>
        </div>
    }
}

#[component]
fn MyPayslips(slips: Loaded<Vec<api::MyPayslip>>) -> impl IntoView {
    view! {
        {move || match slips.get() {
            None => view! { <Skeleton rows=6/> }.into_any(),
            Some(Err(e)) => view! { <ErrorPanel error=e retry=Callback::new(move |_| slips.refetch())/> }.into_any(),
            Some(Ok(list)) if list.is_empty() => view! { <div class="sheet pad"><Empty title=t!("No payslips yet", "لا توجد قسائم بعد") icon="file"/></div> }.into_any(),
            Some(Ok(mut list)) => {
                list.sort_by(|a, b| b.period.cmp(&a.period));
                let longest = list.iter().filter_map(|s| s.gross.parse::<f64>().ok()).fold(0.0, f64::max);
                let before: Vec<Option<(String, String)>> = (0..list.len())
                    .map(|i| list.get(i + 1).map(|b| (b.period.clone(), b.net.clone())))
                    .collect();
                let shown: Vec<Part> = {
                    let all: Vec<_> = list.iter().flat_map(|s| ribbon::arrange(&ribbon::of_mine(s))).map(|(p, _)| p).collect();
                    ribbon::MINE.into_iter().filter(|p| all.contains(p)).collect()
                };
                view! {
                    <section class="sheet pad">
                        <h2 class="no-phone">{t!("Payslips", "القسائم")}</h2>
                        <Key parts=shown/>
                        <ul class="rows sm:mt-2" data-testid="my-payslips">
                            {list.into_iter().zip(before).map(|(s, before)| view! {
                                <li class="!p-0">
                                    <a class="month-row" href=i18n::href(&format!("/payslips/{}", s.id)) data-testid="my-payslip">
                                        <span class="min-w-0">
                                            <b class="block text-base font-semibold">{period(&s.period)}</b>
                                            <span class="small muted">{s.paid_on.as_deref().map(|d| format!("{} {}", t!("Paid on", "دُفع في"), day(d))).unwrap_or_else(|| t!("Not paid yet", "لم يُدفع بعد").to_owned())}</span>
                                        </span>
                                        <span class="made"><span class="block" style=format!("width:{:.1}%", ribbon::share(&s.gross, longest))><PayRibbon parts=ribbon::of_mine(&s) height=10/></span></span>
                                        <span class="text-end">
                                            <span class="block text-base font-semibold"><Money raw=s.net.clone()/></span>
                                            {before.and_then(|(month, net)| against(&s.net, &net, &month)).map(|c| view! { <span class="small muted" data-testid="payslip-change">{c}</span> })}
                                        </span>
                                        <span class="no-phone w-28 text-end">{if settled(s.status) { view! { <span class="chip chip-ok">{t!("Paid", "مدفوع")}</span> }.into_any() } else { view! { <StatusChip status=s.status/> }.into_any() }}</span>
                                        <Icon name="next" class="flip h-4 w-4 text-ink-3"/>
                                    </a>
                                </li>
                            }).collect_view()}
                        </ul>
                    </section>
                }.into_any()
            }
        }}
    }
}

/// How much more or less a payslip brought than the one before it; nothing when it is the same.
fn against(net: &str, before: &str, month: &str) -> Option<String> {
    let less = before.strip_prefix('-').map_or_else(|| format!("-{before}"), ToOwned::to_owned);
    let change = fmt::sum([net, &less]);
    if super::payslip::is_zero(&change) {
        return None;
    }
    let sign = if fmt::is_negative(&change) { "" } else { "+" };
    let (_, m, _) = fmt::ymd(&format!("{}-01", month.get(..7)?))?;
    let change = format!("\u{2066}{sign}{}\u{2069}", fmt::amount(&change));
    Some(format!("{change} {} {}", t!("on", "عن"), fmt::month_name(lang(), m)))
}

/// The requests the portal lists: from the start of this month a year ago to the end of the month eleven months
/// ahead (the API takes at most two years at once).
pub fn own_leave_range(today: &str) -> (String, String) {
    let (y, m, _) = fmt::ymd(today).unwrap_or((2026, 1, 1));
    let ahead = y * 12 + (m as i32 - 1) + 11;
    let (ty, tm) = (ahead / 12, (ahead % 12 + 1) as u32);
    (format!("{}-{m:02}-01", y - 1), format!("{ty}-{tm:02}-{:02}", fmt::days_in(ty, tm)))
}

#[component]
fn MyLeave(id: String) -> impl IntoView {
    let explain = RwSignal::new(None::<api::Explain>);
    let balance: Loaded<api::Balance> =
        Loaded::new(|| api::get_me_leave_balance(&api::GetMeLeaveBalanceQuery { as_of: None }));
    let id = StoredValue::new(id);
    let requests: Loaded<Vec<api::LeaveRow>> = Loaded::new(move || {
        let (from, to) = own_leave_range(&fmt::uae_today());
        let q = api::GetLeaveQuery { employee: Some(id.get_value()), from: Some(from), to: Some(to), status: None };
        async move { api::get_leave(&q).await }
    });
    let reload = Callback::new(move |_| {
        balance.refetch();
        requests.refetch();
    });
    view! {
        <div class="grid items-start gap-[18px] lg:grid-cols-2">
            <div class="stack min-w-0">
                <AskLeave left=balance reload=reload/>
                {move || match balance.get() {
                    None => view! { <Skeleton rows=4/> }.into_any(),
                    Some(Err(e)) => view! { <ErrorPanel error=e retry=Callback::new(move |_| balance.refetch())/> }.into_any(),
                    Some(Ok(b)) => view! { <BalanceCard b=b explain=explain/> }.into_any(),
                }}
            </div>
            {move || match requests.get() {
                None => view! { <Skeleton rows=4/> }.into_any(),
                Some(Err(e)) => view! { <ErrorPanel error=e retry=Callback::new(move |_| requests.refetch())/> }.into_any(),
                Some(Ok(rows)) => view! { <MyRequests rows=rows reload=reload/> }.into_any(),
            }}
        </div>
        <ExplainDrawer root=explain/>
    }
}

#[component]
fn AskLeave(left: Loaded<api::Balance>, reload: Callback<()>) -> impl IntoView {
    let toasts = use_toasts();
    let draft = Draft::new();
    let error = RwSignal::new(None::<ApiError>);
    let busy = RwSignal::new(false);
    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let request = draft.request();
        if busy.get_untracked() {
            return;
        }
        busy.set(true);
        error.set(None);
        leptos::task::spawn_local(async move {
            match api::post_me_leave(&request).await {
                Ok(_) => {
                    draft.clear();
                    toasts.ok(t!("Leave asked for: your manager decides.", "تم طلب الإجازة: يقرر مديرك."));
                    reload.try_run(());
                }
                Err(e) => error.set(Some(e)),
            }
            busy.set(false);
        });
    };
    view! {
        <form class="sheet box space-y-4" on:submit=submit data-testid="ask-leave">
            <div class="flex flex-wrap items-baseline justify-between gap-x-3">
                <h2>{t!("Ask for leave", "اطلب إجازة")}</h2>
                {move || left.get().and_then(Result::ok).map(|b| view! {
                    <p class="small muted" data-testid="leave-left">{format!("{}: {}", t!("Annual leave left", "الإجازة السنوية المتبقية"), measured(&b.annual_balance, Counted::Day))}</p>
                })}
            </div>
            <LeaveFields draft=draft note=t!("Note for your manager (optional)", "ملاحظة لمديرك (اختيارية)")/>
            <FormError error=error/>
            <button type="submit" class="btn btn-primary w-full sm:w-auto" disabled=move || busy.get() data-testid="leave-submit">
                {move || if busy.get() { view! { <Spinner/> }.into_any() } else { view! { <Icon name="send" class="flip h-4 w-4"/> }.into_any() }}
                {t!("Send the request", "أرسل الطلب")}
            </button>
        </form>
    }
}

#[component]
fn MyRequests(rows: Vec<api::LeaveRow>, reload: Callback<()>) -> impl IntoView {
    let toasts = use_toasts();
    let busy = RwSignal::new(None::<String>);
    let cancel = move |id: String| {
        if busy.get_untracked().is_some() {
            return;
        }
        busy.set(Some(id.clone()));
        leptos::task::spawn_local(async move {
            match api::post_me_leave_cancel(&id).await {
                Ok(()) => {
                    // The buttons stay off until the list that comes now replaces them.
                    toasts.ok(t!("Request withdrawn", "تم سحب الطلب"));
                    reload.try_run(());
                }
                Err(e) => {
                    toasts.error(&e);
                    busy.try_set(None);
                    // Decided meanwhile: the list shows it.
                    if e.conflict() {
                        reload.try_run(());
                    }
                }
            }
        });
    };
    view! {
        <section class="sheet box" data-testid="my-requests">
            <h2>{t!("Your requests", "طلباتك")}</h2>
            {if rows.is_empty() {
                view! { <p class="muted mt-3">{t!("You have not asked for leave yet.", "لم تطلب أي إجازة بعد.")}</p> }.into_any()
            } else {
                view! {
                    <ul class="rows mt-2">
                        {rows.into_iter().rev().map(|r| {
                            let id = r.id.clone();
                            let pending = r.status == "pending";
                            view! {
                                <li class="flex flex-wrap items-center gap-3" data-testid="my-request">
                                    <div class="min-w-0 flex-1">
                                        <p class="font-semibold">{leave_kind(r.kind)}</p>
                                        <p class="small muted">{format!("{} – {} · {}", day(&r.start_date), day(&r.end_date), counted_i(r.days, Counted::Day))}</p>
                                        {(!r.decision_note.is_empty()).then(|| view! { <p class="small mt-0.5 break-words">{r.decision_note.clone()}</p> })}
                                    </div>
                                    <StateChip state=r.status.clone()/>
                                    {pending.then(|| view! {
                                        <button class="btn btn-ghost btn-sm" data-testid="leave-cancel" disabled=move || busy.get().is_some() on:click=move |_| cancel(id.clone())>
                                            {t!("Withdraw", "اسحب")}
                                        </button>
                                    })}
                                </li>
                            }
                        }).collect_view()}
                    </ul>
                }.into_any()
            }}
        </section>
    }
}

#[component]
fn MyLetters() -> impl IntoView {
    let toasts = use_toasts();
    let docs: Loaded<Vec<api::DocumentRow>> = Loaded::new(api::get_me_documents);
    let save = move |d: api::DocumentRow| {
        leptos::task::spawn_local(async move {
            if let Err(e) = api::get_documents_one(&d.id, &d.file_name).await {
                toasts.error(&e);
            }
        });
    };
    view! {
        <Letters id=String::new() hr=false made=Callback::new(move |()| docs.refetch())/>
        <section class="sheet box">
            <h2>{t!("Made before", "خطابات سابقة")}</h2>
            {move || match docs.get() {
                None => view! { <SkeletonRows rows=3/> }.into_any(),
                Some(Err(e)) => view! { <div class="mt-3"><ErrorPanel error=e retry=Callback::new(move |_| docs.refetch())/></div> }.into_any(),
                Some(Ok(list)) if list.is_empty() => view! { <p class="muted mt-3">{t!("No letters yet.", "لا توجد خطابات بعد.")}</p> }.into_any(),
                Some(Ok(list)) => view! {
                    <ul class="rows mt-2">
                        {list.into_iter().map(|d| {
                            let doc = d.clone();
                            view! {
                                <li class="flex items-center gap-3" data-testid="my-document">
                                    <Icon name="file" class="h-5 w-5 shrink-0 text-brand"/>
                                    <div class="min-w-0 flex-1">
                                        <p class="font-semibold">{kind_label(d.kind)}</p>
                                        <p class="small muted">{format!("{} · {} {}", when(&d.created_at), (d.size + 1023) / 1024, t!("KB", "ك.ب"))}</p>
                                    </div>
                                    <button class="btn btn-ghost btn-sm" on:click=move |_| save(doc.clone())>
                                        <Icon name="download" class="h-4 w-4"/>
                                        {t!("Save", "احفظ")}
                                    </button>
                                </li>
                            }
                        }).collect_view()}
                    </ul>
                }.into_any(),
            }}
        </section>
    }
}

#[component]
fn WhatIf(join: String) -> impl IntoView {
    let last_day = RwSignal::new(fmt::uae_today());
    let asked = RwSignal::new(Some(api::WhatIf { employee_id: None, last_day: fmt::uae_today() }));
    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        asked.set(Some(api::WhatIf { employee_id: None, last_day: last_day.get_untracked() }));
    };
    view! {
        <form class="sheet box flex flex-wrap items-end gap-3" on:submit=submit>
            <label class="block min-w-48 flex-1">
                <span class="label">{t!("If my last working day were", "لو كان آخر يوم عمل لي")}</span>
                <input class="field" type="date" required min=join data-testid="whatif-day" prop:value=move || last_day.get() on:input=move |ev| last_day.set(event_target_value(&ev))/>
            </label>
            <button type="submit" class="btn btn-primary max-sm:w-full" data-testid="whatif-submit"><Icon name="hourglass" class="h-4 w-4"/>{t!("Work it out", "احسب")}</button>
            <p class="small muted w-full">{t!("Only you see this, and nothing is sent to HR.", "لا يرى هذا سواك، ولا يُرسل شيء إلى الموارد البشرية.")}</p>
        </form>
        <Estimate asked=asked/>
    }
}

/// The money has gone out. That the month is also locked matters to the people who run it, not to the one who was paid.
fn settled(status: api::Status) -> bool {
    matches!(status, api::Status::Paid | api::Status::Locked)
}

/// The last payslip as it comes out of its envelope; the whole envelope is the link to it.
#[component]
fn LastPayslip(slips: Loaded<Vec<api::MyPayslip>>) -> impl IntoView {
    let front = |inside: AnyView| view! { <div class="pocket">{inside}</div> };
    move || {
        match slips.get() {
        None => view! {
            <div class="envelope" aria-busy="true">
                <div class="envelope-slip">
                    <span class="sr-only">{t!("Loading", "جارٍ التحميل")}</span>
                    <div class="skeleton h-5 w-56 max-w-full"></div>
                    <div class="skeleton mt-3 h-[52px] w-72 max-w-full"></div>
                    <div class="skeleton mt-3 h-5 w-32"></div>
                    <div class="skeleton mt-4 h-5"></div>
                    <div class="skeleton mt-3 h-10 w-60"></div>
                </div>
                {front(view! { <span class="h-[42px]"></span> }.into_any())}
            </div>
        }
        .into_any(),
        Some(Err(err)) => {
            view! { <div class="envelope"><ErrorPanel error=err retry=Callback::new(move |_| slips.refetch())/></div> }.into_any()
        }
        Some(Ok(list)) => match list.iter().max_by(|a, b| a.period.cmp(&b.period)).cloned() {
            None => view! {
                <div class="envelope">
                    <div class="envelope-slip"><Empty title=t!("No payslips yet", "لا توجد قسائم بعد") icon="file"/></div>
                    {front(view! { <span class="h-[42px]"></span> }.into_any())}
                </div>
            }
            .into_any(),
            Some(s) => {
                let paid = settled(s.status);
                view! {
                    <a class="envelope" href=i18n::href(&format!("/payslips/{}", s.id)) data-testid="portal-last-payslip">
                        <div class="envelope-slip sheet-out">
                            <p class="muted font-semibold sm:pe-24">{format!("{} · {}", t!("Your last payslip", "آخر قسيمة لك"), period(&s.period))}</p>
                            <p class="amount my-2.5 [--as:2.75rem] sm:[--as:3.75rem]"><Money raw=s.net.clone()/></p>
                            <p>{s.paid_on.as_deref().map(|d| format!("{} {}", t!("Paid on", "دُفع في"), day(d))).unwrap_or_else(|| t!("Not paid yet", "لم يُدفع بعد").to_owned())}</p>
                            {paid.then(|| view! { <Stamp text=t!("Paid", "مدفوع")/> })}
                            <MadeOf s=s.clone()/>
                        </div>
                        <div class="pocket">
                            <span>
                                <span class="block">{t!("Earned", "المستحق")} " " <Money raw=s.gross.clone()/></span>
                                <span class="block">{t!("taken off", "المستقطع")} " " <Money raw=s.deductions.clone()/></span>
                            </span>
                            <span class="btn btn-primary">{t!("See why", "اعرف السبب")}<Icon name="next" class="flip h-4 w-4"/></span>
                        </div>
                    </a>
                }
                .into_any()
            }
        },
    }
    }
}

/// What the last payslip is made of.
#[component]
fn MadeOf(s: api::MyPayslip) -> impl IntoView {
    let parts = ribbon::of_mine(&s);
    view! {
        <div class="mt-4 min-h-[76px]">
            <PayRibbon parts=parts.clone() height=20 unfold=true/>
            <div class="small-legend mt-3"><Legend parts=parts/></div>
        </div>
    }
}

/// "217.62 days", with the number large and its word small.
#[component]
pub fn DaysLeft(raw: String) -> impl IntoView {
    let said = measured(&raw, Counted::Day);
    let (number, word) = match said.split_once(' ') {
        Some((n, w)) if n.ends_with(|c: char| c.is_ascii_digit()) => (n.to_owned(), w.to_owned()),
        _ => (said, String::new()),
    };
    view! {
        <p class="amount my-2 [--as:2.125rem]">
            <span class="num">{number}</span>
            {(!word.is_empty()).then(|| view! { " " <span class="text-[0.5em] tracking-normal">{word}</span> })}
        </p>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn own_leave_stays_within_the_two_years_the_api_takes() {
        assert_eq!(own_leave_range("2026-12-23"), ("2025-12-01".to_owned(), "2027-11-30".to_owned()));
        assert_eq!(own_leave_range("2027-01-05"), ("2026-01-01".to_owned(), "2027-12-31".to_owned()));
        assert_eq!(own_leave_range("2028-03-31"), ("2027-03-01".to_owned(), "2029-02-28".to_owned()));
    }

    #[test]
    fn a_payslip_says_how_much_more_or_less_it_was() {
        assert_eq!(against("17800.00", "16600.00", "2026-03").as_deref(), Some("\u{2066}+1,200.00\u{2069} on March"));
        assert_eq!(
            against("16600.00", "22600.00", "2025-12-01").as_deref(),
            Some("\u{2066}−6,000.00\u{2069} on December")
        );
        assert_eq!(against("17800.00", "17800.00", "2026-10"), None);
    }
}
