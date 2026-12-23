//! Leave: who is away in a month (a timeline), the requests waiting for a decision, and the year's public holidays.

use super::ask_leave::EnterLeave;
use super::{Loaded, leave_kind, query, shift_period, weekday};
use crate::api::{self, ApiError};
use crate::app::{NotAllowed, allowed};
use crate::format as fmt;
use crate::i18n::{self, lang};
use crate::plural::{Counted, counted, counted_i};
use crate::session::{Area, use_session};
use crate::t;
use crate::ui::{
    Empty, ErrorPanel, Face, FormError, Icon, Modal, PageHeader, SkeletonRows, Spinner, StateChip, Tabs, day, on_open,
    period, use_toasts,
};
use leptos::prelude::*;

#[component]
pub fn LeavePage() -> impl IntoView {
    if !allowed(Area::Leave) {
        return view! { <NotAllowed/> }.into_any();
    }
    let tab = query("tab");
    let current = Signal::derive(move || {
        let t = tab.get();
        if t.is_empty() { "calendar".to_owned() } else { t }
    });
    // HR enters leave for people without an account; the tab below asks again when something was entered.
    let hr = use_session().is(api::Role::Hr);
    let entered = RwSignal::new(0_u32);
    let entering = RwSignal::new(false);
    let who = RwSignal::new(None::<(String, String)>);
    let tabs = vec![
        ("calendar", t!("Who is away", "من في إجازة")),
        ("requests", t!("Requests", "الطلبات")),
        ("holidays", t!("Public holidays", "العطل الرسمية")),
    ];
    view! {
        <div class="sheet">
        <div class="pad !pb-5"><PageHeader
            title=t!("Leave", "الإجازات").to_owned()
            subtitle=t!("Leave of the people you can see, the requests waiting for a decision, and the year's public holidays.", "إجازات الأشخاص الذين يمكنك رؤيتهم، والطلبات التي تنتظر قرارًا، والعطل الرسمية للسنة.")
        >
            {hr.then(|| view! {
                <button class="btn btn-primary btn-sm" data-testid="enter-leave" on:click=move |_| entering.set(true)>
                    <Icon name="plus" class="h-4 w-4"/>
                    {t!("Enter leave", "أدخل إجازة")}
                </button>
            })}
        </PageHeader></div>
        <div class="sheet-tabs"><Tabs tabs=tabs current=current base="/leave"/></div>
        </div>
        {move || match current.get().as_str() {
            "requests" => view! { <Requests entered=entered/> }.into_any(),
            "holidays" => view! { <Holidays/> }.into_any(),
            _ => view! { <Calendar entered=entered/> }.into_any(),
        }}
        {hr.then(|| view! { <EnterLeave open=entering who=who choose=true saved=Callback::new(move |()| entered.update(|n| *n += 1))/> })}
    }
    .into_any()
}

fn this_month() -> String {
    fmt::uae_today().get(..7).unwrap_or("2026-12").to_owned()
}

/// First and last day of a "YYYY-MM" month, and its number of days.
pub fn month_bounds(p: &str) -> (String, String, u32) {
    let y: i32 = p.get(..4).and_then(|s| s.parse().ok()).unwrap_or(2026);
    let m: u32 = p.get(5..7).and_then(|s| s.parse().ok()).unwrap_or(1).clamp(1, 12);
    let n = fmt::days_in(y, m);
    (format!("{y:04}-{m:02}-01"), format!("{y:04}-{m:02}-{n:02}"), n)
}

fn weekday_letter(w: u32) -> &'static str {
    match w {
        0 => t!("M", "ن"),
        1 => t!("T", "ث"),
        2 => t!("W", "ر"),
        3 => t!("T", "خ"),
        4 => t!("F", "ج"),
        5 => t!("S", "س"),
        _ => t!("S", "ح"),
    }
}

/// One stretch of leave inside the month shown, by day of the month (both counted).
#[derive(Clone, Debug, PartialEq)]
pub struct Span {
    pub id: String,
    pub first: u32,
    pub last: u32,
    pub kind: api::LeaveKind,
    pub pending: bool,
    pub days: i32,
    pub start_date: String,
    pub end_date: String,
}

/// One person's row in the timeline.
#[derive(Clone, Debug, PartialEq)]
pub struct Lane {
    pub employee_id: String,
    pub name: api::Text,
    pub department: api::Text,
    pub spans: Vec<Span>,
}

