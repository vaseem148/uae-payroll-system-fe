//! The company at a glance: this month's run and where it stands, cost, headcount, what needs attention.

use super::{Loaded, day_number, shift_day};
use crate::api;
use crate::format as fmt;
use crate::i18n::{self, lang};
use crate::plural::{Counted, counted_i};
use crate::session::use_session;
use crate::t;
use crate::ui::coupons::Months;
use crate::ui::ribbon::{self, Legend, PayRibbon};
use crate::ui::{ErrorPanel, Face, Icon, Money, PageHeader, Shown, Skeleton, Stat, day, money, period};
use leptos::prelude::*;
use leptos_router::NavigateOptions;
use leptos_router::hooks::use_navigate;

/// `/`: the dashboard for staff; everybody else goes to their portal.
#[component]
pub fn Home() -> impl IntoView {
    let session = use_session();
    if session.staff() {
        view! { <Dashboard/> }.into_any()
    } else {
        let navigate = use_navigate();
        request_animation_frame(move || {
            navigate(&i18n::href("/me"), NavigateOptions { replace: true, ..Default::default() })
        });
        view! { <Skeleton rows=4/> }.into_any()
    }
}

/// The steps of a month, as on the run page.
pub fn progress(status: api::Status) -> usize {
    match status {
        api::Status::Draft => 0,
        api::Status::Calculated => 1,
        api::Status::InReview => 2,
        api::Status::Approved => 3,
        api::Status::Paid => 5,
        api::Status::Locked => 6,
    }
}

/// Large amounts in short: 1,234,567 -> "1.23M".
pub fn compact(value: f64) -> String {
    let abs = value.abs();
    // From 999,500 on, thousands would round up to "1000K".
    if abs >= 999_500.0 {
        let m = format!("{:.2}", value / 1_000_000.0);
        let m = m.trim_end_matches('0').trim_end_matches('.');
        format!("{m}{}", t!("M", " مليون"))
    } else if abs >= 1_000.0 {
        format!("{:.0}{}", value / 1_000.0, t!("K", " ألف"))
    } else {
        format!("{value:.0}")
    }
}

fn amount_of(raw: &str) -> f64 {
    raw.trim().parse::<f64>().unwrap_or(0.0)
}

/// A rounded top for the scale: 1,234,567 -> 1,500,000.
pub fn nice_max(v: f64) -> f64 {
    if v <= 0.0 {
        return 1.0;
    }
    let exp = v.log10().floor();
    let base = 10f64.powf(exp);
    let steps = [1.0, 1.5, 2.0, 2.5, 3.0, 4.0, 5.0, 6.0, 8.0, 10.0];
    steps.iter().map(|s| s * base).find(|m| *m >= v).unwrap_or(10.0 * base)
}

#[component]
fn Dashboard() -> impl IntoView {
    let data: Loaded<api::Dashboard> = Loaded::new(api::get_dashboard);
    move || match data.get() {
        None => view! { <Skeleton rows=5 cards=true/> }.into_any(),
        Some(Err(e)) => view! { <ErrorPanel error=e retry=Callback::new(move |_| data.refetch())/> }.into_any(),
        Some(Ok(d)) => view! { <DashboardBody d=d/> }.into_any(),
    }
}

