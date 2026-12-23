//! A payslip where every amount explains itself: click a number to see the formula, what went in, and the rule.

use super::{Loaded, make_document, param};
use crate::api;
use crate::format as fmt;
use crate::i18n::{self, lang};
use crate::plural::{Counted, measured};
use crate::session::use_session;
use crate::t;
use crate::ui::coupons::Months;
use crate::ui::explain::{ExplainBeside, ExplainDrawer, Explained};
use crate::ui::ribbon::{self, Part, PayRibbon, Swatch};
use crate::ui::{
    ErrorPanel, Icon, Money, PageHeader, Skeleton, Spinner, Stamp, StateChip, StatusChip, at_least, day, money, period,
    use_toasts,
};
use leptos::prelude::*;

#[component]
pub fn PayslipPage() -> impl IntoView {
    let id = param("id");
    let slip: Loaded<api::PayslipView> = Loaded::new(move || {
        let id = id.get();
        async move { api::get_payslips_one(&id).await }
    });
    let explain = RwSignal::new(None::<api::Explain>);
    // On a wide screen the explanation is the lilac copy beside the payslip, open from the start; below, a drawer.
    let beside = at_least(1100);
    Effect::new(move |_| {
        let net = slip.get().and_then(Result::ok).map(|p| p.payslip.net_explain);
        explain.set(net.filter(|_| beside.get()));
    });
    view! {
        {move || match slip.get() {
            None => view! { <Skeleton rows=8 cards=true/> }.into_any(),
            Some(Err(e)) => view! { <ErrorPanel error=e retry=Callback::new(move |_| slip.refetch())/> }.into_any(),
            Some(Ok(p)) => view! { <PayslipBody p=p explain=explain beside=beside/> }.into_any(),
        }}
        {move || (!beside.get()).then(|| view! { <ExplainDrawer root=explain/> })}
    }
}