/// Approved and pending leave of a month, one lane per person, in the order the API sends them (by first day).
pub fn lanes(rows: &[api::LeaveRow], month: &str) -> Vec<Lane> {
    let (from, to, n) = month_bounds(month);
    let mut out: Vec<Lane> = Vec::new();
    for r in rows.iter().filter(|r| r.status == "approved" || r.status == "pending") {
        if r.end_date < from || r.start_date > to {
            continue;
        }
        let first = if r.start_date < from { 1 } else { fmt::ymd(&r.start_date).map(|(_, _, d)| d).unwrap_or(1) };
        let last = if r.end_date > to { n } else { fmt::ymd(&r.end_date).map(|(_, _, d)| d).unwrap_or(n) };
        let span = Span {
            id: r.id.clone(),
            first,
            last,
            kind: r.kind,
            pending: r.status == "pending",
            days: r.days,
            start_date: r.start_date.clone(),
            end_date: r.end_date.clone(),
        };
        match out.iter_mut().find(|l| l.employee_id == r.employee_id) {
            Some(lane) => lane.spans.push(span),
            None => out.push(Lane {
                employee_id: r.employee_id.clone(),
                name: r.name.clone(),
                department: r.department.clone(),
                spans: vec![span],
            }),
        }
    }
    out
}

#[component]
fn Calendar(entered: RwSignal<u32>) -> impl IntoView {
    let session = use_session();
    let staff = session.staff();
    let month = RwSignal::new(this_month());
    let data = Loaded::new(move || {
        let m = month.get();
        entered.track();
        let (from, to, _) = month_bounds(&m);
        let year = m.get(..4).and_then(|y| y.parse().ok());
        let q = api::GetLeaveQuery { from: Some(from), to: Some(to), status: None, employee: None };
        async move {
            let (rows, holidays) =
                futures::future::join(api::get_leave(&q), api::get_holidays(&api::GetHolidaysQuery { year })).await;
            Ok((m, rows?, holidays?))
        }
    });
    view! {
        <section class="sheet pad" data-testid="leave-calendar">
            <div class="head items-center">
                <div class="flex flex-wrap items-center gap-1.5">
                    <button class="btn-icon -ms-2.5" aria-label=t!("Month before", "الشهر السابق") data-testid="month-before" on:click=move |_| month.update(|m| *m = shift_period(m, -1))>
                        <Icon name="back" class="flip h-[18px] w-[18px]"/>
                    </button>
                    <h2 class="min-w-36 text-center" data-testid="calendar-month" aria-live="polite">{move || period(&month.get())}</h2>
                    <button class="btn-icon" aria-label=t!("Month after", "الشهر التالي") data-testid="month-after" on:click=move |_| month.update(|m| *m = shift_period(m, 1))>
                        <Icon name="next" class="flip h-[18px] w-[18px]"/>
                    </button>
                    <button class="btn btn-ghost btn-sm ms-1" on:click=move |_| month.set(this_month())>{t!("This month", "هذا الشهر")}</button>
                </div>
                <ul class="small muted flex flex-wrap items-center gap-x-5 gap-y-1.5">
                    <li class="flex items-center gap-2"><span class="lv lv-key"></span>{t!("Approved", "معتمدة")}</li>
                    <li class="flex items-center gap-2"><span class="lv wait lv-key"></span>{t!("Waiting for a decision", "بانتظار القرار")}</li>
                    <li class="flex items-center gap-2"><span class="lv sick lv-key"></span>{t!("Sick leave", "إجازة مرضية")}</li>
                    <li class="flex items-center gap-2"><span class="cal-bg ph h-[11px] w-[11px]"></span>{t!("Public holiday", "عطلة رسمية")}</li>
                </ul>
            </div>
            {move || match data.get() {
                None => view! { <div class="mt-3"><SkeletonRows rows=6/></div> }.into_any(),
                Some(Err(e)) => view! { <div class="mt-5"><ErrorPanel error=e retry=Callback::new(move |_| data.refetch())/></div> }.into_any(),
                Some(Ok((m, rows, holidays))) => view! { <Timeline month=m rows=rows holidays=holidays link=staff/> }.into_any(),
            }}
        </section>
    }
}