#[component]
fn DashboardBody(d: api::Dashboard) -> impl IntoView {
    let company = i18n::text(&d.company);
    let today = day(&d.today);
    let by_department: Vec<(String, i64)> = d.by_department.iter().map(|c| (i18n::text(&c.name), c.count)).collect();
    let by_branch: Vec<(String, i64)> = d.by_branch.iter().map(|c| (i18n::text(&c.name), c.count)).collect();
    // What a month costs the company: gross pay, its share of the pensions and the air tickets it puts aside. A draft
    // has no figures yet, so the last month that has some stands here.
    let (cost_label, cost_now) = match d.current.as_ref().filter(|r| r.status != api::Status::Draft) {
        Some(r) => (
            t!("Payroll cost this month", "تكلفة الرواتب هذا الشهر").to_owned(),
            fmt::sum([r.gross.as_str(), r.employer_cost.as_str()]),
        ),
        None => match d.trend.iter().rfind(|t| amount_of(&t.gross) > 0.0) {
            Some(t) => (
                format!("{} {}", t!("Payroll cost in", "تكلفة الرواتب في"), period(&t.period)),
                fmt::sum([t.gross.as_str(), t.employer_cost.as_str()]),
            ),
            None => (t!("Payroll cost", "تكلفة الرواتب").to_owned(), String::new()),
        },
    };
    let trend = d.trend.clone();
    if let Some(run) = &d.current {
        expect_context::<Months>().heard(run);
    }
    let open_run = d.current.as_ref().map(|run| i18n::href(&format!("/runs/{}", run.id)));
    view! {
        <section class="sheet sheet-out parts tear-x hero">
            <div class="piece hero-main tear-end" data-testid="current-run">
                <PageHeader
                    eyebrow=format!("{company} · {today}")
                    title=t!("This month at a glance", "هذا الشهر في لمحة").to_owned()
                    subtitle=t!("Where the payroll stands, what it costs, and what needs you.", "أين وصلت الرواتب، وكم تكلف، وما الذي يحتاجك.").to_owned()
                >
                    {open_run.clone().map(|href| view! {
                        <a class="btn btn-primary max-md:w-full" href=href data-testid="open-run">
                            {t!("Open the run", "افتح المسير")}
                            <Icon name="next" class="flip h-4 w-4"/>
                        </a>
                    })}
                </PageHeader>
                {match d.current.clone() {
                    Some(run) => {
                        let last = d.trend.iter().rfind(|t| t.period < run.period).cloned();
                        view! { <CurrentRun run=run last=last/> }.into_any()
                    }
                    None => view! {
                        <div class="py-10">
                            <h2>{t!("No payroll run is open", "لا يوجد مسير رواتب مفتوح")}</h2>
                            <p class="muted mt-1">{t!("HR opens the next month on the payroll runs page.", "تفتح الموارد البشرية الشهر التالي من صفحة مسيرات الرواتب.")}</p>
                            <a class="btn btn-primary mt-4" href=i18n::href("/runs")>{t!("Payroll runs", "مسيرات الرواتب")}</a>
                        </div>
                    }
                    .into_any(),
                }}
            </div>
            <Alerts alerts=d.alerts.clone()/>
        </section>

        <MonthDays d=d.clone()/>

        <div class="two-one">
            <section class="card box flex min-w-0 flex-col">
                <div class="head">
                    <div>
                        <h2>{t!("Payroll cost by month", "تكلفة الرواتب شهريًا")}</h2>
                        <p class="muted small mt-0.5">{t!("Gross pay, and on top the company's pension share and air tickets", "إجمالي الرواتب، وفوقه حصة الشركة في المعاشات وتذاكر السفر")}</p>
                    </div>
                    <div class="sm:text-end" data-testid="stat-cost">
                        <p class="muted small">{cost_label}</p>
                        <p class="fig num text-[1.375rem] leading-tight">
                            {if cost_now.is_empty() { "—".into_any() } else { Shown(&money(&cost_now)) }}
                        </p>
                    </div>
                </div>
                <TrendChart trend=trend/>
            </section>
            <section class="card box">
                <h2>{t!("People by department", "الموظفون حسب القسم")}</h2>
                <Bars items=by_department/>
                <h2 class="mt-5 border-t border-line pt-4">{t!("By branch", "حسب الفرع")}</h2>
                <Bars items=by_branch/>
            </section>
        </div>

        <section class="card grid lg:grid-cols-3">
            <People title=t!("Joining this month", "ينضمون هذا الشهر") people=d.joiners.clone() empty=t!("Nobody joins this month.", "لا أحد ينضم هذا الشهر.")/>
            <People title=t!("Leaving this month", "يغادرون هذا الشهر") people=d.leavers.clone() empty=t!("Nobody leaves this month.", "لا أحد يغادر هذا الشهر.")/>
            <div class="box border-line-2 border-dotted max-lg:border-t-2 lg:border-s-2">
                <div class="flex items-baseline justify-between gap-3">
                    <h2>{t!("Next public holidays", "العطلات الرسمية القادمة")}</h2>
                    <a class="link small" href=i18n::href("/leave")>{t!("Leave calendar", "تقويم الإجازات")}</a>
                </div>
                <ul class="rows mt-1.5">
                    {d.next_holidays
                        .iter()
                        .map(|h| view! {
                            <li class="flex items-center justify-between gap-3">
                                <span>{i18n::text(&h.name)}</span>
                                <span class="flex shrink-0 items-center gap-2">
                                    {expected(h).then(|| view! { <ExpectedChip/> })}
                                    <span class="num muted">{day(&h.day)}</span>
                                </span>
                            </li>
                        })
                        .collect_view()}
                </ul>
            </div>
        </section>
    }
}

