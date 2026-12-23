//! End of service: what an employee is owed when they leave on a given day (gratuity, leave not taken, the last
//! salary), every figure explained. HR, finance and the auditor pick anybody; employees use it in their portal.

use super::payslip::{LineCard, is_zero};
use super::run::Figure;
use super::{Loaded, query};
use crate::api::{self, ApiError};
use crate::app::{NotAllowed, allowed};
use crate::format as fmt;
use crate::i18n;
use crate::plural::{Counted, counted_i, measured};
use crate::session::Area;
use crate::t;
use crate::ui::explain::{ExplainDrawer, Explained};
use crate::ui::ribbon::{self, PayRibbon};
use crate::ui::{Empty, ErrorPanel, Face, Icon, Money, PageHeader, Skeleton, day, money};
use leptos::prelude::*;

#[component]
pub fn EosPage() -> impl IntoView {
    if !allowed(Area::Eos) {
        return view! { <NotAllowed/> }.into_any();
    }
    let preset = query("employee").get_untracked();
    let picked = RwSignal::new((!preset.is_empty()).then(|| (preset.clone(), String::new())));
    let last_day = RwSignal::new(fmt::uae_today());
    let asked = RwSignal::new(
        (!preset.is_empty()).then(|| api::WhatIf { employee_id: Some(preset), last_day: fmt::uae_today() }),
    );
    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        if let Some((id, _)) = picked.get_untracked() {
            asked.set(Some(api::WhatIf { employee_id: Some(id), last_day: last_day.get_untracked() }));
        }
    };
    // The question and its answer are one sheet: the answer below joins without a gap.
    view! {
        <form class="sheet pad ask dotted-bottom" on:submit=submit>
            <PageHeader
                title=t!("End of service", "نهاية الخدمة").to_owned()
                subtitle=t!("What an employee is owed if they leave on a given day: the gratuity, leave not taken and the last salary.", "ما يستحقه الموظف إذا غادر في يوم معين: المكافأة والإجازة غير المستخدمة وآخر راتب.")
            />
            <div class="mt-5 grid gap-3 md:grid-cols-[minmax(0,1fr)_14rem_auto] md:items-end">
                <EmployeePicker picked=picked/>
                <label class="block">
                    <span class="label">{t!("Last working day", "آخر يوم عمل")}</span>
                    <input class="field" type="date" required data-testid="eos-last-day" prop:value=move || last_day.get() on:input=move |ev| last_day.set(event_target_value(&ev))/>
                </label>
                <button type="submit" class="btn btn-primary" disabled=move || picked.get().is_none() data-testid="eos-submit">
                    <Icon name="hourglass" class="h-4 w-4"/>
                    {t!("Work it out", "احسب")}
                </button>
            </div>
        </form>
        <Estimate asked=asked picked=picked last_day=last_day/>
    }
    .into_any()
}