#[component]
fn Timeline(month: String, rows: Vec<api::LeaveRow>, holidays: Vec<api::HolidayView>, link: bool) -> impl IntoView {
    let (from, _, n) = month_bounds(&month);
    let (y, m, _) = fmt::ymd(&from).unwrap_or((2026, 1, 1));
    let lanes = lanes(&rows, &month);
    let today = fmt::uae_today();
    let today_day = (today.get(..7) == Some(month.as_str())).then(|| fmt::ymd(&today).map(|(_, _, d)| d)).flatten();
    let holiday_of = |d: u32| {
        let key = format!("{y:04}-{m:02}-{d:02}");
        holidays.iter().find(|h| h.day == key).cloned()
    };
    let columns = format!("--n:{n}; grid-template-rows: repeat({}, auto);", lanes.len() + 1);
    if lanes.is_empty() {
        let away = holidays.iter().filter(|h| h.day.starts_with(&month)).count();
        let body = if away > 0 {
            t!(
                "There are public holidays this month: see the holidays tab.",
                "توجد عطل رسمية هذا الشهر: راجع تبويب العطل."
            )
        } else {
            ""
        };
        return view! {
            <div class="mt-5">
                <Empty
                    title=t!("Nobody is away this month", "لا أحد في إجازة هذا الشهر")
                    body=body
                    icon="calendar"
                />
            </div>
        }
        .into_any();
    }
    let count = lanes.len();
    view! {
        <div class="mt-4 overflow-x-auto" tabindex="0" role="region" aria-label=t!("Leave by person and day", "الإجازات حسب الشخص واليوم")>
            <div class="cal" style=columns role="table" aria-label=t!("Leave by person and day", "الإجازات حسب الشخص واليوم")>
                // Weekends and holidays, drawn behind everything.
                {(1..=n).filter_map(|d| {
                    let class = if holiday_of(d).is_some() {
                        "cal-bg ph"
                    } else if weekday((y, m, d)) >= 5 {
                        "cal-bg we"
                    } else {
                        return None;
                    };
                    let style = format!("grid-column: {} / span 1; grid-row: 1 / -1;", d + 1);
                    Some(view! { <div class=class style=style aria-hidden="true"></div> })
                }).collect_view()}
                <div class="cal-name small muted !border-t-0 content-center" style="grid-column: 1; grid-row: 1;" role="columnheader">
                    {counted(count, Counted::Person)}
                </div>
                {(1..=n).map(|d| {
                    let title = holiday_of(d).map(|h| i18n::text(&h.name)).unwrap_or_default();
                    let style = format!("grid-column: {}; grid-row: 1;", d + 1);
                    let class = if today_day == Some(d) { "cal-day num today" } else { "cal-day num" };
                    view! {
                        <div class=class style=style title=title role="columnheader">
                            <span class="block text-ink-3">{weekday_letter(weekday((y, m, d)))}</span>
                            <b>{d}</b>
                        </div>
                    }
                }).collect_view()}
                {lanes.into_iter().enumerate().map(|(i, lane)| {
                    let row = i + 2;
                    let name = i18n::text(&lane.name);
                    let dept = i18n::text(&lane.department);
                    let head_style = format!("grid-column: 1; grid-row: {row};");
                    let href = i18n::href(&format!("/employees/{}", lane.employee_id));
                    view! {
                        <div class="cal-name" style=head_style role="rowheader">
                            {if link {
                                view! { <a class="reach block break-words font-semibold hover:text-brand hover:underline" href=href>{name.clone()}</a> }.into_any()
                            } else {
                                view! { <span class="block break-words font-semibold">{name.clone()}</span> }.into_any()
                            }}
                            <span class="small muted block">{dept}</span>
                        </div>
                        <div class="cal-row" style=format!("grid-column: 2 / span {n}; grid-row: {row};") aria-hidden="true"></div>
                        {lane.spans.into_iter().map(|s| {
                            let style = format!("grid-column: {} / {}; grid-row: {row};", s.first + 1, s.last + 2);
                            let wide = s.last - s.first >= 2;
                            let label = leave_kind(s.kind);
                            let state = if s.pending { t!("waiting for a decision", "بانتظار القرار") } else { t!("approved", "معتمدة") };
                            let title = format!("{name}: {label}, {} – {}, {} ({state})", day(&s.start_date), day(&s.end_date), counted_i(s.days, Counted::Day));
                            let class = if s.pending {
                                "lv wait"
                            } else if s.kind == api::LeaveKind::Sick {
                                "lv sick"
                            } else {
                                "lv"
                            };
                            let spoken = title.clone();
                            view! {
                                <div class=class style=style title=title role="cell" data-testid="leave-bar">
                                    <span class="sr-only">{spoken}</span>
                                    {wide.then(|| view! { <span aria-hidden="true">{label}</span> })}
                                </div>
                            }
                        }).collect_view()}
                    }
                }).collect_view()}
            </div>
        </div>
    }
    .into_any()
}

/// The days to ask the API for. Whatever waits for a decision has to be found, so open requests are looked for from a
/// year back to a year ahead (the API takes at most two years at once); it knows best how much of the others to show.
fn asked_days(status: &str, today: &str) -> (Option<String>, Option<String>) {
    if status == "pending" { (super::shift_day(today, -365), super::shift_day(today, 365)) } else { (None, None) }
}