#[component]
fn PayslipBody(p: api::PayslipView, explain: RwSignal<Option<api::Explain>>, beside: Signal<bool>) -> impl IntoView {
    let session = use_session();
    let toasts = use_toasts();
    let staff = session.staff();
    if let Some(months) = use_context::<Months>() {
        months.on(&p.payslip.period);
    }
    let slip = p.payslip.clone();
    let e = p.employee.clone();
    let name = i18n::text(&e.name);
    let subtitle = if staff {
        format!("{} · {} · {}", i18n::text(&e.job_title), i18n::text(&e.department), i18n::text(&e.branch))
    } else {
        i18n::text(&e.job_title)
    };
    let downloading = RwSignal::new(false);
    let payslip_id = p.id.clone();
    let employee_id = e.id.clone();
    // The API makes a payslip's PDF for its owner and for HR, and for nobody else.
    let own = session.employee_id().as_deref() == Some(e.id.as_str());
    // One's own payslip leads back to the portal, also for the people who run the payroll.
    let back = if own { i18n::href("/me?tab=payslips") } else { i18n::href(&format!("/runs/{}", p.run_id)) };
    let makes_pdf = own || session.is(api::Role::Hr);
    let download = move |_| {
        if downloading.get_untracked() {
            return;
        }
        downloading.set(true);
        let request = api::DocumentRequest {
            employee_id: Some(employee_id.clone()),
            kind: api::Kind::Payslip,
            lang: Some(lang().api()),
            payslip_id: Some(payslip_id.clone()),
        };
        leptos::task::spawn_local(async move {
            match make_document(request).await {
                Ok(name) => toasts.ok(format!("{} {name}", t!("Saved", "تم الحفظ"))),
                Err(err) => toasts.error(&err),
            }
            downloading.set(false);
        });
    };

    let of = |section: api::Section| slip.lines.iter().filter(|l| l.section == section).cloned().collect::<Vec<_>>();
    let earnings = of(api::Section::Earning);
    let deductions = of(api::Section::Deduction);
    let (government, employer): (Vec<_>, Vec<_>) =
        of(api::Section::Employer).into_iter().partition(|l| l.code == "pension_government");
    let on_top = move |l: api::Line| {
        let text = money(&l.amount);
        view! {
            <p>
                <span>{i18n::text(&l.label)}</span>
                <span><Explained explain=l.explain open=explain text=text/></span>
            </p>
        }
    };
    let net_explain = slip.net_explain.clone();
    let parts = ribbon::of_lines(&slip.lines);
    let paid = matches!(p.status, api::Status::Paid | api::Status::Locked);
    let split = [
        (t!("Housing", "سكن"), slip.evp.housing.clone()),
        (t!("Transport", "مواصلات"), slip.evp.conveyance.clone()),
        (t!("Medical", "طبي"), slip.evp.medical.clone()),
        (t!("Air ticket", "تذكرة سفر"), slip.evp.passage.clone()),
        (t!("Overtime", "عمل إضافي"), slip.evp.overtime.clone()),
        (t!("Leave pay", "بدل إجازة"), slip.evp.leave_encashment.clone()),
        (t!("Other", "أخرى"), slip.evp.other.clone()),
    ];
    let days = [
        (t!("Days in the month", "أيام الشهر"), slip.days.period.to_string()),
        (t!("Days employed", "أيام العمل بالعقد"), slip.days.employed.to_string()),
        (t!("Unpaid days", "أيام بدون راتب"), slip.days.unpaid.to_string()),
        (t!("Days on half pay", "أيام بنصف راتب"), slip.days.half_pay.to_string()),
        (t!("A month counts as", "يُحسب الشهر"), measured(&slip.days.basis, Counted::Day)),
    ];

    view! {
        <article class=if staff { "sheet under-coupons" } else { "sheet" }>
            <div class="pad dotted-bottom slip-head">
                <PageHeader eyebrow=format!("{} · {} · {}", t!("Payslip", "قسيمة الراتب"), period(&slip.period), e.employee_no) title=name subtitle=subtitle data=true>
                    // To the person it was paid to, the stamp says all of it; "locked" is a matter of the office.
                    {(staff || !paid).then(|| view! { <StatusChip status=p.status/> })}
                    <a class="btn btn-ghost btn-sm" href=back data-testid="payslip-back">
                        <Icon name="back" class="flip h-4 w-4"/>
                        {if own { t!("My payslips", "قسائمي") } else { t!("Back to the run", "العودة إلى المسير") }}
                    </a>
                    {makes_pdf.then(|| view! {
                        <button class="btn btn-primary btn-sm" data-testid="payslip-pdf" disabled=move || downloading.get() on:click=download>
                            {move || if downloading.get() {
                                view! { <Spinner/> }.into_any()
                            } else {
                                view! { <Icon name="download" class="h-4 w-4"/> }.into_any()
                            }}
                            {t!("PDF", "ملف PDF")}
                        </button>
                    })}
                </PageHeader>
            </div>
            <div class="slip-body" data-why=move || (beside.get() && explain.with(Option::is_some)).then_some("")>
                <div class="slip-white">
                    <div class="slip-net" data-testid="payslip-net">
                        <div>
                            <p class="font-semibold text-ink-2">{t!("Net pay", "صافي الراتب")}</p>
                            <p class="amount mt-2 [--as:2.5rem] sm:[--as:3.5rem]">
                                <Explained explain=net_explain open=explain text=money(&slip.net)/>
                            </p>
                        </div>
                        {paid.then(|| view! { <Stamp text=t!("Paid", "مدفوع") class="mb-1"/> })}
                        <div class="small muted slip-hint">
                            <p class="num">{format!("{} – {}", day(&slip.from), day(&slip.to))}</p>
                            <p class="no-print flex items-start gap-1.5">
                                <Icon name="info" class="mt-[3px] h-3.5 w-3.5 shrink-0"/>
                                {t!("Open any underlined amount to see how it was worked out.", "افتح أي مبلغ مسطر لترى كيف احتُسب.")}
                            </p>
                        </div>
                    </div>
                    <PayRibbon parts=parts height=26 unfold=true/>
                    <div class="slip-cols">
                        <LineCard title=t!("Earnings", "المستحقات") lines=earnings explain=explain total=slip.gross.clone() testid="earnings"/>
                        <LineCard title=t!("Deductions", "الاستقطاعات") lines=deductions explain=explain total=slip.deductions.clone() testid="deductions"/>
                    </div>
                    <div class="slip-box">
                        <section data-testid="days">
                            <h3>{t!("Days", "الأيام")}</h3>
                            {if slip.days.employed == 0 {
                                // Somebody who had left before: there is no day to count, only earlier months to settle.
                                view! { <p data-testid="no-days"><span>{t!("No day of work in this month. This payslip only settles earlier months.", "لا يوجد يوم عمل في هذا الشهر. تسوي هذه القسيمة الأشهر السابقة فقط.")}</span></p> }.into_any()
                            } else {
                                days.into_iter().map(|(label, v)| view! { <p><span>{label}</span><span class="num">{v}</span></p> }).collect_view().into_any()
                            }}
                        </section>
                        <section data-testid="wps-split">
                            <h3 title=t!("How the bank file splits this salary into fixed and variable parts.", "كيف يقسم ملف البنك هذا الراتب إلى جزء ثابت وجزء متغير.")>
                                {t!("In the WPS salary file", "في ملف رواتب حماية الأجور")}
                            </h3>
                            <p><span>{t!("Fixed", "ثابت")}</span><Money raw=slip.fixed.clone()/></p>
                            <p><span>{t!("Variable", "متغير")}</span><Money raw=slip.variable.clone()/></p>
                            {split
                                .into_iter()
                                .filter(|(_, v)| !is_zero(v))
                                .map(|(label, v)| view! { <p class="ps-3"><span>{label}</span><Money raw=v/></p> })
                                .collect_view()}
                        </section>
                        <section data-testid="employer">
                            <h3>{t!("Paid by the employer on top", "يدفعه صاحب العمل إضافةً")}</h3>
                            {employer.is_empty().then(|| view! {
                                <p><span>{t!("No employer contributions this month.", "لا توجد مساهمات من صاحب العمل هذا الشهر.")}</span></p>
                            })}
                            {employer.into_iter().map(on_top).collect_view()}
                            <p class="font-semibold"><span>{t!("Company contributions", "مساهمات الشركة")}</span><Money raw=slip.employer_cost.clone()/></p>
                            <p data-testid="total-cost">
                                <span>{t!("Total cost to the company", "التكلفة الكاملة على الشركة")}</span>
                                <Money raw=fmt::sum([slip.gross.as_str(), slip.employer_cost.as_str()])/>
                            </p>
                            // The state pays this part of the pension: it stands outside of what the company pays.
                            {(!government.is_empty()).then(|| view! {
                                <h3 class="!mt-4">{t!("Paid by the government", "تدفعه الحكومة")}</h3>
                                {government.into_iter().map(on_top).collect_view()}
                            })}
                        </section>
                    </div>
                    {(!slip.issues.is_empty()).then(|| view! {
                        <section class="mt-7" data-testid="payslip-issues">
                            <h2>{t!("Checks on this payslip", "فحوصات هذه القسيمة")}</h2>
                            <ul class="rows mt-2">
                                {slip.issues.iter().map(|i| {
                                    let severity = match i.severity {
                                        api::Severity::Error => "error".to_owned(),
                                        api::Severity::Warning => "warning".to_owned(),
                                    };
                                    view! {
                                        <li class="flex items-start justify-between gap-4">
                                            <span class="min-w-0">{i18n::text(&i.message)}</span>
                                            <StateChip state=severity/>
                                        </li>
                                    }
                                }).collect_view()}
                            </ul>
                        </section>
                    })}
                    <p class="small muted mt-7">
                        {format!("{} {} · ", t!("Rule set", "مجموعة القواعد"), slip.rule_set)}
                        {t!("Explanations follow UAE rules as Ratib reads them; they are not legal advice.", "تتبع الشروح قواعد الإمارات كما يفهمها راتب، وهي ليست استشارة قانونية.")}
                    </p>
                </div>
                {move || beside.get().then(|| view! { <ExplainBeside root=explain/> })}
            </div>
        </article>
    }
}

