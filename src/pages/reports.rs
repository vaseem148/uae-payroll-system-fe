//! Reports: the payroll register, cost by department or branch, gratuity and leave provisions, the journal for the
//! ledger, and whether salaries reached people on time under the WPS rule. Every table can be saved as CSV.

use super::{Loaded, query, shift_period};
use crate::api::{self, ApiError};
use crate::app::{NotAllowed, allowed};
use crate::format as fmt;
use crate::i18n;
use crate::plural::{Counted, counted};
use crate::session::Area;
use crate::t;
use crate::ui::ribbon::{self, PayRibbon};
use crate::ui::{
    Bare, Empty, ErrorPanel, Icon, Money, PageHeader, SkeletonRows, Spinner, StateChip, Tabs, day, period, use_toasts,
};
use leptos::prelude::*;
use std::future::Future;

#[component]
pub fn Reports() -> impl IntoView {
    if !allowed(Area::Reports) {
        return view! { <NotAllowed/> }.into_any();
    }
    let tab = query("tab");
    let current = Signal::derive(move || {
        let t = tab.get();
        if t.is_empty() { "register".to_owned() } else { t }
    });
    let tabs = vec![
        ("register", t!("Payroll register", "سجل الرواتب")),
        ("cost", t!("Cost", "التكلفة")),
        ("provisions", t!("Provisions", "المخصصات")),
        ("journal", t!("Journal", "القيد المحاسبي")),
        ("wps", t!("WPS on time", "الالتزام بحماية الأجور")),
    ];
    view! {
        <div class="sheet">
        <div class="pad !pb-5"><PageHeader
            title=t!("Reports", "التقارير").to_owned()
            subtitle=t!("Figures straight from the payslips. Every report can be saved as a CSV file; reading salaries is logged.", "أرقام مأخوذة مباشرة من القسائم. يمكن حفظ كل تقرير كملف CSV؛ ويُسجل الاطلاع على الرواتب.")
        /></div>
        <div class="sheet-tabs"><Tabs tabs=tabs current=current base="/reports"/></div>
        </div>
        <section class="sheet pad">
        {move || match current.get().as_str() {
            "cost" => view! { <Cost/> }.into_any(),
            "provisions" => view! { <ProvisionsReport/> }.into_any(),
            "journal" => view! { <JournalReport/> }.into_any(),
            "wps" => view! { <Compliance/> }.into_any(),
            _ => view! { <RegisterReport/> }.into_any(),
        }}
        </section>
    }
    .into_any()
}

fn last_month() -> String {
    shift_period(fmt::uae_today().get(..7).unwrap_or("2026-12"), -1)
}