#[component]
pub fn Requests(#[prop(optional)] entered: Option<RwSignal<u32>>) -> impl IntoView {
    let session = use_session();
    let decides = session.is(api::Role::Hr) || session.manages();
    let status = RwSignal::new(if decides { "pending".to_owned() } else { String::new() });
    let data: Loaded<Vec<api::LeaveRow>> = Loaded::new(move || {
        let s = status.get();
        if let Some(entered) = entered {
            entered.track();
        }
        let (from, to) = asked_days(&s, &fmt::uae_today());
        let q = api::GetLeaveQuery { from, to, status: Some(s).filter(|s| !s.is_empty()), employee: None };
        async move { api::get_leave(&q).await }
    });
    let reload = Callback::new(move |_| data.refetch());
    let choices = [
        ("pending", t!("Waiting for a decision", "بانتظار القرار")),
        ("approved", t!("Approved", "معتمدة")),
        ("rejected", t!("Rejected", "مرفوضة")),
        ("cancelled", t!("Cancelled", "ملغاة")),
        ("", t!("All", "الكل")),
    ];
    view! {
        <section class="sheet pad">
            <div class="flex flex-wrap items-center gap-2" role="group" aria-label=t!("Show", "اعرض")>
                {choices.into_iter().map(|(key, label)| view! {
                    <button
                        class="choice"
                        aria-pressed=move || (status.get() == key).to_string()
                        data-testid=format!("leave-filter-{}", if key.is_empty() { "all" } else { key })
                        on:click=move |_| status.set(key.to_owned())
                    >
                        {label}
                    </button>
                }).collect_view()}
                <span class="small muted sm:ms-auto">{move || if status.get() == "pending" {
                    t!("From a year back to a year ahead.", "من سنة مضت إلى سنة قادمة.")
                } else {
                    t!("From two months back to four months ahead.", "من شهرين مضيا إلى أربعة أشهر قادمة.")
                }}</span>
            </div>
            {move || match data.get() {
                None => view! { <div class="mt-3"><SkeletonRows rows=5/></div> }.into_any(),
                Some(Err(e)) => view! { <div class="mt-5"><ErrorPanel error=e retry=reload/></div> }.into_any(),
                Some(Ok(rows)) if rows.is_empty() => view! {
                    <div class="mt-5"><Empty title=t!("No requests here", "لا توجد طلبات هنا") body=t!("Requests that match the filter appear here.", "تظهر هنا الطلبات المطابقة للتصفية.") icon="calendar"/></div>
                }.into_any(),
                Some(Ok(rows)) => view! { <RequestTable rows=rows reload=reload/> }.into_any(),
            }}
        </section>
    }
}

#[component]
fn RequestTable(rows: Vec<api::LeaveRow>, reload: Callback<()>) -> impl IntoView {
    let toasts = use_toasts();
    let session = use_session();
    let hr = session.is(api::Role::Hr);
    let me = session.employee_id();
    let busy = RwSignal::new(None::<String>);
    let reject_for = RwSignal::new(None::<api::LeaveRow>);
    let reject_open = RwSignal::new(false);
    let withdraw_for = RwSignal::new(None::<api::LeaveRow>);
    let withdraw_open = RwSignal::new(false);
    let approve = move |id: String| {
        if busy.get_untracked().is_some() {
            return;
        }
        busy.set(Some(id.clone()));
        leptos::task::spawn_local(async move {
            match api::post_leave_decision(&id, &api::Decision { approve: true, note: None }).await {
                // The buttons stay off until the list that comes now replaces them.
                Ok(()) => {
                    toasts.ok(t!("Leave approved", "تم اعتماد الإجازة"));
                    reload.try_run(());
                }
                Err(e) => {
                    toasts.error(&e);
                    busy.try_set(None);
                    // Decided by somebody else meanwhile: the list shows it.
                    if e.conflict() {
                        reload.try_run(());
                    }
                }
            }
        });
    };
    view! {
        <ul class="requests mt-4">
            {rows.into_iter().map(|r| {
                let id = r.id.clone();
                let id_busy = r.id.clone();
                let row = StoredValue::new(r.clone());
                let can_withdraw = hr && r.status == "approved" && me.as_deref() != Some(r.employee_id.as_str());
                // Not employed on every one of its days: the API refuses to approve it, so only Reject is offered.
                let can_approve = r.can_approve;
                view! {
                    <li class=if r.status == "pending" { "request wait" } else { "request" } data-testid="request-row">
                        <div class="person">
                            <Face name=i18n::text(&r.name)/>
                            <span><b class="break-words">{i18n::text(&r.name)}</b><small><span class="code">{r.employee_no.clone()}</span>{format!(" · {}", i18n::text(&r.department))}</small></span>
                        </div>
                        <div class="min-w-0">
                            <p class="font-semibold">{leave_kind(r.kind)}</p>
                            <p class="small muted">{format!("{} – {} · {}", day(&r.start_date), day(&r.end_date), counted_i(r.days, Counted::Day))}</p>
                        </div>
                        <div class="min-w-0">
                            {(!r.reason.is_empty()).then(|| view! { <p class="break-words">{r.reason.clone()}</p> })}
                            {(!r.decision_note.is_empty()).then(|| view! { <p class="small muted break-words">{format!("{}: {}", t!("Note", "ملاحظة"), r.decision_note)}</p> })}
                            {(r.status == "pending" && me.as_deref() == Some(r.employee_id.as_str())).then(|| view! {
                                <p class="small muted">{t!("Your own request: your manager decides.", "طلبك أنت: يقرر فيه مديرك.")}</p>
                            })}
                            {(r.can_decide && !can_approve).then(|| view! {
                                <p class="small font-semibold text-accent-ink" data-testid="leave-past-last-day">
                                    {t!("Runs past the last day at work", "تمتد إلى ما بعد آخر يوم عمل")}
                                </p>
                            })}
                        </div>
                        <div class="answers flex flex-wrap items-center gap-2 lg:justify-end">
                            {(!r.can_decide).then(|| view! { <StateChip state=r.status.clone()/> })}
                            {can_withdraw.then(|| view! {
                                <button class="btn btn-ghost btn-sm" data-testid="leave-withdraw" on:click=move |_| {
                                    withdraw_for.set(Some(row.get_value()));
                                    withdraw_open.set(true);
                                }>
                                    <Icon name="undo" class="h-4 w-4"/>
                                    {t!("Withdraw", "اسحب")}
                                </button>
                            })}
                            {r.can_decide.then(|| view! {
                                <button
                                    class="btn btn-ghost btn-sm"
                                    data-testid="leave-reject"
                                    disabled=move || busy.get().is_some()
                                    on:click=move |_| {
                                        reject_for.set(Some(row.get_value()));
                                        reject_open.set(true);
                                    }
                                >
                                    {t!("Reject", "ارفض")}
                                </button>
                                {can_approve.then(|| view! {
                                    <button
                                        class="btn btn-primary btn-sm"
                                        data-testid="leave-approve"
                                        disabled=move || busy.get().is_some()
                                        on:click=move |_| approve(id.clone())
                                    >
                                        {move || if busy.get().as_deref() == Some(id_busy.as_str()) {
                                            view! { <Spinner/> }.into_any()
                                        } else {
                                            view! { <Icon name="check" class="h-4 w-4"/> }.into_any()
                                        }}
                                        {t!("Approve", "اعتمد")}
                                    </button>
                                })}
                            })}
                        </div>
                    </li>
                }
            }).collect_view()}
        </ul>
        <RejectDialog row=reject_for open=reject_open reload=reload/>
        {hr.then(|| view! { <WithdrawDialog row=withdraw_for open=withdraw_open reload=reload/> })}
    }
}