pub fn step_names() -> [&'static str; 6] {
    [
        t!("Calculate", "الاحتساب"),
        t!("Review", "المراجعة"),
        t!("Approve", "الاعتماد"),
        t!("WPS file", "ملف حماية الأجور"),
        t!("Paid", "الدفع"),
        t!("Lock", "الإقفال"),
    ]
}

/// The net amount of the month, what it is made of, and where it stands.
/// `last` is the month before: a month that is still a draft has no figures of its own to show.
#[component]
fn CurrentRun(run: api::RunSummary, last: Option<api::Trend>) -> impl IntoView {
    let done = progress(run.status);
    let calculated = run.status != api::Status::Draft;
    let parts = ribbon::of_run(&run);
    let months = expect_context::<Months>();
    let month = run.period.clone();
    let had_last = last.is_some();
    view! {
        <div class="hero-sum">
            <div>
                <p class="muted flex flex-wrap items-center gap-2 font-semibold">
                    {format!("{} · {}", t!("Net to banks", "الصافي إلى البنوك"), period(&run.period))}
                    {run.stale.then(|| view! { <span class="chip chip-warn">{t!("Inputs changed: calculate again", "تغيرت المدخلات: أعد الاحتساب")}</span> })}
                </p>
                {if calculated {
                    view! { <p class="amount num mt-[9px]">{Shown(&money(&run.net))}</p> }.into_any()
                } else {
                    view! { <p class="amount mt-[9px]" style="--as:2.35rem">{t!("Not calculated yet", "لم يُحتسب بعد")}</p> }.into_any()
                }}
            </div>
            {(!calculated).then_some(last).flatten().map(|last| view! {
                <dl class="hero-side">
                    <div>
                        <dt>{format!("{} · {}", t!("Net to banks", "الصافي إلى البنوك"), period(&last.period))}</dt>
                        <dd class="fig num !text-[1.5rem]">{Shown(&money(&last.net))}</dd>
                    </div>
                    <div>
                        <dt>{t!("People paid", "عدد المدفوع لهم")}</dt>
                        <dd class="fig num !text-[1.5rem]">{fmt::count(i64::from(last.headcount))}</dd>
                    </div>
                </dl>
            })}
            {calculated.then(|| view! {
            <dl class="hero-side">
                <div>
                    <dt>{t!("People paid", "عدد المدفوع لهم")}</dt>
                    <dd class="num">{fmt::count(i64::from(run.headcount))}</dd>
                </div>
                <div>
                    <dt>{t!("Gross pay", "إجمالي الرواتب")}</dt>
                    <dd><Money raw=run.gross.clone()/></dd>
                </div>
                <div>
                    <dt>{t!("Company contributions", "مساهمات الشركة")}</dt>
                    <dd><Money raw=run.employer_cost.clone()/></dd>
                </div>
            </dl>
            })}
        </div>
        {calculated.then(|| view! {
            <PayRibbon parts=parts.clone() height=30 unfold=true/>
            <div class="mt-[13px]"><Legend parts=parts/></div>
        })}
        // A draft has nothing to draw: what the month before was made of stands here, with its name.
        {move || (!calculated && had_last).then(|| {
            // The strip of months brings it; its place is kept, so that nothing moves.
            let Some(before) = months.before(&month) else {
                return view! { <div class="h-[103px]"></div> }.into_any();
            };
            let parts = ribbon::of_run(&before);
            view! {
                <p class="small muted mb-2">{format!("{} {}", t!("What was paid in", "ما دُفع في"), period(&before.period))}</p>
                <PayRibbon parts=parts.clone() height=30 unfold=true/>
                <div class="mt-[13px]"><Legend parts=parts/></div>
            }
            .into_any()
        })}
        <ol class="steps mini bleed dotted-top mt-[22px]" aria-label=t!("Steps", "الخطوات")>
            {step_names()
                .into_iter()
                .enumerate()
                .map(|(i, name)| {
                    let state = if i < done { "done" } else if i == done { "current" } else { "next" };
                    view! {
                        <li class="step" data-step-state=state aria-current=(state == "current").then_some("step")>
                            <p class="name">
                                {if state == "done" {
                                    view! { <Icon name="check" class="h-[15px] w-[15px] shrink-0"/> }.into_any()
                                } else {
                                    view! { <b class="num">{i + 1}</b> }.into_any()
                                }}
                                {name}
                            </p>
                        </li>
                    }
                })
                .collect_view()}
        </ol>
    }
}