/// Picks an employee by name, number or job title. The test ids of its parts start with `testid`.
#[component]
pub fn EmployeePicker(
    picked: RwSignal<Option<(String, String)>>,
    #[prop(default = "eos")] testid: &'static str,
) -> impl IntoView {
    let typed = RwSignal::new(String::new());
    let q = RwSignal::new(String::new());
    let open = RwSignal::new(false);
    let found = Loaded::new(move || {
        let q = q.get();
        async move {
            if q.trim().chars().count() < 2 {
                return Ok(Vec::new());
            }
            api::get_employees(&api::GetEmployeesQuery {
                q: Some(q),
                branch: None,
                department: None,
                status: Some("all".into()),
            })
            .await
        }
    });
    let pending = StoredValue::new(0u32);
    let on_type = move |ev: leptos::ev::Event| {
        let value = event_target_value(&ev);
        typed.set(value.clone());
        open.set(true);
        let ticket = pending.get_value().wrapping_add(1);
        pending.set_value(ticket);
        leptos::task::spawn_local(async move {
            gloo_timers::future::TimeoutFuture::new(250).await;
            if pending.try_get_value() == Some(ticket) {
                q.set(value);
            }
        });
    };
    view! {
        <div class="relative">
            <label class="block">
                <span class="label">{t!("Employee", "الموظف")}</span>
                {move || match picked.get() {
                    Some((_, name)) if !name.is_empty() => view! {
                        <div class="field flex items-center justify-between gap-2">
                            <span class="truncate" data-testid=format!("{testid}-picked")>{name}</span>
                            <button type="button" class="link small" on:click=move |ev| {
                                // The label around it would pass the click on.
                                ev.prevent_default();
                                picked.set(None);
                                typed.set(String::new());
                                q.set(String::new());
                            }>{t!("Change", "غيّر")}</button>
                        </div>
                    }.into_any(),
                    _ => view! {
                        <input
                            class="field"
                            type="search"
                            autocomplete="off"
                            placeholder=t!("Name, number or job title", "الاسم أو الرقم أو المسمى الوظيفي")
                            data-testid=format!("{testid}-search")
                            prop:value=move || typed.get()
                            on:input=on_type
                            on:focus=move |_| open.set(true)
                        />
                    }.into_any(),
                }}
            </label>
            {move || (open.get() && picked.get().is_none_or(|(_, n)| n.is_empty())).then(|| match found.get() {
                Some(Ok(list)) if !list.is_empty() => view! {
                    <ul class="sheet !absolute inset-x-0 top-full z-20 mt-1.5 max-h-80 overflow-y-auto !shadow-over" role="listbox" aria-label=t!("Employee", "الموظف")>
                        {list.into_iter().take(8).map(|e| {
                            let name = i18n::text(&e.name);
                            let label = format!("{} · {}", e.employee_no, name);
                            let id = e.id.clone();
                            view! {
                                <li>
                                    <button type="button" role="option" class="menu w-full text-start" data-testid=format!("{testid}-option") on:click=move |_| {
                                        picked.set(Some((id.clone(), label.clone())));
                                        open.set(false);
                                    }>
                                        <Face name=i18n::text(&e.name)/>
                                        <span class="min-w-0">
                                            <span class="block font-semibold text-ink">{name.clone()}</span>
                                            <span class="small muted">{format!("{} · {}", e.employee_no, i18n::text(&e.job_title))}</span>
                                        </span>
                                    </button>
                                </li>
                            }
                        }).collect_view()}
                    </ul>
                }.into_any(),
                Some(Ok(_)) if q.get().trim().chars().count() >= 2 => view! {
                    <p class="sheet muted !absolute inset-x-0 top-full z-20 mt-1.5 px-4 py-3 !shadow-over">{t!("Nobody matches.", "لا يوجد تطابق.")}</p>
                }.into_any(),
                Some(Err(e)) => view! { <p class="mt-1 text-sm text-danger">{i18n::problem(&e)}</p> }.into_any(),
                _ => ().into_any(),
            })}
        </div>
    }
}

/// Runs the estimate each time `asked` changes and shows it.
#[component]
pub fn Estimate(
    asked: RwSignal<Option<api::WhatIf>>,
    /// The picker to fill with the name when the page was opened for an employee given in the address.
    #[prop(optional)]
    picked: Option<RwSignal<Option<(String, String)>>>,
    #[prop(optional)] last_day: Option<RwSignal<String>>,
) -> impl IntoView {
    let result = Loaded::new(move || {
        let w = asked.get();
        async move {
            match w {
                Some(w) => api::post_eos_estimate(&w).await.map(Some),
                None => Ok::<_, ApiError>(None),
            }
        }
    });
    let explain = RwSignal::new(None::<api::Explain>);
    if let Some(picked) = picked {
        Effect::new(move |_| {
            if let Some(Ok(Some(r))) = result.get()
                && picked.get_untracked().is_some_and(|(id, name)| id == r.employee_id && name.is_empty())
            {
                picked.set(Some((r.employee_id.clone(), i18n::text(&r.name))));
            }
        });
    }
    view! {
        {move || match result.get() {
            None => view! { <Skeleton rows=5 cards=true/> }.into_any(),
            Some(Ok(None)) => view! {
                <div class="sheet pad">
                    <Empty
                        title=t!("Pick an employee and a last day", "اختر موظفًا وآخر يوم")
                        body=t!("Nothing is saved: this only shows what the final settlement would be.", "لا يُحفظ شيء: يعرض هذا فقط ما ستكون عليه التسوية النهائية.")
                        icon="hourglass"
                    />
                    {picked.map(|picked| view! { <Leaving asked=asked picked=picked last_day=last_day/> })}
                </div>
            }.into_any(),
            Some(Err(e)) => view! { <ErrorPanel error=e retry=Callback::new(move |_| result.refetch())/> }.into_any(),
            Some(Ok(Some(r))) => view! { <EosResult r=r explain=explain/> }.into_any(),
        }}
        <ExplainDrawer root=explain/>
    }
}