pub fn is_zero(raw: &str) -> bool {
    raw.trim().trim_start_matches('-').chars().all(|c| c == '0' || c == '.')
}

/// Lines of a payslip or of a settlement, each with the colour of its part, and their total.
#[component]
pub fn LineCard(
    title: &'static str,
    lines: Vec<api::Line>,
    explain: RwSignal<Option<api::Explain>>,
    total: String,
    testid: &'static str,
) -> impl IntoView {
    view! {
        <section data-testid=testid>
            <h2>{title}</h2>
            {if lines.is_empty() {
                view! { <p class="muted py-3">{t!("None this month.", "لا شيء هذا الشهر.")}</p> }.into_any()
            } else {
                view! {
                    <ul>
                        {lines.into_iter().enumerate().map(|(i, l)| {
                            let text = money(&l.amount);
                            let carried = l.carried.clone().filter(|c| !is_zero(c));
                            view! {
                                <li class=if i == 0 { "slip-line first" } else { "slip-line" } data-testid="line" data-code=l.code.clone()>
                                    <Swatch part=line_part(&l)/>
                                    <span class="min-w-0">
                                        {i18n::text(&l.label)}
                                        {carried.map(|c| view! {
                                            <small>{format!("{} {}", money(&c), t!("carried to next month", "يُرحل إلى الشهر التالي"))}</small>
                                        })}
                                    </span>
                                    <span><Explained explain=l.explain open=explain text=text/></span>
                                </li>
                            }
                        }).collect_view()}
                    </ul>
                }.into_any()
            }}
            <p class="slip-line total">
                <span>{t!("Total", "المجموع")}</span>
                <Money raw=total/>
            </p>
        </section>
    }
}

/// What takes pay away is hatched: deductions, and earnings below zero such as days on half pay.
fn line_part(l: &api::Line) -> Part {
    if l.section == api::Section::Deduction || fmt::is_negative(&l.amount) {
        Part::Off
    } else {
        Part::of_earning(&l.code)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zero_amounts_are_left_out() {
        assert!(is_zero("0.00"));
        assert!(is_zero("-0.00"));
        assert!(is_zero("0"));
        assert!(!is_zero("0.01"));
        assert!(!is_zero("150.00"));
    }
}
