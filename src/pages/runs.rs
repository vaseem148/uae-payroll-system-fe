//! Payroll runs, newest first; HR opens the next month here.

use super::{Loaded, next_period};
use crate::api::{self, ApiError};
use crate::app::{NotAllowed, allowed};
use crate::format as fmt;
use crate::i18n;
use crate::plural::{Counted, counted_i};
use crate::session::{Area, use_session};
use crate::t;
use crate::ui::ribbon::{self, Key, Part, PayRibbon};
use crate::ui::{
    Empty, ErrorPanel, FormError, Icon, Modal, Money, PageHeader, SkeletonRows, StatusChip, day, on_open, period,
    use_toasts,
};
use leptos::prelude::*;
use leptos_router::hooks::use_navigate;

#[component]
pub fn Runs() -> impl IntoView {
    if !allowed(Area::Runs) {
        return view! { <NotAllowed/> }.into_any();
    }
    let session = use_session();
    let runs: Loaded<Vec<api::RunSummary>> = Loaded::new(api::get_runs);
    let open = RwSignal::new(false);
    let hr = session.is(api::Role::Hr);
    view! {
        <div class="sheet parts under-coupons">
        <div class="piece pad !pb-5 dotted-bottom">
        <PageHeader
            title=t!("Payroll runs", "مسيرات الرواتب").to_owned()
            subtitle=t!("One run a month: calculated, reviewed, approved by someone else, paid through WPS, then locked.", "مسير واحد لكل شهر: يُحتسب ويُراجع ويعتمده شخص آخر ويُدفع عبر نظام حماية الأجور ثم يُقفل.").to_owned()
        >
            {hr.then(|| view! {
                <button class="btn btn-primary" data-testid="new-run" on:click=move |_| open.set(true)>
                    <Icon name="plus" class="h-4 w-4"/>
                    {t!("Open the next month", "افتح الشهر التالي")}
                </button>
            })}
        </PageHeader>
        <div class="no-phone mt-4">
            <Key parts=vec![Part::Basic, Part::Allowances, Part::Overtime, Part::Once, Part::Off]/>
        </div>
        </div>
        {move || match runs.get() {
            None => view! { <div class="piece pad"><SkeletonRows rows=8/></div> }.into_any(),
            Some(Err(e)) => view! { <div class="piece pad"><ErrorPanel error=e retry=Callback::new(move |_| runs.refetch())/></div> }.into_any(),
            Some(Ok(list)) if list.is_empty() => view! {
                <div class="piece pad">
                    <Empty title=t!("No payroll run yet", "لا يوجد مسير رواتب بعد") body=t!("HR opens the first month to start.", "تفتح الموارد البشرية الشهر الأول للبدء.") icon="runs"/>
                </div>
            }.into_any(),
            Some(Ok(list)) => view! { <RunList list=list/> }.into_any(),
        }}
        </div>
        // After the months: what comes later must not push down what is already being read.
        {move || runs.get().is_some().then(|| view! { <Corrections hr=hr/> })}
        {move || runs.get().and_then(Result::ok).map(|list| {
            let suggested = list
                .first()
                .map(|r| next_period(&r.period))
                .unwrap_or_else(|| fmt::uae_today().get(..7).unwrap_or("2026-12").to_owned());
            view! { <NewRun open=open suggested=suggested/> }
        })}
    }
    .into_any()
}