/// What needs somebody, on the yellow copy; the paper is white when nothing does.
#[component]
fn Alerts(alerts: Vec<api::Alert>) -> impl IntoView {
    let quiet = alerts.is_empty();
    view! {
        <aside class=if quiet { "piece tear-start todo" } else { "piece copy-yellow tear-start todo" } data-testid="alerts" aria-labelledby="todo-title">
            <h2 id="todo-title">{t!("Needs attention", "يحتاج إلى انتباه")}</h2>
            {if quiet {
                view! {
                    <p class="mt-3 flex items-center gap-2.5 font-medium text-ok">
                        <Icon name="check" class="h-[18px] w-[18px] shrink-0"/>
                        {t!("Nothing waits for you right now.", "لا شيء ينتظرك الآن.")}
                    </p>
                }
                .into_any()
            } else {
                view! {
                    <ul class="mt-3">
                        {alerts
                            .into_iter()
                            .map(|a| {
                                let icon = if a.severity == "info" { "info" } else { "alert" };
                                let tone = if a.severity == "error" { "text-danger" } else { "" };
                                let href = if a.link.starts_with('/') { i18n::href(&a.link) } else { i18n::href("/") };
                                view! {
                                    <li>
                                        <a class=tone href=href>
                                            <Icon name=icon class="h-[18px] w-[18px] shrink-0"/>
                                            <span>{i18n::text(&a.text)}</span>
                                            <Icon name="next" class="flip ms-auto mt-0.5 h-4 w-4 shrink-0 text-ink-3"/>
                                        </a>
                                    </li>
                                }
                            })
                            .collect_view()}
                    </ul>
                }
                .into_any()
            }}
        </aside>
    }
}