#[component]
fn RejectDialog(row: RwSignal<Option<api::LeaveRow>>, open: RwSignal<bool>, reload: Callback<()>) -> impl IntoView {
    let toasts = use_toasts();
    let note = RwSignal::new(String::new());
    let error = RwSignal::new(None::<ApiError>);
    let busy = RwSignal::new(false);
    on_open(open, move || {
        note.set(String::new());
        error.set(None);
    });
    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let Some(r) = row.get_untracked() else { return };
        let request = api::Decision {
            approve: false,
            note: Some(note.get_untracked().trim().to_owned()).filter(|s| !s.is_empty()),
        };
        if busy.get_untracked() {
            return;
        }
        busy.set(true);
        error.set(None);
        leptos::task::spawn_local(async move {
            match api::post_leave_decision(&r.id, &request).await {
                Ok(()) => {
                    open.set(false);
                    note.set(String::new());
                    toasts.ok(t!("Leave rejected", "تم رفض الإجازة"));
                    reload.try_run(());
                }
                Err(e) => error.set(Some(e)),
            }
            busy.set(false);
        });
    };
    view! {
        <Modal open=open title=t!("Reject the request", "رفض الطلب") testid="reject-dialog">
            <form class="space-y-4" on:submit=submit>
                {move || row.get().map(|r| view! {
                    <p class="text-sm text-ink-2">
                        {format!("{}: {}, {} – {}", i18n::text(&r.name), leave_kind(r.kind), day(&r.start_date), day(&r.end_date))}
                    </p>
                })}
                <label class="block">
                    <span class="label">{t!("Why (the employee sees this)", "السبب (يراه الموظف)")}</span>
                    <textarea class="field min-h-24" maxlength="300" data-testid="reject-note" prop:value=move || note.get() on:input=move |ev| note.set(event_target_value(&ev))></textarea>
                </label>
                <FormError error=error/>
                <div class="foot">
                    <button type="button" class="btn btn-ghost" on:click=move |_| open.set(false)>{t!("Cancel", "إلغاء")}</button>
                    <button type="submit" class="btn btn-danger" disabled=move || busy.get() data-testid="reject-submit">{t!("Reject", "ارفض")}</button>
                </div>
            </form>
        </Modal>
    }
}