/// The months of a year, newest first. What is still open lies on top, on yellow.
#[component]
fn RunList(list: Vec<api::RunSummary>) -> impl IntoView {
    let top = list.iter().filter_map(|r| r.gross.parse::<f64>().ok()).fold(1.0, f64::max);
    let (open, sealed): (Vec<_>, Vec<_>) = list.into_iter().partition(|r| r.status != api::Status::Locked);
    let mut years: Vec<(String, Vec<api::RunSummary>)> = Vec::new();
    for r in sealed {
        let year = r.period.get(..4).unwrap_or_default().to_owned();
        match years.last_mut() {
            Some((y, months)) if *y == year => months.push(r),
            _ => years.push((year, vec![r])),
        }
    }
    let waits = !open.is_empty();
    let more = !years.is_empty();
    view! {
        {waits.then(|| view! {
            <ul class=if more { "piece copy-yellow tear-bottom rows px-[34px] py-3 max-md:px-[18px]" } else { "piece copy-yellow rows px-[34px] py-3 max-md:px-[18px]" }>
                {open.into_iter().map(|r| view! { <RunRow r=r top=top/> }).collect_view()}
            </ul>
        })}
        {more.then(|| view! {
            <div class=if waits { "piece tear-top pad" } else { "piece pad" }>
                {years.into_iter().map(|(year, months)| view! {
                    <section class="year">
                        <h2 class="num">{year}</h2>
                        <ul class="rows">{months.into_iter().map(|r| view! { <RunRow r=r top=top/> }).collect_view()}</ul>
                    </section>
                }).collect_view()}
            </div>
        })}
    }
}

#[component]
fn NewRun(open: RwSignal<bool>, suggested: String) -> impl IntoView {
    let navigate = use_navigate();
    let toasts = use_toasts();
    let month = RwSignal::new(suggested);
    let busy = RwSignal::new(false);
    let error = RwSignal::new(None::<ApiError>);
    let navigate = StoredValue::new_local(navigate);
    on_open(open, move || error.set(None));
    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        if busy.get_untracked() {
            return;
        }
        busy.set(true);
        error.set(None);
        let request = api::NewRun { period: month.get_untracked() };
        leptos::task::spawn_local(async move {
            match api::post_runs(&request).await {
                Ok(created) => {
                    open.set(false);
                    toasts.ok(format!("{} {}", t!("Opened", "تم فتح"), period(&request.period)));
                    navigate.try_with_value(|n| n(&i18n::href(&format!("/runs/{}", created.id)), Default::default()));
                }
                Err(e) => error.set(Some(e)),
            }
            busy.set(false);
        });
    };
    view! {
        <Modal open=open title=t!("Open the next month", "افتح الشهر التالي") testid="new-run-dialog">
            <form class="space-y-4" on:submit=submit>
                <label class="block">
                    <span class="label">{t!("Month", "الشهر")}</span>
                    <input class="field" type="month" required data-testid="new-run-month" prop:value=move || month.get() on:input=move |ev| month.set(event_target_value(&ev))/>
                </label>
                <p class="note small">{t!("Months follow each other: the month before must be paid first. The rule set in force on the first day is used.", "تتوالى الأشهر: يجب دفع الشهر السابق أولًا. وتُستخدم مجموعة القواعد السارية في أول يوم.")}</p>
                <FormError error=error/>
                <div class="foot">
                    <button type="button" class="btn btn-ghost" on:click=move |_| open.set(false)>{t!("Cancel", "إلغاء")}</button>
                    <button type="submit" class="btn btn-primary" disabled=move || busy.get() data-testid="new-run-submit">{t!("Open the month", "افتح الشهر")}</button>
                </div>
            </form>
        </Modal>
    }
}

/// Why a locked month changed. The API joins several reasons with "; "; its own ones are in words of both languages here,
/// what a person wrote stays as it is.
fn reasons(joined: &str) -> Vec<String> {
    joined
        .split("; ")
        .map(str::trim)
        .filter(|r| !r.is_empty())
        .map(|r| {
            let known = match r {
                "Contract changed" => t!("Contract changed", "تغير العقد"),
                "Employment ends" => t!("Employment ends", "انتهاء الخدمة"),
                "The employee stays" => t!("The employee stays", "الموظف باقٍ"),
                "New employee" => t!("New employee", "موظف جديد"),
                "Pay item" => t!("Pay item added", "أُضيف بند راتب"),
                "Pay item removed" => t!("Pay item removed", "حُذف بند راتب"),
                "Salary advance" => t!("Salary advance given", "مُنحت سلفة على الراتب"),
                "Salary advance removed" => t!("Salary advance removed", "حُذفت سلفة على الراتب"),
                "Time recorded" => t!("Hours entered", "أُدخلت ساعات"),
                "Time removed" => t!("Hours removed", "حُذفت ساعات"),
                "Leave approved" => t!("Leave approved", "اعتُمدت إجازة"),
                "Leave withdrawn" => t!("Leave withdrawn", "سُحبت إجازة"),
                "Imported item" => t!("Pay item from a file", "بند راتب من ملف"),
                "Imported time" => t!("Hours from a file", "ساعات من ملف"),
                "Back-dated promotion" => t!("Back-dated promotion", "ترقية بأثر رجعي"),
                other => return other.to_owned(),
            };
            known.to_owned()
        })
        .collect()
}