/// Monthly payroll cost as columns: gross pay in one colour, the company's contributions on top. This month is in full
/// violet. The numbers of a month show when the mouse is on it; all of them are in the table below the chart.
#[component]
fn TrendChart(trend: Vec<api::Trend>) -> impl IntoView {
    if trend.is_empty() {
        return view! { <p class="muted mt-6">{t!("No paid months yet.", "لا توجد أشهر مدفوعة بعد.")}</p> }.into_any();
    }
    let totals: Vec<String> = trend.iter().map(|t| fmt::sum([t.gross.as_str(), t.employer_cost.as_str()])).collect();
    let values: Vec<f64> = totals.iter().map(|t| amount_of(t)).collect();
    let highest = values.iter().copied().fold(0.0, f64::max);
    let top = nice_max(highest);
    let last = trend.len() - 1;
    let count = trend.len();
    let share = move |v: f64| format!("{:.2}%", v / top * 100.0);
    let columns = trend
        .iter()
        .enumerate()
        .map(|(i, t)| {
            let now = i == last;
            let month: u32 = t.period.get(5..7).and_then(|s| s.parse().ok()).unwrap_or(1);
            // The open month before its first calculation: a place, not a column of zero.
            let waits = now && values[i] <= 0.0;
            let labelled = !waits && (now || values[i] >= highest);
            let class = format!(
                "c{}{}{}",
                if now { " now" } else { "" },
                if waits { " waits" } else { "" },
                if i + 7 < count { " old" } else { "" }
            );
            // The numbers open towards the middle, so that they stay on the sheet.
            let side = if i * 2 < count { "tip start-0" } else { "tip end-0" };
            view! {
                <div class=class>
                    <div>
                        {labelled.then(|| view! { <em class="num">{compact(values[i])}</em> })}
                        {if waits {
                            // As high as the month before, only to show where it will stand.
                            view! { <i style=format!("--h:{}", share(values[..i].last().copied().unwrap_or(0.0)))></i> }.into_any()
                        } else {
                            view! {
                                <i class="top" style=format!("--h:{}", share(amount_of(&t.employer_cost)))></i>
                                <i style=format!("--h:{}", share(amount_of(&t.gross)))></i>
                            }
                            .into_any()
                        }}
                    </div>
                    <span>{fmt::month_short(lang(), month)}</span>
                    <dl class=side>
                        <p class="font-bold">{period(&t.period)}</p>
                        {[
                            (t!("Payroll cost", "تكلفة الرواتب"), money(&totals[i])),
                            (t!("Gross", "الإجمالي"), money(&t.gross)),
                            (t!("Company contributions", "مساهمات الشركة"), money(&t.employer_cost)),
                            (t!("Net", "الصافي"), money(&t.net)),
                            (t!("People", "الأشخاص"), t.headcount.to_string()),
                        ]
                            .into_iter()
                            .map(|(k, v)| view! { <div><dt>{k}</dt><dd class="num">{Shown(&v)}</dd></div> })
                            .collect_view()}
                    </dl>
                </div>
            }
        })
        .collect_view();
    let grid = (0..=4)
        .map(|i| {
            let v = f64::from(i) / 4.0;
            view! { <span class="g num" style=format!("--v:{v}")><span>{compact(top * v)}</span></span> }
        })
        .collect_view();

    view! {
        <div class="month-bars" aria-hidden="true" data-testid="trend-chart">
            {grid}
            {columns}
        </div>
        <details class="small mt-3">
            <summary class="link w-fit">{t!("Show as a table", "اعرض كجدول")}</summary>
            <div class="mt-2 overflow-x-auto" tabindex="0" role="region" aria-label=t!("Payroll cost by month", "تكلفة الرواتب شهريًا")>
                <table class="table">
                    <thead>
                        <tr>
                            <th>{t!("Month", "الشهر")}</th>
                            <th class="end">{t!("People", "الأشخاص")}</th>
                            <th class="end">{t!("Gross", "الإجمالي")}</th>
                            <th class="end">{t!("Net", "الصافي")}</th>
                            <th class="end">{t!("Company contributions", "مساهمات الشركة")}</th>
                            <th class="end">{t!("Payroll cost", "تكلفة الرواتب")}</th>
                        </tr>
                    </thead>
                    <tbody>
                        {trend.iter().zip(totals.iter()).rev().map(|(t, total)| view! {
                            <tr>
                                <td class="whitespace-nowrap">{period(&t.period)}</td>
                                <td class="num end">{t.headcount}</td>
                                <td class="end"><Money raw=t.gross.clone()/></td>
                                <td class="end"><Money raw=t.net.clone()/></td>
                                <td class="end"><Money raw=t.employer_cost.clone()/></td>
                                <td class="end font-semibold"><Money raw=total.clone()/></td>
                            </tr>
                        }).collect_view()}
                    </tbody>
                </table>
            </div>
        </details>
    }
    .into_any()
}

/// Counts as horizontal bars, largest first, with the number at the end of each bar.
#[component]
pub fn Bars(items: Vec<(String, i64)>) -> impl IntoView {
    let mut items = items;
    items.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    let max = items.iter().map(|i| i.1).max().unwrap_or(1).max(1);
    view! {
        <ul class="hbars mt-2.5">
            {items
                .into_iter()
                .map(|(name, count)| {
                    let pct = (count as f64 / max as f64 * 100.0).max(2.0);
                    view! {
                        <li>
                            <span>{name}</span>
                            <i style=format!("width:{pct:.1}%")></i>
                            <b class="num">{count}</b>
                        </li>
                    }
                })
                .collect_view()}
        </ul>
    }
}