/// The people who leave this month: the settlements that somebody has to work out now.
#[component]
fn Leaving(
    asked: RwSignal<Option<api::WhatIf>>,
    picked: RwSignal<Option<(String, String)>>,
    last_day: Option<RwSignal<String>>,
) -> impl IntoView {
    let data: Loaded<api::Dashboard> = Loaded::new(api::get_dashboard);
    move || {
        let people = data.get().and_then(Result::ok).map(|d| d.leavers).unwrap_or_default();
        (!people.is_empty()).then(|| {
            view! {
                <section class="mt-6" data-testid="eos-leaving">
                    <h2>{t!("Leaving this month", "يغادرون هذا الشهر")}</h2>
                    <ul class="rows mt-2">
                        {people
                            .into_iter()
                            .map(|p| {
                                let name = i18n::text(&p.name);
                                let ask = {
                                    let (id, name, date) = (p.id.clone(), name.clone(), p.date.clone());
                                    move |_| {
                                        picked.set(Some((id.clone(), name.clone())));
                                        if let Some(last_day) = last_day {
                                            last_day.set(date.clone());
                                        }
                                        asked.set(Some(api::WhatIf {
                                            employee_id: Some(id.clone()),
                                            last_day: date.clone(),
                                        }));
                                    }
                                };
                                view! {
                                    <li class="flex flex-wrap items-center gap-x-4 gap-y-2">
                                        <Face name=p.name.en.clone()/>
                                        <span class="min-w-0 flex-1">
                                            <b class="block font-semibold">{name}</b>
                                            <span class="small muted">{format!("{} · {} {}", i18n::text(&p.job_title), t!("last day", "آخر يوم"), day(&p.date))}</span>
                                        </span>
                                        <button type="button" class="btn btn-ghost" data-testid="eos-leaver" on:click=ask>{t!("Work it out", "احسب")}</button>
                                    </li>
                                }
                            })
                            .collect_view()}
                    </ul>
                </section>
            }
        })
    }
}