/// Changes that reach back into a locked month. The next open run pays them; when none will (the person has left), HR
/// closes them with a note.
#[component]
fn Corrections(hr: bool) -> impl IntoView {
    let list: Loaded<Vec<api::Correction>> = Loaded::new(api::get_corrections);
    let closing = RwSignal::new(None::<api::Correction>);
    let open = RwSignal::new(false);
    let reload = Callback::new(move |_| list.refetch());
    view! {
        {move || match list.get() {
            Some(Ok(items)) if !items.is_empty() => view! {
                <section class="sheet pad" data-testid="corrections">
                    <div>
                        <h2>{t!("Corrections of locked months", "تصحيحات الأشهر المقفلة")}</h2>
                        <p class="small muted mt-1">{t!("A change that reaches back into a locked month is paid in the next open run.", "التغيير الذي يمس شهرًا مقفلًا يُدفع في المسير المفتوح التالي.")}</p>
                    </div>
                    <ul class="rows mt-2">
                        {items.into_iter().map(|c| {
                            let row = c.clone();
                            view! {
                                <li class="flex flex-wrap items-center gap-3" data-testid="correction-row">
                                    <div class="min-w-0 flex-1 basis-60">
                                        <p class="font-semibold">{i18n::text(&c.name)} " " <span class="code">{c.employee_no}</span></p>
                                        <p class="small muted">{period(&c.period)}</p>
                                        <ul class="small muted break-words" data-testid="correction-reasons">
                                            {reasons(&c.reason).into_iter().map(|r| view! { <li>{r}</li> }).collect_view()}
                                        </ul>
                                    </div>
                                    {if c.payable {
                                        view! { <span class="chip chip-info">{t!("Paid in the next run", "يُدفع في المسير التالي")}</span> }.into_any()
                                    } else {
                                        view! { <span class="chip chip-warn">{t!("No open run will pay it", "لن يدفعه أي مسير مفتوح")}</span> }.into_any()
                                    }}
                                    {hr.then(|| view! {
                                        <button class="btn btn-ghost btn-sm" data-testid="correction-close" on:click=move |_| {
                                            closing.set(Some(row.clone()));
                                            open.set(true);
                                        }>{t!("Close", "أغلق")}</button>
                                    })}
                                </li>
                            }
                        }).collect_view()}
                    </ul>
                </section>
            }.into_any(),
            Some(Err(e)) => view! { <ErrorPanel error=e retry=reload/> }.into_any(),
            _ => ().into_any(),
        }}
        {hr.then(|| view! { <CloseCorrection item=closing open=open reload=reload/> })}
    }
}