/// HR takes back approved leave that did not happen (the person came to work after all).
#[component]
fn WithdrawDialog(row: RwSignal<Option<api::LeaveRow>>, open: RwSignal<bool>, reload: Callback<()>) -> impl IntoView {
    let toasts = use_toasts();
    let note = RwSignal::new(String::new());
    let error = RwSignal::new(None::<ApiError>);
    let busy = RwSignal::new(false);
    on_open(open, move || {
        note.set(String::new());
        error.set(None);
    });
    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let Some(r) = row.get_untracked() else { return };
        let request = api::WithdrawNote { note: note.get_untracked().trim().to_owned() };
        if busy.get_untracked() {
            return;
        }
        busy.set(true);
        error.set(None);
        leptos::task::spawn_local(async move {
            match api::post_leave_withdraw(&r.id, &request).await {
                Ok(()) => {
                    open.set(false);
                    note.set(String::new());
                    toasts.ok(t!(
                        "Leave withdrawn; the days are back in the balance.",
                        "سُحبت الإجازة وعادت الأيام إلى الرصيد."
                    ));
                    reload.try_run(());
                }
                Err(e) => error.set(Some(e)),
            }
            busy.set(false);
        });
    };
    view! {
        <Modal open=open title=t!("Withdraw approved leave", "سحب إجازة معتمدة") testid="withdraw-dialog">
            <form class="space-y-4" on:submit=submit>
                {move || row.get().map(|r| view! {
                    <p class="text-sm text-ink-2">{format!("{}: {}, {} – {}", i18n::text(&r.name), leave_kind(r.kind), day(&r.start_date), day(&r.end_date))}</p>
                })}
                <label class="block">
                    <span class="label">{t!("Why the leave did not happen (3 to 300 characters)", "لماذا لم تتم الإجازة (من 3 إلى 300 حرف)")}</span>
                    <textarea class="field min-h-24" required minlength="3" maxlength="300" data-testid="withdraw-note" prop:value=move || note.get() on:input=move |ev| note.set(event_target_value(&ev))></textarea>
                </label>
                <FormError error=error/>
                <div class="foot">
                    <button type="button" class="btn btn-ghost" on:click=move |_| open.set(false)>{t!("Cancel", "إلغاء")}</button>
                    <button type="submit" class="btn btn-primary" disabled=move || busy.get() data-testid="withdraw-submit">{t!("Withdraw", "اسحب")}</button>
                </div>
            </form>
        </Modal>
    }
}

#[component]
fn Holidays() -> impl IntoView {
    let session = use_session();
    let hr = session.is(api::Role::Hr);
    let this_year: i32 = fmt::uae_today().get(..4).and_then(|y| y.parse().ok()).unwrap_or(2026);
    let year = RwSignal::new(this_year);
    let data: Loaded<Vec<api::HolidayView>> = Loaded::new(move || {
        let y = year.get();
        async move { api::get_holidays(&api::GetHolidaysQuery { year: Some(y) }).await }
    });
    let reload = Callback::new(move |_| data.refetch());
    let editing = RwSignal::new(None::<api::HolidayView>);
    let open = RwSignal::new(false);
    let add = move |_| {
        editing.set(None);
        open.set(true);
    };
    view! {
        <section class="sheet pad">
            <div class="head items-center">
                <div class="flex items-center gap-1.5">
                    <button class="btn-icon -ms-2.5" aria-label=t!("Year before", "السنة السابقة") on:click=move |_| year.update(|y| *y -= 1)><Icon name="back" class="flip h-[18px] w-[18px]"/></button>
                    <h2 class="num min-w-16 text-center" aria-live="polite">{move || year.get()}</h2>
                    <button class="btn-icon" aria-label=t!("Year after", "السنة التالية") on:click=move |_| year.update(|y| *y += 1)><Icon name="next" class="flip h-[18px] w-[18px]"/></button>
                </div>
                {hr.then(|| view! {
                    <button class="btn btn-primary btn-sm" data-testid="add-holiday" on:click=add><Icon name="plus" class="h-4 w-4"/>{t!("Add a holiday", "أضف عطلة")}</button>
                })}
            </div>
            <p class="small muted mt-2 max-w-3xl">{t!("Islamic holidays follow the Hijri calendar: they are announced when the moon is sighted and can move by a day. A change here recalculates the open months it touches.", "تتبع العطل الإسلامية التقويم الهجري: يُعلن عنها عند رؤية الهلال وقد تتغير بيوم. أي تعديل هنا يعيد احتساب الأشهر المفتوحة التي يمسها.")}</p>
            {move || match data.get() {
                None => view! { <div class="mt-3"><SkeletonRows rows=6/></div> }.into_any(),
                Some(Err(e)) => view! { <div class="mt-5"><ErrorPanel error=e retry=reload/></div> }.into_any(),
                Some(Ok(list)) if list.is_empty() => view! { <div class="mt-5"><Empty title=t!("No public holidays on file for this year", "لا توجد عطل رسمية مسجلة لهذه السنة") icon="calendar"/></div> }.into_any(),
                Some(Ok(list)) => view! {
                    <ul class="rows mt-3">
                        {list.into_iter().map(|h| {
                            let date = fmt::ymd(&h.day).unwrap_or((2026, 1, 1));
                            let wd = weekday_name(weekday(date));
                            let edit = h.clone();
                            view! {
                                <li class="flex flex-wrap items-center gap-x-4 gap-y-2" data-testid="holiday-row">
                                    <div class="date-stub">
                                        <b class="num">{date.2}</b>
                                        <span>{fmt::month_short(lang(), date.1)}</span>
                                    </div>
                                    <div class="min-w-0 flex-1 max-sm:basis-[calc(100%-5rem)]">
                                        <p class="font-semibold">{i18n::text(&h.name)}</p>
                                        <p class="small muted">{format!("{wd}{} {}", t!(",", "،"), day(&h.day))}</p>
                                    </div>
                                    <div class="flex flex-wrap items-center gap-2">
                                        {h.hijri.then(|| view! { <span class="chip chip-info">{t!("Hijri calendar", "التقويم الهجري")}</span> })}
                                        {if h.confirmed {
                                            view! { <span class="chip chip-ok"><Icon name="check" class="h-3 w-3"/>{t!("Confirmed", "مؤكدة")}</span> }.into_any()
                                        } else {
                                            view! { <span class="chip chip-warn">{t!("Expected", "متوقعة")}</span> }.into_any()
                                        }}
                                        {hr.then(|| view! {
                                            <button class="btn btn-ghost btn-sm" data-testid="edit-holiday" on:click=move |_| {
                                                editing.set(Some(edit.clone()));
                                                open.set(true);
                                            }>{t!("Change", "عدّل")}</button>
                                        })}
                                    </div>
                                </li>
                            }
                        }).collect_view()}
                    </ul>
                }.into_any(),
            }}
        </section>
        {hr.then(|| view! { <HolidayDialog editing=editing open=open reload=reload/> })}
    }
}