#[component]
pub fn EosResult(r: api::EndOfService, explain: RwSignal<Option<api::Explain>>) -> impl IntoView {
    let g = r.gratuity.clone();
    let s = r.settlement.clone();
    let earnings: Vec<api::Line> = r.lines.iter().filter(|l| l.section == api::Section::Earning).cloned().collect();
    let deductions: Vec<api::Line> = r.lines.iter().filter(|l| l.section == api::Section::Deduction).cloned().collect();
    let earned = fmt::sum(earnings.iter().map(|l| l.amount.as_str()));
    let taken = fmt::sum(deductions.iter().map(|l| l.amount.as_str()));
    let gratuity_text = money(&g.amount);
    let owes = !is_zero(&s.deductions);
    let parts = ribbon::of_lines(&r.lines);
    let op = |sign: &'static str| view! { <span class="op" aria-hidden="true">{sign}</span> };
    view! {
        <div class="stack rise" data-testid="eos-result">
            <section class="sheet pad">
                <p class="mb-5">
                    <b class="font-semibold">{i18n::text(&r.name)}</b>
                    <span class="muted">{format!(" · {} – {} · {}", day(&r.join_date), day(&r.last_day), i18n::text(&r.service))}</span>
                </p>
                <div class="sumline sumline-top">
                    <dl>
                        <dt>{t!("End-of-service gratuity", "مكافأة نهاية الخدمة")}</dt>
                        <dd>
                            <Explained explain=g.explain.clone() open=explain text=gratuity_text/>
                            <small>
                                {if g.eligible {
                                    format!("{} {}", measured(&g.days_owed, Counted::Day), t!("of basic pay", "من الأجر الأساسي"))
                                } else {
                                    t!("Not owed", "غير مستحقة").to_owned()
                                }}
                                {g.capped.then(|| view! { <span class="chip chip-info mt-1">{t!("Capped at two years' basic wage", "بحد أقصى الأجر الأساسي لسنتين")}</span> })}
                            </small>
                        </dd>
                    </dl>
                    {op("+")}
                    <Figure
                        label=t!("Leave not taken", "الإجازة غير المستخدمة")
                        raw=s.leave_encashment.clone()
                        hint=Some(format!("{} {}", measured(&r.leave_balance_days, Counted::Day), t!("paid out", "تُصرف")))
                    />
                    {op("+")}
                    <Figure
                        label=t!("Salary to the last day", "الراتب حتى آخر يوم")
                        raw=s.pending_salary.clone()
                        hint=Some(t!("And other pay of the last month", "وغيره من مستحقات الشهر الأخير").to_owned())
                    />
                    {owes.then(|| view! {
                        {op("−")}
                        <Figure
                            label=t!("Deductions", "الاستقطاعات")
                            raw=s.deductions.clone()
                            hint=Some(t!("Advances still open, and the like", "السلف المتبقية وما شابه").to_owned())
                        />
                    })}
                    {op("=")}
                    <dl class="total">
                        <dt>{t!("Final settlement", "التسوية النهائية")}</dt>
                        <dd>
                            <span data-testid="eos-total"><Money raw=s.total.clone()/></span>
                            <small>{format!("{} {} {}", t!("Paid within", "تُدفع خلال"), counted_i(r.pay_within_days, Counted::Day), t!("of the last day", "من آخر يوم"))}</small>
                        </dd>
                    </dl>
                </div>
                <div class="mt-5"><PayRibbon parts=parts height=16 unfold=true/></div>
                <dl class="inline-facts mt-4">
                    <div data-testid="eos-years">
                        <dt>{t!("Years of service counted", "سنوات الخدمة المحتسبة")}</dt>
                        <dd>
                            <span class="num">{fmt::number(&g.years)}</span>
                            <small>{format!(" ({} {} · {} {})", counted_i(g.counted_days, Counted::Day), t!("counted", "محتسبة"), counted_i(g.service_days, Counted::Day), t!("employed", "في الخدمة"))}</small>
                        </dd>
                    </div>
                    <div data-testid="eos-earned"><dt>{t!("Everything owed", "كل المستحقات")}</dt><dd><Money raw=earned.clone()/></dd></div>
                    <div data-testid="eos-taken"><dt>{t!("Everything taken off", "كل الاستقطاعات")}</dt><dd><Money raw=taken.clone()/></dd></div>
                </dl>
            </section>
            <section class="sheet pad">
                <div class="slip-cols !mt-0">
                    <LineCard title=t!("Settlement: earnings", "التسوية: الاستحقاقات") lines=earnings explain=explain total=earned testid="eos-earnings"/>
                    <LineCard title=t!("Settlement: deductions", "التسوية: الاستقطاعات") lines=deductions explain=explain total=taken testid="eos-deductions"/>
                </div>
                <p class="small muted mt-6">
                    {format!("{} {}. ", t!("Worked out with the rule set", "تم الاحتساب بمجموعة القواعد"), r.rule_set)}
                    {t!("Open any underlined amount to see how it was worked out. This is an estimate, not legal advice.", "افتح أي مبلغ مسطر لترى كيف احتُسب. هذا تقدير وليس استشارة قانونية.")}
                </p>
            </section>
        </div>
    }
}