#[component]
fn CloseCorrection(
    item: RwSignal<Option<api::Correction>>,
    open: RwSignal<bool>,
    reload: Callback<()>,
) -> impl IntoView {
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
        let Some(c) = item.get_untracked() else { return };
        let request = api::Note { note: note.get_untracked().trim().to_owned() };
        if busy.get_untracked() {
            return;
        }
        busy.set(true);
        error.set(None);
        leptos::task::spawn_local(async move {
            match api::post_corrections_close(&c.id, &request).await {
                Ok(()) => {
                    open.set(false);
                    note.set(String::new());
                    toasts.ok(t!("Correction closed", "أُغلق التصحيح"));
                    reload.try_run(());
                }
                Err(e) => error.set(Some(e)),
            }
            busy.set(false);
        });
    };
    view! {
        <Modal open=open title=t!("Close the correction", "أغلق التصحيح") testid="correction-dialog">
            <form class="space-y-4" on:submit=submit>
                <label class="block">
                    <span class="label">{t!("Why it will not be paid (10 to 300 characters)", "لماذا لن يُدفع (من 10 إلى 300 حرف)")}</span>
                    <textarea class="field min-h-24" required minlength="10" maxlength="300" data-testid="correction-note" prop:value=move || note.get() on:input=move |ev| note.set(event_target_value(&ev))></textarea>
                </label>
                <FormError error=error/>
                <div class="foot">
                    <button type="button" class="btn btn-ghost" on:click=move |_| open.set(false)>{t!("Cancel", "إلغاء")}</button>
                    <button type="submit" class="btn btn-primary" disabled=move || busy.get() data-testid="correction-submit">{t!("Close it", "أغلقه")}</button>
                </div>
            </form>
        </Modal>
    }
}

/// One month: its ribbon is as long as its gross beside the largest month.
#[component]
fn RunRow(r: api::RunSummary, top: f64) -> impl IntoView {
    let href = i18n::href(&format!("/runs/{}", r.id));
    let share = r.gross.parse::<f64>().map_or(0.0, |g| (g / top * 100.0).clamp(0.0, 100.0));
    let open_issues = r.errors + r.unacknowledged;
    let draft = r.status == api::Status::Draft;
    let people = if draft {
        t!("Not calculated yet", "لم يُحتسب بعد").to_owned()
    } else {
        counted_i(r.headcount, Counted::Person)
    };
    let paid = r.paid_on.as_deref().map(|d| format!(" · {} {}", t!("Paid on", "دُفع في"), day(d)));
    view! {
        <li class="!p-0" data-testid="run-row">
            <a class="month-row" href=href>
                <span class="min-w-0">
                    <b class="block text-base font-semibold">{period(&r.period)}</b>
                    <span class="small muted">{people}<span class="no-phone">{paid}</span></span>
                </span>
                <span class="no-phone min-w-0">
                    {(share > 0.0).then(|| view! { <span class="block" style=format!("width:{share:.1}%")><PayRibbon parts=ribbon::of_run(&r) height=12/></span> })}
                </span>
                <span class="text-end">
                    {(!draft).then(|| view! {
                        <span class="block text-base font-semibold"><Money raw=r.net.clone()/></span>
                        <span class="small muted no-phone">{t!("Gross", "الإجمالي")} " " <Money raw=r.gross.clone()/></span>
                    })}
                    <span class="only-phone mt-1"><StatusChip status=r.status/></span>
                </span>
                <span class="no-phone flex flex-col items-end gap-1.5 min-[1100px]:w-44 min-[1100px]:flex-row min-[1100px]:flex-wrap min-[1100px]:justify-end">
                    {(open_issues > 0).then(|| view! { <span class={if r.errors > 0 { "chip chip-danger" } else { "chip chip-warn" }}>{format!("{} · {}", counted_i(r.errors, Counted::Error), counted_i(r.unacknowledged, Counted::Warning))}</span> })}
                    {r.stale.then(|| view! { <span class="chip chip-warn">{t!("Stale", "قديم")}</span> })}
                    <StatusChip status=r.status/>
                </span>
                <Icon name="next" class="flip h-4 w-4 text-ink-3"/>
            </a>
        </li>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_correction_may_have_several_reasons() {
        assert_eq!(reasons("Back-dated promotion"), ["Back-dated promotion"]);
        assert_eq!(
            reasons("Time removed; Leave approved; Agreed with the site manager"),
            ["Hours removed", "Leave approved", "Agreed with the site manager"]
        );
        assert!(reasons("").is_empty());
    }
}