/// A month field and a CSV button, above a report of one month.
#[component]
fn MonthBar<F, Fut>(month: RwSignal<String>, csv: F, testid: &'static str) -> impl IntoView
where
    F: Fn(String) -> Fut + Copy + 'static,
    Fut: Future<Output = Result<(), ApiError>> + 'static,
{
    let toasts = use_toasts();
    let busy = RwSignal::new(false);
    let save = move |_| {
        if busy.get_untracked() {
            return;
        }
        busy.set(true);
        let m = month.get_untracked();
        leptos::task::spawn_local(async move {
            if let Err(e) = csv(m).await {
                toasts.error(&e);
            }
            busy.set(false);
        });
    };
    view! {
        <div class="flex flex-wrap items-end justify-between gap-3">
            <label class="block">
                <span class="label">{t!("Month", "الشهر")}</span>
                <input class="field w-48" type="month" data-testid="report-month" prop:value=move || month.get() on:change=move |ev| {
                    let v = event_target_value(&ev);
                    if v.len() == 7 {
                        month.set(v);
                    }
                }/>
            </label>
            <button class="btn btn-ghost" data-testid=testid disabled=move || busy.get() on:click=save>
                {move || if busy.get() { view! { <Spinner/> }.into_any() } else { view! { <Icon name="download" class="h-4 w-4"/> }.into_any() }}
                {t!("Save as CSV", "احفظ كملف CSV")}
            </button>
        </div>
    }
}

#[component]
fn RegisterReport() -> impl IntoView {
    let month = RwSignal::new(last_month());
    let data: Loaded<api::Register> = Loaded::new(move || {
        let q = api::GetReportsRegisterQuery { period: month.get(), format: None };
        async move { api::get_reports_register(&q).await }
    });
    let csv = move |m: String| async move {
        let name = format!("register-{m}.csv");
        api::get_reports_register_csv(&api::GetReportsRegisterQuery { period: m, format: None }, &name).await
    };
    view! {
        <MonthBar month=month csv=csv testid="register-csv"/>
        {move || match data.get() {
            None => view! { <div class="mt-4"><SkeletonRows rows=8/></div> }.into_any(),
            Some(Err(e)) => view! { <div class="mt-5"><ErrorPanel error=e retry=Callback::new(move |_| data.refetch())/></div> }.into_any(),
            Some(Ok(r)) => {
                let t = r.totals.clone();
                let ribbon = |basic: &str, allowances: &str, overtime: &str, other: &str, off: &str| {
                    ribbon::of_totals(basic, allowances, overtime, other, off)
                };
                view! {
                    <div class="mt-5 flex flex-wrap items-center gap-2">
                        <h2>{period(&r.period)}</h2>
                        <span class="muted">{counted(r.rows.len(), Counted::Payslip)}</span>
                        <StateChip state=r.status.clone()/>
                    </div>
                    <div data-testid="register">
                        <table class="table tight mt-2">
                            <thead>
                                <tr>
                                    <th>{t!("Employee", "الموظف")}</th>
                                    <th class="only-wide w-36">{t!("Made of", "يتكون من")}</th>
                                    <th class="end only-wide">{t!("Days", "الأيام")}</th>
                                    <th class="end only-wide">{t!("Basic", "الأساسي")}</th>
                                    <th class="end only-wide">{t!("Allowances", "البدلات")}</th>
                                    <th class="end only-wide">{t!("Overtime", "الإضافي")}</th>
                                    <th class="end only-wide">{t!("Other", "أخرى")}</th>
                                    <th class="end no-phone">{t!("Gross", "الإجمالي")}</th>
                                    <th class="end no-phone">{t!("Deductions", "الاستقطاعات")}</th>
                                    <th class="end">{t!("Net", "الصافي")}</th>
                                    <th class="end only-wide">{t!("Company contributions", "مساهمات الشركة")}</th>
                                </tr>
                            </thead>
                            <tbody>
                                {r.rows.into_iter().map(|row| {
                                    let parts = ribbon(&row.basic, &row.allowances, &row.overtime, &row.other, &row.deductions);
                                    view! {
                                        <tr data-testid="register-row">
                                            <td>
                                                <a class="reach block font-semibold hover:text-brand hover:underline" href=i18n::href(&format!("/payslips/{}", row.payslip_id))>{i18n::text(&row.name)}</a>
                                                <span class="muted"><span class="code">{row.employee_no.clone()}</span>{format!(" · {}", i18n::text(&row.department))}</span>
                                            </td>
                                            <td class="only-wide"><PayRibbon parts=parts height=12/></td>
                                            <td class="num end only-wide">{row.days_paid}</td>
                                            <td class="end only-wide"><Bare raw=row.basic.clone()/></td>
                                            <td class="end only-wide"><Bare raw=row.allowances.clone()/></td>
                                            <td class="end only-wide"><Bare raw=row.overtime.clone()/></td>
                                            <td class="end only-wide"><Bare raw=row.other.clone()/></td>
                                            <td class="end no-phone"><Bare raw=row.gross.clone()/></td>
                                            <td class="end no-phone"><Bare raw=row.deductions.clone()/></td>
                                            <td class="end font-semibold"><Bare raw=row.net.clone()/></td>
                                            <td class="end only-wide"><Bare raw=row.employer_cost.clone()/></td>
                                        </tr>
                                    }
                                }).collect_view()}
                            </tbody>
                            <tfoot>
                                <tr>
                                    <td>{t!("Total (AED)", "المجموع (درهم)")}</td>
                                    <td class="only-wide"><PayRibbon parts=ribbon(&t.basic, &t.allowances, &t.overtime, &t.other, &t.deductions) height=12/></td>
                                    <td class="only-wide"></td>
                                    <td class="end only-wide"><Bare raw=t.basic.clone()/></td>
                                    <td class="end only-wide"><Bare raw=t.allowances.clone()/></td>
                                    <td class="end only-wide"><Bare raw=t.overtime.clone()/></td>
                                    <td class="end only-wide"><Bare raw=t.other.clone()/></td>
                                    <td class="end no-phone"><Bare raw=t.gross.clone()/></td>
                                    <td class="end no-phone"><Bare raw=t.deductions.clone()/></td>
                                    <td class="end" data-testid="register-net"><Bare raw=t.net.clone()/></td>
                                    <td class="end only-wide"><Bare raw=t.employer_cost.clone()/></td>
                                </tr>
                            </tfoot>
                        </table>
                    </div>
                }.into_any()
            }
        }}
    }
}

/// Cost centres over the months asked for: their total and their share of all of it.
#[derive(Clone, Debug, PartialEq)]
pub struct CentreTotal {
    pub key: String,
    pub name: api::Text,
    pub cost_centre: String,
    pub gross: String,
    pub employer: String,
    pub total: String,
    /// Headcount in the last month of the range.
    pub headcount: i64,
}

pub fn centre_totals(rows: &[api::CostRow]) -> Vec<CentreTotal> {
    let last = rows.iter().map(|r| r.period.as_str()).max().unwrap_or("").to_owned();
    let mut keys: Vec<&str> = Vec::new();
    for r in rows {
        if !keys.contains(&r.key.as_str()) {
            keys.push(&r.key);
        }
    }
    let mut out: Vec<CentreTotal> = keys
        .into_iter()
        .filter_map(|k| {
            let mine: Vec<&api::CostRow> = rows.iter().filter(|r| r.key == k).collect();
            let first = mine.first()?;
            Some(CentreTotal {
                key: k.to_owned(),
                name: first.name.clone(),
                cost_centre: first.cost_centre.clone(),
                gross: fmt::sum(mine.iter().map(|r| r.gross.as_str())),
                employer: fmt::sum(mine.iter().map(|r| r.employer.as_str())),
                total: fmt::sum(mine.iter().map(|r| r.total.as_str())),
                headcount: mine.iter().filter(|r| r.period == last).map(|r| r.headcount).sum(),
            })
        })
        .collect();
    out.sort_by_key(|c| std::cmp::Reverse(cents(&c.total)));
    out
}

/// "12.50" -> "-12.50" and back.
pub fn negate(raw: &str) -> String {
    let s = raw.trim();
    s.strip_prefix('-').map_or_else(|| format!("-{s}"), str::to_owned)
}

/// An amount in fils, for sorting and shares.
pub fn cents(raw: &str) -> i128 {
    let s = fmt::sum([raw]);
    let negative = s.starts_with('-');
    let digits: String = s.chars().filter(char::is_ascii_digit).collect();
    let v = digits.parse::<i128>().unwrap_or(0);
    if negative { -v } else { v }
}

/// A part of a whole in tenths of a percent, rounded half up: 1,296 of 10,000 fils are 130 (13.0%).
fn tenths_of(part: i128, whole: i128) -> i128 {
    if whole <= 0 { 0 } else { (part * 2_000 + whole).div_euclid(whole * 2) }
}

#[component]
fn Cost() -> impl IntoView {
    let to = RwSignal::new(fmt::uae_today().get(..7).unwrap_or("2026-12").to_owned());
    let from = RwSignal::new(shift_period(&to.get_untracked(), -11));
    let by = RwSignal::new("department".to_owned());
    let data: Loaded<Vec<api::CostRow>> = Loaded::new(move || {
        let q = api::GetReportsCostQuery { from: from.get(), to: to.get(), by: Some(by.get()) };
        async move { api::get_reports_cost(&q).await }
    });
    let month_input = move |label: &'static str, value: RwSignal<String>, testid: &'static str| {
        view! {
            <label class="block">
                <span class="label">{label}</span>
                <input class="field w-44" type="month" data-testid=testid prop:value=move || value.get() on:change=move |ev| {
                    let v = event_target_value(&ev);
                    if v.len() == 7 {
                        value.set(v);
                    }
                }/>
            </label>
        }
    };
    view! {
        <div class="flex flex-wrap items-end gap-3">
            {month_input(t!("From", "من"), from, "cost-from")}
            {month_input(t!("To", "إلى"), to, "cost-to")}
            <div class="flex h-[42px] items-center gap-1.5" role="group" aria-label=t!("Group by", "التجميع حسب")>
                {[("department", t!("By department", "حسب القسم")), ("branch", t!("By branch", "حسب الفرع"))].into_iter().map(|(key, label)| view! {
                    <button class="choice" aria-pressed=move || (by.get() == key).to_string() on:click=move |_| by.set(key.to_owned())>
                        {label}
                    </button>
                }).collect_view()}
            </div>
        </div>
        {move || match data.get() {
            None => view! { <div class="mt-4"><SkeletonRows rows=6/></div> }.into_any(),
            Some(Err(e)) => view! { <div class="mt-5"><ErrorPanel error=e retry=Callback::new(move |_| data.refetch())/></div> }.into_any(),
            Some(Ok(rows)) if rows.is_empty() => view! { <div class="mt-5"><Empty title=t!("No payroll in these months", "لا توجد رواتب في هذه الأشهر") icon="chart"/></div> }.into_any(),
            Some(Ok(rows)) => view! { <CostTables rows=rows/> }.into_any(),
        }}
    }
}

#[component]
fn CostTables(rows: Vec<api::CostRow>) -> impl IntoView {
    let centres = centre_totals(&rows);
    let all = fmt::sum(centres.iter().map(|c| c.total.as_str()));
    let all_cents = cents(&all).max(1);
    let max_cents = centres.iter().map(|c| cents(&c.total)).max().unwrap_or(1).max(1);
    let mut months: Vec<String> = rows.iter().map(|r| r.period.clone()).collect();
    months.sort();
    months.dedup();
    let cell = |key: &str, m: &str| rows.iter().find(|r| r.key == key && r.period == m).map(|r| r.total.clone());
    let pivot: Vec<(String, Vec<Option<String>>)> =
        centres.iter().map(|c| (i18n::text(&c.name), months.iter().map(|m| cell(&c.key, m)).collect())).collect();
    let month_totals: Vec<String> =
        months.iter().map(|m| fmt::sum(rows.iter().filter(|r| &r.period == m).map(|r| r.total.as_str()))).collect();
    view! {
        <div class="mt-5" data-testid="cost-centres">
            <table class="table">
                <thead>
                    <tr>
                        <th>{t!("Cost centre", "مركز التكلفة")}</th>
                        <th class="w-[28%] no-phone">{t!("Share", "النسبة")}</th>
                        <th class="end only-wide">{t!("People now", "العدد الآن")}</th>
                        <th class="end only-wide">{t!("Gross pay", "إجمالي الرواتب")}</th>
                        <th class="end only-wide">{t!("Company contributions", "مساهمات الشركة")}</th>
                        <th class="end">{t!("Total cost", "التكلفة الكلية")}</th>
                    </tr>
                </thead>
                <tbody>
                    {centres.into_iter().map(|c| {
                        let share = tenths_of(cents(&c.total), all_cents);
                        let width = format!("width: {}%", (cents(&c.total) * 100 / max_cents).clamp(1, 100));
                        view! {
                            <tr data-testid="cost-row">
                                <td>
                                    <p class="font-semibold">{i18n::text(&c.name)}</p>
                                    <p class="code">{c.cost_centre.clone()}</p>
                                </td>
                                <td class="no-phone"><Share width=width text=format!("{}.{}%", share / 10, share % 10)/></td>
                                <td class="num end only-wide">{c.headcount}</td>
                                <td class="end only-wide"><Money raw=c.gross.clone()/></td>
                                <td class="end only-wide"><Money raw=c.employer.clone()/></td>
                                <td class="end font-semibold"><Money raw=c.total.clone()/></td>
                            </tr>
                        }
                    }).collect_view()}
                </tbody>
                <tfoot>
                    <tr>
                        <td>{t!("All cost centres", "جميع مراكز التكلفة")}</td>
                        <td class="no-phone"></td>
                        <td class="only-wide"></td>
                        <td class="only-wide"></td>
                        <td class="only-wide"></td>
                        <td class="end" data-testid="cost-total"><Money raw=all/></td>
                    </tr>
                </tfoot>
            </table>
        </div>
        <h2 class="mt-9">{t!("Total cost by month", "التكلفة الكلية حسب الشهر")}</h2>
        <div class="mt-2 overflow-x-auto" tabindex="0" role="region" aria-label=t!("Total cost by month", "التكلفة الكلية حسب الشهر")>
            <table class="table tight pinned">
                <thead>
                    <tr>
                        <th>{t!("Cost centre", "مركز التكلفة")}</th>
                        {months.iter().map(|m| view! { <th class="end">{short_month(m)}</th> }).collect_view()}
                    </tr>
                </thead>
                <tbody>
                    {pivot.into_iter().map(|(name, cells)| view! {
                        <tr>
                            <td class="font-semibold">{name}</td>
                            {cells.into_iter().map(|c| view! {
                                <td class="num end">{c.map(|v| fmt::amount(&v)).unwrap_or_else(|| "—".into())}</td>
                            }).collect_view()}
                        </tr>
                    }).collect_view()}
                </tbody>
                <tfoot>
                    <tr>
                        <td>{t!("Total (AED)", "المجموع (درهم)")}</td>
                        {month_totals.into_iter().map(|v| view! { <td class="num end">{fmt::amount(&v)}</td> }).collect_view()}
                    </tr>
                </tfoot>
            </table>
        </div>
    }
}

/// "Dec 2026" above a narrow column.
fn short_month(p: &str) -> String {
    fmt::ymd(&format!("{p}-01"))
        .map_or_else(|| p.to_owned(), |(y, m, _)| format!("{} {y}", fmt::month_short(i18n::lang(), m)))
}

/// A bar with its share as text at the end.
#[component]
fn Share(width: String, text: String) -> impl IntoView {
    view! {
        <span class="share">
            <span><i style=width></i></span>
            <b class="num">{text}</b>
        </span>
    }
}

#[component]
fn ProvisionsReport() -> impl IntoView {
    let month = RwSignal::new(last_month());
    let data: Loaded<api::Provisions> = Loaded::new(move || {
        let q = api::GetReportsProvisionsQuery { period: month.get(), format: None };
        async move { api::get_reports_provisions(&q).await }
    });
    let csv = move |m: String| async move {
        let name = format!("provisions-{m}.csv");
        api::get_reports_provisions_csv(&api::GetReportsProvisionsQuery { period: m, format: None }, &name).await
    };
    view! {
        <MonthBar month=month csv=csv testid="provisions-csv"/>
        {move || match data.get() {
            None => view! { <div class="mt-4"><SkeletonRows rows=6/></div> }.into_any(),
            Some(Err(e)) => view! { <div class="mt-5"><ErrorPanel error=e retry=Callback::new(move |_| data.refetch())/></div> }.into_any(),
            Some(Ok(p)) => {
                let gratuity_move = fmt::sum([p.gratuity.as_str(), &negate(&p.gratuity_before)]);
                let leave_move = fmt::sum([p.leave.as_str(), &negate(&p.leave_before)]);
                let figure = |label: &'static str, now: String, movement: String, testid: &'static str| view! {
                    <div data-testid=testid>
                        <p class="font-semibold text-ink-2">{label}</p>
                        <p class="amount my-2.5 [--as:2.125rem]"><Money raw=now/></p>
                        <p class="small muted">{t!("Change since the month before:", "التغير منذ الشهر السابق:")}" "<Money raw=movement class="font-semibold"/></p>
                    </div>
                };
                view! {
                    <div class="mt-6 flex flex-wrap gap-x-14 gap-y-5">
                        {figure(t!("End-of-service gratuity owed", "مكافأة نهاية الخدمة المستحقة"), p.gratuity.clone(), gratuity_move, "provision-gratuity")}
                        {figure(t!("Leave not yet taken, in pay", "قيمة الإجازات غير المستخدمة"), p.leave.clone(), leave_move, "provision-leave")}
                    </div>
                    <p class="small muted mt-4">{format!("{} {} · {} {}", t!("On", "في"), day(&p.as_of), t!("rule set", "مجموعة القواعد"), p.rule_set)}</p>
                    <table class="table mt-2">
                        <thead>
                            <tr>
                                <th>{t!("Employee", "الموظف")}</th>
                                <th class="only-wide">{t!("Department", "القسم")}</th>
                                <th class="end no-phone">{t!("Years", "السنوات")}</th>
                                <th class="end">{t!("Gratuity", "المكافأة")}</th>
                                <th class="end no-phone">{t!("Leave days", "أيام الإجازة")}</th>
                                <th class="end">{t!("Leave in pay", "قيمة الإجازة")}</th>
                            </tr>
                        </thead>
                        <tbody>
                            {p.rows.into_iter().map(|r| view! {
                                <tr data-testid="provision-row">
                                    <td>
                                        <p class="font-semibold">{i18n::text(&r.name)}</p>
                                        <p class="code">{r.employee_no.clone()}</p>
                                    </td>
                                    <td class="muted only-wide">{i18n::text(&r.department)}</td>
                                    <td class="num end no-phone">{fmt::number(&r.years)}</td>
                                    <td class="end"><Bare raw=r.gratuity.clone()/></td>
                                    <td class="num end no-phone">{fmt::number(&r.leave_days)}</td>
                                    <td class="end"><Bare raw=r.leave_value.clone()/></td>
                                </tr>
                            }).collect_view()}
                        </tbody>
                    </table>
                }.into_any()
            }
        }}
    }
}

#[component]
fn JournalReport() -> impl IntoView {
    let month = RwSignal::new(last_month());
    let data: Loaded<api::Journal> = Loaded::new(move || {
        let q = api::GetReportsJournalQuery { period: month.get(), format: None };
        async move { api::get_reports_journal(&q).await }
    });
    let csv = move |m: String| async move {
        let name = format!("journal-{m}.csv");
        api::get_reports_journal_csv(&api::GetReportsJournalQuery { period: m, format: None }, &name).await
    };
    view! {
        <MonthBar month=month csv=csv testid="journal-csv"/>
        {move || match data.get() {
            None => view! { <div class="mt-4"><SkeletonRows rows=8/></div> }.into_any(),
            Some(Err(e)) => view! { <div class="mt-5"><ErrorPanel error=e retry=Callback::new(move |_| data.refetch())/></div> }.into_any(),
            Some(Ok(j)) => {
                let balanced = cents(&j.debits) == cents(&j.credits);
                view! {
                    <div class="mt-5 flex flex-wrap items-center gap-2">
                        <h2>{period(&j.period)}</h2>
                        <span class="muted">{format!("{} {}", t!("booked on", "مُرحّل في"), day(&j.date))}</span>
                        {if balanced {
                            view! { <span class="chip chip-ok" data-testid="journal-balanced"><Icon name="check" class="h-3.5 w-3.5"/>{t!("Debits equal credits", "المدين يساوي الدائن")}</span> }.into_any()
                        } else {
                            view! { <span class="chip chip-danger"><Icon name="alert" class="h-3.5 w-3.5"/>{t!("Debits and credits differ", "المدين والدائن غير متساويين")}</span> }.into_any()
                        }}
                    </div>
                    <div data-testid="journal">
                        <table class="table mt-2">
                            <thead>
                                <tr>
                                    <th>{t!("Account", "الحساب")}</th>
                                    <th class="no-phone">{t!("Cost centre", "مركز التكلفة")}</th>
                                    <th class="only-wide">{t!("Memo", "البيان")}</th>
                                    <th class="end">{t!("Debit", "مدين")}</th>
                                    <th class="end">{t!("Credit", "دائن")}</th>
                                </tr>
                            </thead>
                            <tbody>
                                {j.lines.into_iter().map(|l| {
                                    let debit = if cents(&l.debit) != 0 { fmt::amount(&l.debit) } else { String::new() };
                                    let credit = if cents(&l.credit) != 0 { fmt::amount(&l.credit) } else { String::new() };
                                    view! {
                                        <tr data-testid="journal-line">
                                            <td>
                                                <p class="font-semibold">{i18n::text(&l.account_name)}</p>
                                                <p class="code">{l.account.clone()}<span class="only-phone">{l.cost_centre.clone()}</span></p>
                                            </td>
                                            <td class="code no-phone">{l.cost_centre.clone()}</td>
                                            <td class="muted only-wide">{i18n::text(&l.memo)}</td>
                                            <td class="num end">{debit}</td>
                                            <td class="num end">{credit}</td>
                                        </tr>
                                    }
                                }).collect_view()}
                            </tbody>
                            <tfoot>
                                <tr>
                                    <td>{t!("Total (AED)", "المجموع (درهم)")}</td>
                                    <td class="no-phone"></td>
                                    <td class="only-wide"></td>
                                    <td class="num end">{fmt::amount(&j.debits)}</td>
                                    <td class="num end">{fmt::amount(&j.credits)}</td>
                                </tr>
                            </tfoot>
                        </table>
                    </div>
                }.into_any()
            }
        }}
    }
}

#[component]
fn Compliance() -> impl IntoView {
    let data: Loaded<Vec<api::MonthCompliance>> = Loaded::new(api::get_reports_wps_compliance);
    view! {
        <p class="muted max-w-3xl">{t!("Under the Wage Protection System salaries are due by a set day after the month; a company is in line when enough of the month's salaries reach the bank by then. A salary the bank rejected counts on the day it was paid again.", "بموجب نظام حماية الأجور تُستحق الرواتب في يوم محدد بعد نهاية الشهر؛ وتكون الشركة ملتزمة عندما تصل نسبة كافية من رواتب الشهر إلى البنك بحلول ذلك اليوم. يُحتسب الراتب الذي رفضه البنك في يوم إعادة دفعه.")}</p>
        {move || match data.get() {
            None => view! { <div class="mt-4"><SkeletonRows rows=8/></div> }.into_any(),
            Some(Err(e)) => view! { <div class="mt-5"><ErrorPanel error=e retry=Callback::new(move |_| data.refetch())/></div> }.into_any(),
            Some(Ok(list)) if list.is_empty() => view! { <div class="mt-5"><Empty title=t!("No paid months yet", "لا توجد أشهر مدفوعة بعد") icon="bank"/></div> }.into_any(),
            Some(Ok(mut list)) => {
                list.sort_by(|a, b| b.period.cmp(&a.period));
                view! {
                    <ul class="rows mt-3" data-testid="compliance">
                        {list.into_iter().map(|m| {
                            let share = fmt::percent(&m.share_on_time);
                            let width = format!("width: {}", share.replace('−', ""));
                            let min = format!("{} {}", t!("needed", "المطلوب"), fmt::percent(&m.min_share));
                            let paid = m.value_date.as_deref().map(day).unwrap_or_else(|| "—".into());
                            view! {
                                <li class="kept" data-testid="compliance-row">
                                    <div class="min-w-0">
                                        <a class="reach block font-semibold hover:text-brand hover:underline" href=i18n::href(&format!("/runs/{}", m.run_id))>{period(&m.period)}</a>
                                        <p class="small muted">{format!("{} {}", t!("Due by", "موعد الاستحقاق"), day(&m.due_date))}</p>
                                        <p class="small muted">{format!("{} {paid}", t!("Paid on", "تاريخ الدفع"))}</p>
                                    </div>
                                    <div class="min-w-0">
                                        <p class="small muted mb-1">{format!("{} · {min}", t!("On time", "في الموعد"))}</p>
                                        <Share width=width text=share/>
                                    </div>
                                    <dl class="grid grid-cols-[8rem_7rem] gap-4">
                                        <div><dt class="small muted">{t!("Late", "متأخر")}</dt><dd class="font-semibold"><Money raw=m.late.clone()/></dd></div>
                                        <div><dt class="small muted">{t!("Unpaid", "غير مدفوع")}</dt><dd class="font-semibold"><Money raw=m.unpaid.clone()/></dd></div>
                                    </dl>
                                    <span class="kept-chip">
                                        {if m.compliant {
                                            view! { <span class="chip chip-ok"><Icon name="check" class="h-3 w-3"/>{t!("In line", "ملتزم")}</span> }.into_any()
                                        } else {
                                            view! { <span class="chip chip-danger"><Icon name="alert" class="h-3 w-3"/>{t!("Not in line", "غير ملتزم")}</span> }.into_any()
                                        }}
                                    </span>
                                </li>
                            }
                        }).collect_view()}
                    </ul>
                }.into_any()
            }
        }}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shares_are_rounded_and_add_up() {
        assert_eq!(tenths_of(1_296, 10_000), 130, "12.96% is 13.0%");
        assert_eq!(tenths_of(1_294, 10_000), 129);
        assert_eq!(tenths_of(10_000, 10_000), 1_000);
        assert_eq!(tenths_of(0, 10_000), 0);
        assert_eq!(tenths_of(5, 0), 0);
    }

    fn cost(period: &str, key: &str, total: &str, headcount: i64) -> api::CostRow {
        api::CostRow {
            cost_centre: format!("CC-{key}"),
            employer: "10.00".into(),
            gross: "90.00".into(),
            headcount,
            key: key.into(),
            name: api::Text { en: key.into(), ar: String::new() },
            period: period.into(),
            total: total.into(),
        }
    }

    #[test]
    fn cost_centres_add_up_and_sort_by_cost() {
        let rows = vec![
            cost("2026-10", "fin", "100.00", 4),
            cost("2026-10", "mep", "300.50", 20),
            cost("2026-11", "fin", "100.25", 5),
            cost("2026-11", "mep", "299.50", 21),
        ];
        let c = centre_totals(&rows);
        assert_eq!(c[0].key, "mep");
        assert_eq!(c[0].total, "600.00");
        assert_eq!(c[0].headcount, 21, "headcount is the last month's");
        assert_eq!(c[1].total, "200.25");
        assert_eq!(c[1].gross, "180.00");
    }

    #[test]
    fn amounts_become_fils() {
        assert_eq!(cents("1250.5"), 125_050);
        assert_eq!(cents("-0.25"), -25);
        assert_eq!(cents("x"), 0);
        assert_eq!(negate("12.50"), "-12.50");
        assert_eq!(negate("-3"), "3");
    }
}