#[component]
fn People(title: &'static str, people: Vec<api::Person>, empty: &'static str) -> impl IntoView {
    view! {
        <div class="box border-line-2 border-dotted [&+&]:max-lg:border-t-2 [&+&]:lg:border-s-2">
            <h2>{title}</h2>
            {if people.is_empty() {
                view! { <p class="muted mt-2">{empty}</p> }.into_any()
            } else {
                view! {
                    <ul class="rows mt-1.5">
                        {people
                            .into_iter()
                            .map(|p| {
                                let name = i18n::text(&p.name);
                                view! {
                                    <li>
                                        <a class="reach group flex items-center justify-between gap-3" href=i18n::href(&format!("/employees/{}", p.id))>
                                            <span class="person">
                                                <Face name=name.clone()/>
                                                <span>
                                                    <b class="truncate group-hover:text-brand">{name}</b>
                                                    <small class="truncate">{i18n::text(&p.job_title)}</small>
                                                </span>
                                            </span>
                                            <span class="num muted small shrink-0">{day(&p.date)}</span>
                                        </a>
                                    </li>
                                }
                            })
                            .collect_view()}
                    </ul>
                }
                .into_any()
            }}
        </div>
    }
}

/// A holiday that follows the moon and is not announced yet: its day may move.
pub fn expected(h: &api::HolidayView) -> bool {
    h.hijri && !h.confirmed
}

#[component]
pub fn ExpectedChip() -> impl IntoView {
    view! {
        <span class="chip chip-warn" title=t!("Set by the moon sighting; the day may move.", "يحدد برؤية الهلال؛ قد يتغير اليوم.")>
            {t!("Expected", "متوقع")}
        </span>
    }
}

/// Something that happens on a day of the month.
#[derive(Clone, Debug, PartialEq)]
struct Flag {
    /// The place in the row: 0 is the first of the month.
    at: usize,
    title: String,
    what: String,
    colour: &'static str,
    /// How many lines above the days it hangs, so that no two flags lie over each other.
    level: usize,
}

/// A flag takes about this many days of the row for its text.
const FLAG_DAYS: usize = 6;

/// From this day on a flag opens towards the start, where there is room.
const FLAG_TURNS: usize = 26;

/// Hangs each flag on the lowest line where it does not lie over another one. From the last to the first, so that the
/// pole of a higher flag passes beside the text of a lower one.
fn hang(mut flags: Vec<Flag>) -> Vec<Flag> {
    flags.sort_by_key(|f| f.at);
    let span = |f: &Flag| {
        if f.at >= FLAG_TURNS { (f.at + 1).saturating_sub(FLAG_DAYS)..f.at + 1 } else { f.at..f.at + FLAG_DAYS }
    };
    for i in (0..flags.len()).rev() {
        let mine = span(&flags[i]);
        let taken: Vec<usize> = flags[i + 1..]
            .iter()
            .filter(|o| {
                let other = span(o);
                other.start < mine.end && mine.start < other.end
            })
            .map(|o| o.level)
            .collect();
        flags[i].level = (0..).find(|l| !taken.contains(l)).unwrap_or(0);
    }
    flags
}

/// The people of one kind on the same day share a flag: "Kristine Bautista +2".
fn crowd(names: &[String]) -> String {
    match names {
        [one] => one.clone(),
        [first, rest @ ..] => format!("{first} +{}", rest.len()),
        [] => String::new(),
    }
}