fn weekday_name(w: u32) -> &'static str {
    match w {
        0 => t!("Monday", "الإثنين"),
        1 => t!("Tuesday", "الثلاثاء"),
        2 => t!("Wednesday", "الأربعاء"),
        3 => t!("Thursday", "الخميس"),
        4 => t!("Friday", "الجمعة"),
        5 => t!("Saturday", "السبت"),
        _ => t!("Sunday", "الأحد"),
    }
}

#[component]
fn HolidayDialog(
    editing: RwSignal<Option<api::HolidayView>>,
    open: RwSignal<bool>,
    reload: Callback<()>,
) -> impl IntoView {
    let toasts = use_toasts();
    let day_value = RwSignal::new(String::new());
    let en = RwSignal::new(String::new());
    let ar = RwSignal::new(String::new());
    let hijri = RwSignal::new(false);
    let confirmed = RwSignal::new(true);
    let error = RwSignal::new(None::<ApiError>);
    let busy = RwSignal::new(false);
    // Fill the form each time it opens.
    Effect::new(move |_| {
        if open.get() {
            let h = editing.get_untracked();
            day_value.set(h.as_ref().map(|h| h.day.clone()).unwrap_or_else(fmt::uae_today));
            en.set(h.as_ref().map(|h| h.name.en.clone()).unwrap_or_default());
            ar.set(h.as_ref().map(|h| h.name.ar.clone()).unwrap_or_default());
            hijri.set(h.as_ref().is_some_and(|h| h.hijri));
            confirmed.set(h.as_ref().is_none_or(|h| h.confirmed));
            error.set(None);
        }
    });
    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let old = editing.get_untracked().map(|h| h.day);
        let request = api::SetHoliday {
            holiday: api::HolidayView {
                confirmed: confirmed.get_untracked(),
                day: day_value.get_untracked(),
                hijri: hijri.get_untracked(),
                name: api::Text { en: en.get_untracked().trim().to_owned(), ar: ar.get_untracked().trim().to_owned() },
            },
            replaces: old,
        };
        if busy.get_untracked() {
            return;
        }
        busy.set(true);
        error.set(None);
        leptos::task::spawn_local(async move {
            match api::put_holidays(&request).await {
                Ok(()) => {
                    open.set(false);
                    toasts.ok(t!(
                        "Holiday saved; open months are calculated again.",
                        "حُفظت العطلة؛ وسيُعاد احتساب الأشهر المفتوحة."
                    ));
                    reload.try_run(());
                }
                Err(e) => error.set(Some(e)),
            }
            busy.set(false);
        });
    };
    let remove = move |_| {
        let Some(h) = editing.get_untracked() else { return };
        if busy.get_untracked() {
            return;
        }
        busy.set(true);
        error.set(None);
        leptos::task::spawn_local(async move {
            match api::delete_holidays_one(&h.day).await {
                Ok(()) => {
                    open.set(false);
                    toasts.ok(t!("Holiday removed", "حُذفت العطلة"));
                    reload.try_run(());
                }
                Err(e) => error.set(Some(e)),
            }
            busy.set(false);
        });
    };
    let title = Signal::derive(move || {
        if editing.get().is_some() {
            t!("Change the holiday", "عدّل العطلة").to_owned()
        } else {
            t!("Add a holiday", "أضف عطلة").to_owned()
        }
    });
    view! {
        <Modal open=open title=title testid="holiday-dialog">
            <form class="space-y-4" on:submit=submit>
                <label class="block">
                    <span class="label">{t!("Day", "اليوم")}</span>
                    <input class="field" type="date" required data-testid="holiday-day" prop:value=move || day_value.get() on:input=move |ev| day_value.set(event_target_value(&ev))/>
                </label>
                <div class="grid gap-3 sm:grid-cols-2">
                    <label class="block">
                        <span class="label">{t!("Name in English", "الاسم بالإنجليزية")}</span>
                        <input class="field" required minlength="3" maxlength="80" data-testid="holiday-en" prop:value=move || en.get() on:input=move |ev| en.set(event_target_value(&ev))/>
                    </label>
                    <label class="block">
                        <span class="label">{t!("Name in Arabic", "الاسم بالعربية")}</span>
                        <input class="field" required minlength="2" maxlength="80" dir="rtl" data-testid="holiday-ar" prop:value=move || ar.get() on:input=move |ev| ar.set(event_target_value(&ev))/>
                    </label>
                </div>
                <label class="flex items-center gap-2.5">
                    <input type="checkbox" class="check" prop:checked=move || hijri.get() on:change=move |ev| hijri.set(event_target_checked(&ev))/>
                    {t!("Follows the Hijri calendar (can move)", "يتبع التقويم الهجري (قد يتغير)")}
                </label>
                <label class="flex items-center gap-2.5">
                    <input type="checkbox" class="check" prop:checked=move || confirmed.get() on:change=move |ev| confirmed.set(event_target_checked(&ev))/>
                    {t!("Announced (confirmed)", "تم الإعلان عنها (مؤكدة)")}
                </label>
                <FormError error=error/>
                <div class="foot !justify-between">
                    {move || editing.get().is_some().then(|| view! {
                        <button type="button" class="btn btn-ghost text-danger" disabled=move || busy.get() data-testid="holiday-remove" on:click=remove>{t!("Remove", "احذف")}</button>
                    })}
                    <div class="ms-auto flex gap-2">
                        <button type="button" class="btn btn-ghost" on:click=move |_| open.set(false)>{t!("Cancel", "إلغاء")}</button>
                        <button type="submit" class="btn btn-primary" disabled=move || busy.get() data-testid="holiday-submit">{t!("Save", "احفظ")}</button>
                    </div>
                </div>
            </form>
        </Modal>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(id: &str, who: &str, from: &str, to: &str, status: &str) -> api::LeaveRow {
        api::LeaveRow {
            can_approve: false,
            can_decide: false,
            created_at: "2026-11-01T08:00:00Z".into(),
            days: 3,
            decision_note: String::new(),
            department: api::Text { en: "Finance".into(), ar: String::new() },
            employee_id: who.into(),
            employee_no: format!("E-{who}"),
            end_date: to.into(),
            id: id.into(),
            kind: api::LeaveKind::Annual,
            name: api::Text { en: format!("Person {who}"), ar: String::new() },
            reason: String::new(),
            start_date: from.into(),
            status: status.into(),
        }
    }

    #[test]
    fn months_have_their_bounds() {
        assert_eq!(month_bounds("2026-12"), ("2026-12-01".into(), "2026-12-31".into(), 31));
        assert_eq!(month_bounds("2028-02"), ("2028-02-01".into(), "2028-02-29".into(), 29));
    }

    #[test]
    fn leave_is_clipped_to_the_month_and_grouped_by_person() {
        let rows = vec![
            row("1", "a", "2026-11-28", "2026-12-03", "approved"),
            row("2", "b", "2026-12-10", "2026-12-11", "pending"),
            row("3", "a", "2026-12-20", "2027-01-04", "approved"),
            row("4", "c", "2026-12-15", "2026-12-16", "rejected"),
            row("5", "d", "2027-01-02", "2027-01-05", "approved"),
        ];
        let l = lanes(&rows, "2026-12");
        assert_eq!(l.len(), 2, "rejected and outside leave are left out");
        assert_eq!(l[0].employee_id, "a");
        assert_eq!((l[0].spans[0].first, l[0].spans[0].last), (1, 3));
        assert_eq!((l[0].spans[1].first, l[0].spans[1].last), (20, 31));
        assert!(l[1].spans[0].pending);
        assert_eq!((l[1].spans[0].first, l[1].spans[0].last), (10, 11));
    }

    #[test]
    fn open_requests_are_looked_for_a_year_around_today() {
        let (from, to) = asked_days("pending", "2026-12-23");
        assert_eq!((from.as_deref(), to.as_deref()), (Some("2025-12-23"), Some("2027-12-23")));
        // The API takes 731 days at most.
        let days = super::super::days_between(&from.unwrap_or_default(), &to.unwrap_or_default());
        assert!(days.is_some_and(|d| d <= 731), "{days:?}");
        assert_eq!(asked_days("approved", "2026-12-23"), (None, None));
    }
}