/// The month of the run, day by day: who joins, who has the last day, today, public holidays; and what the month is
/// made of in numbers.
#[component]
fn MonthDays(d: api::Dashboard) -> impl IntoView {
    let month =
        d.current.as_ref().map_or_else(|| d.today.get(..7).unwrap_or_default().to_owned(), |r| r.period.clone());
    let first = format!("{month}-01");
    let number = |day: &str| fmt::ymd(day).map(day_number);
    let Some((y, m, _)) = fmt::ymd(&first) else { return ().into_any() };
    let length = fmt::days_in(y, m) as usize;
    // Two days of the next month: the first of a month is where salaries are due.
    let shown = length + 2;
    let place = |day: &str| {
        let at = number(day)? - number(&first)?;
        usize::try_from(at).ok().filter(|at| *at < shown)
    };
    let mut flags: Vec<Flag> = Vec::new();
    for (people, what, colour) in
        [(&d.joiners, t!("joins", "الالتحاق"), "var(--ok)"), (&d.leavers, t!("last day", "آخر يوم"), "var(--danger)")]
    {
        let mut days: Vec<usize> = people.iter().filter_map(|p| place(&p.date)).collect();
        days.sort_unstable();
        days.dedup();
        for at in days {
            let names: Vec<String> =
                people.iter().filter(|p| place(&p.date) == Some(at)).map(|p| i18n::text(&p.name)).collect();
            flags.push(Flag { at, title: crowd(&names), what: what.to_owned(), colour, level: 0 });
        }
    }
    for h in &d.next_holidays {
        if let Some(at) = place(&h.day) {
            let what = if expected(h) {
                t!("public holiday, expected", "عطلة رسمية، متوقعة")
            } else {
                t!("public holiday", "عطلة رسمية")
            };
            flags.push(Flag {
                at,
                title: i18n::text(&h.name),
                what: what.to_owned(),
                colour: "var(--accent)",
                level: 0,
            });
        }
    }
    // Once the salaries are paid, the day they were paid stands here, not the day they were due.
    let salaries = d.current.as_ref().and_then(|r| match r.paid_on.as_deref() {
        Some(paid) => Some(Flag {
            at: place(paid)?,
            title: t!("Salaries paid", "دُفعت الرواتب").to_owned(),
            what: format!("{} {}", t!("due by", "الاستحقاق حتى"), day(&r.wps_due)),
            colour: "var(--ok)",
            level: 0,
        }),
        None => Some(Flag {
            at: place(&r.wps_due)?,
            title: t!("Salaries due", "استحقاق الرواتب").to_owned(),
            what: t!("last day under the WPS rules", "آخر يوم وفق نظام حماية الأجور").to_owned(),
            colour: "var(--accent)",
            level: 0,
        }),
    });
    flags.extend(salaries);
    let today = place(&d.today);
    if let Some(at) = today {
        let what = if d.on_leave_today == 0 {
            t!("nobody on leave", "لا أحد في إجازة").to_owned()
        } else if lang() == i18n::Lang::Ar {
            format!("{}: {}", t!("on leave", "في إجازة"), d.on_leave_today)
        } else {
            format!("{} {}", d.on_leave_today, t!("on leave", "في إجازة"))
        };
        flags.push(Flag { at, title: t!("Today", "اليوم").to_owned(), what, colour: "var(--brand)", level: 0 });
    }
    let flags = hang(flags);
    let levels = flags.iter().map(|f| f.level).max().unwrap_or(0);
    let events = flags.clone();
    let nationals_hint = format!(
        "{} {} · {} {}",
        fmt::count(d.nationals),
        t!("UAE nationals", "مواطنون"),
        fmt::count(d.nationalities),
        t!("nationalities", "جنسية")
    );
    let title = match lang() {
        i18n::Lang::En => format!("{}, {}", fmt::month_name(lang(), m), t!("day by day", "يومًا بيوم")),
        i18n::Lang::Ar => format!("{} {}", fmt::month_name(lang(), m), t!("day by day", "يومًا بيوم")),
    };
    let offset = number(&first).unwrap_or(0);

    view! {
        <section class="card box" data-testid="month-days">
            <h2>{title}</h2>
            <div class="days" style=format!("--n:{shown};margin-top:{}px", 56 + 36 * levels) aria-hidden="true">
                {(0..shown)
                    .map(|at| {
                        let mut class = String::from("day num");
                        // Saturday and Sunday. 1970-01-01 was a Thursday.
                        if (offset + at as i64 + 3).rem_euclid(7) >= 5 {
                            class.push_str(" we");
                        }
                        if today.is_some_and(|t| at < t) {
                            class.push_str(" past");
                        }
                        if today == Some(at) {
                            class.push_str(" today");
                        }
                        if at >= length {
                            class.push_str(" out");
                        }
                        let here = flags.iter().filter(|f| f.at == at).cloned().map(|f| view! {
                            <span class={if f.at >= FLAG_TURNS { "flag end" } else { "flag" }} style=format!("--fc:{};--lv:{}", f.colour, f.level)>
                                {f.title}
                                <small>{f.what}</small>
                            </span>
                        }).collect_view();
                        view! { <div class=class>{if at < length { at + 1 } else { at + 1 - length }}{here}</div> }
                    })
                    .collect_view()}
            </div>
            <ul class="events" data-testid="month-events">
                {events
                    .into_iter()
                    .map(|f| {
                        let date = shift_day(&first, f.at as i64).unwrap_or_default();
                        let (_, m, d) = fmt::ymd(&date).unwrap_or((y, m, 1));
                        view! {
                            <li style=format!("--fc:{}", f.colour)>
                                <b class="num font-semibold">{format!("{d} {}", fmt::month_short(lang(), m))}</b>
                                <span>{f.title}</span>
                                <small>{f.what}</small>
                            </li>
                        }
                    })
                    .collect_view()}
            </ul>
            <dl class="facts mt-[22px] border-t border-line pt-4">
                <Stat label=t!("Headcount", "عدد الموظفين") value=fmt::count(d.headcount) hint=nationals_hint testid="stat-headcount"/>
                <Stat
                    label=t!("Joiners and leavers", "المنضمون والمغادرون")
                    value=format!("\u{2066}+{} / −{}\u{2069}", d.joiners.len(), d.leavers.len())
                    testid="stat-movers"
                />
                <Stat
                    label=t!("On leave today", "في إجازة اليوم")
                    value=fmt::count(d.on_leave_today)
                    hint=counted_i(d.pending_leave, Counted::WaitingRequest)
                    testid="stat-leave"
                />
            </dl>
        </section>
    }
    .into_any()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scales_round_up_to_a_readable_top() {
        assert_eq!(nice_max(1_234_567.0), 1_500_000.0);
        assert_eq!(nice_max(950.0), 1_000.0);
        assert_eq!(nice_max(2_000_000.0), 2_000_000.0);
        assert_eq!(nice_max(0.0), 1.0);
    }

    #[test]
    fn large_amounts_are_short() {
        crate::i18n::set_lang(crate::i18n::Lang::En);
        assert_eq!(compact(1_234_567.0), "1.23M");
        assert_eq!(compact(950_400.0), "950K");
        assert_eq!(compact(999_499.0), "999K");
        assert_eq!(compact(999_999.0), "1M");
        assert_eq!(compact(12.0), "12");
    }

    fn flags(days: &[usize]) -> Vec<Flag> {
        let flag = |at: &usize| Flag { at: *at, title: String::new(), what: String::new(), colour: "", level: 0 };
        days.iter().map(flag).collect()
    }

    #[test]
    fn flags_far_apart_hang_on_one_line() {
        assert!(hang(flags(&[2, 13, 20, 31])).iter().all(|f| f.level == 0));
    }

    #[test]
    fn of_two_flags_close_together_the_first_hangs_higher() {
        let levels: Vec<_> = hang(flags(&[13, 10, 14])).iter().map(|f| (f.at, f.level)).collect();
        assert_eq!(levels, [(10, 2), (13, 1), (14, 0)]);
        // The last days of the month open towards the start.
        let levels: Vec<_> = hang(flags(&[24, 28])).iter().map(|f| f.level).collect();
        assert_eq!(levels, [1, 0]);
    }

    #[test]
    fn people_of_one_day_share_a_flag() {
        assert_eq!(crowd(&["Kristine Bautista".into()]), "Kristine Bautista");
        assert_eq!(crowd(&["Kristine Bautista".into(), "A".into(), "B".into()]), "Kristine Bautista +2");
    }

    #[test]
    fn the_steps_follow_the_status() {
        assert_eq!(progress(api::Status::Draft), 0);
        assert_eq!(progress(api::Status::InReview), 2);
        assert_eq!(progress(api::Status::Locked), 6);
    }
}
