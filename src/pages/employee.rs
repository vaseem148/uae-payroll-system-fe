//! One employee: who they are, their contracts (versions), pay inputs, leave, payslips and letters. HR changes pay
//! here; nobody changes their own (the API refuses it with `own_record`).

use super::ask_leave::{EnterLeave, counting};
use super::bank::BankDialog;
use super::{Loaded, leave_kind, make_document, param, query};
use crate::api::{self, ApiError};
use crate::app::{NotAllowed, allowed};
use crate::format as fmt;
use crate::i18n::{self, lang};
use crate::plural::{Counted, counted_i, measured};
use crate::session::{Area, use_session};
use crate::t;
use crate::ui::ask::{Ask, Asking, Question};
use crate::ui::explain::{ExplainDrawer, Explained};
use crate::ui::ribbon::{Legend, Part, PayRibbon, Swatch};
use crate::ui::{
    Empty, ErrorPanel, Face, FormError, Icon, Modal, Money, PageHeader, Skeleton, Spinner, StateChip, StatusChip, Tabs,
    day, money, period, use_toasts,
};
use futures::future::FutureExt;
use leptos::prelude::*;

#[component]
pub fn EmployeePage() -> impl IntoView {
    if !allowed(Area::Employees) {
        return view! { <NotAllowed/> }.into_any();
    }
    let id = param("id");
    let person: Loaded<api::EmployeeDetail> = Loaded::new(move || {
        let id = id.get();
        async move { api::get_employees_one(&id).await }
    });
    view! {
        {move || match person.get() {
            None => view! { <Skeleton rows=6/> }.into_any(),
            Some(Err(e)) => view! { <ErrorPanel error=e retry=Callback::new(move |_| person.refetch())/> }.into_any(),
            Some(Ok(p)) => view! { <EmployeeBody p=p reload=Callback::new(move |_| person.refetch())/> }.into_any(),
        }}
    }
    .into_any()
}

pub fn input_kind(kind: &str) -> &'static str {
    match kind {
        "item" => t!("Pay item", "بند راتب"),
        "time" => t!("Time", "وقت"),
        "advance" => t!("Advance", "سلفة"),
        "leave" => t!("Leave", "إجازة"),
        _ => t!("Input", "مدخل"),
    }
}

#[component]
fn EmployeeBody(p: api::EmployeeDetail, reload: Callback<()>) -> impl IntoView {
    let session = use_session();
    let hr = session.is(api::Role::Hr);
    // Nobody changes their own pay, not even in HR: the API refuses it, so the buttons are not there.
    let own = session.employee_id().as_deref() == Some(p.id.as_str());
    let edits = hr && !own;
    let tab = query("tab");
    let current = Signal::derive(move || {
        let t = tab.get();
        if t.is_empty() { "overview".to_owned() } else { t }
    });
    let name = i18n::text(&p.name);
    let base = format!("/employees/{}", p.id);
    let subtitle = format!("{} · {} · {}", i18n::text(&p.job_title), i18n::text(&p.department), i18n::text(&p.branch));
    let mut tabs = vec![
        ("overview", t!("Overview", "نظرة عامة")),
        ("contracts", t!("Contracts", "العقود")),
        ("inputs", t!("Pay inputs", "مدخلات الراتب")),
        ("leave", t!("Leave", "الإجازات")),
        ("payslips", t!("Payslips", "القسائم")),
    ];
    // The API writes letters for the person themselves and for HR, and for nobody else.
    let letters = hr || own;
    if letters {
        tabs.push(("letters", t!("Letters", "الخطابات")));
    }
    if edits {
        tabs.push(("exit", t!("Leaving", "المغادرة")));
    }
    let p = StoredValue::new(p);
    view! {
        <div class="sheet">
            <div class="pad !pb-5 flex items-start gap-4">
                <span class="face-large no-phone"><Face name=p.with_value(|p| i18n::text(&p.name))/></span>
                <div class="min-w-0 flex-1">
                    <PageHeader eyebrow=p.with_value(|p| p.employee_no.clone()) title=name subtitle=subtitle data=true>
                        {p.with_value(|p| p.uae_national).then(|| view! { <span class="chip chip-brand">{t!("UAE national", "مواطن")}</span> })}
            {p.with_value(|p| p.last_day.clone()).map(|d| view! { <span class="chip chip-warn">{format!("{} {}", t!("Last day", "آخر يوم"), day(&d))}</span> })}
                    </PageHeader>
                </div>
            </div>
            {(hr && own).then(|| view! {
                <p class="note small mx-5 mb-5 sm:mx-7" data-testid="own-record">{t!("This is your own record. Another person in HR makes its changes.", "هذا سجلك أنت. يُجري تعديلاته موظف موارد بشرية آخر.")}</p>
            })}
            <div class="sheet-tabs"><Tabs tabs=tabs current=current base=base/></div>
        </div>
        {move || match current.get().as_str() {
            "contracts" => view! { <Contracts p=p.get_value() hr=edits reload=reload/> }.into_any(),
            "inputs" => view! { <Inputs p=p.get_value() hr=edits reload=reload/> }.into_any(),
            "leave" => view! { <LeaveTab p=p.get_value() hr=hr/> }.into_any(),
            "payslips" => view! { <PayslipList p=p.get_value()/> }.into_any(),
            "letters" if letters => view! { <Letters id=p.with_value(|p| p.id.clone()) hr=hr/> }.into_any(),
            "exit" if edits => view! { <Exit p=p.get_value() reload=reload/> }.into_any(),
            _ => view! { <Overview p=p.get_value() edits=edits reload=reload/> }.into_any(),
        }}
    }
}

fn mask(iban: &str) -> String {
    let clean: String = iban.chars().filter(|c| !c.is_whitespace()).collect();
    match (clean.get(..4), clean.len().checked_sub(4).and_then(|at| clean.get(at..))) {
        (Some(start), Some(end)) if clean.len() > 8 => format!("{start}•••• {end}"),
        _ => clean,
    }
}

/// The version of the contract that counts on a day: the last one that has started. Before the first one starts (a
/// person who joins next month) it is the first.
fn in_force<'a>(contracts: &'a [api::ContractView], day: &str) -> Option<&'a api::ContractView> {
    contracts
        .iter()
        .filter(|c| c.effective_from.as_str() <= day)
        .max_by(|a, b| (&a.effective_from, a.version).cmp(&(&b.effective_from, b.version)))
        .or_else(|| contracts.iter().min_by(|a, b| a.effective_from.cmp(&b.effective_from)))
}

/// A nationality by its ISO code, in the language of the page (the code itself when it is not in the list).
pub fn nationality(code: &str) -> String {
    let name = match code {
        "AE" => t!("United Arab Emirates", "الإمارات العربية المتحدة"),
        "IN" => t!("India", "الهند"),
        "PK" => t!("Pakistan", "باكستان"),
        "PH" => t!("Philippines", "الفلبين"),
        "EG" => t!("Egypt", "مصر"),
        "JO" => t!("Jordan", "الأردن"),
        "LB" => t!("Lebanon", "لبنان"),
        "NP" => t!("Nepal", "نيبال"),
        "BD" => t!("Bangladesh", "بنغلاديش"),
        "LK" => t!("Sri Lanka", "سريلانكا"),
        "GB" => t!("United Kingdom", "المملكة المتحدة"),
        "KE" => t!("Kenya", "كينيا"),
        "SY" => t!("Syria", "سوريا"),
        "SD" => t!("Sudan", "السودان"),
        "SA" => t!("Saudi Arabia", "السعودية"),
        "OM" => t!("Oman", "عُمان"),
        "US" => t!("United States", "الولايات المتحدة"),
        _ => return code.to_owned(),
    };
    name.to_owned()
}

/// The pension schemes of UAE nationals the API knows (the code itself for another one).
pub fn pension_scheme(code: &str) -> String {
    let name = match code {
        "gpssa_2023" => t!("GPSSA, insured from 31 Oct 2023", "الهيئة العامة للمعاشات، مؤمن عليه منذ 31 أكتوبر 2023"),
        "gpssa_1999" => t!("GPSSA, insured before 31 Oct 2023", "الهيئة العامة للمعاشات، مؤمن عليه قبل 31 أكتوبر 2023"),
        "adpf_2023" => t!("Abu Dhabi Pension Fund, from 1 Dec 2023", "صندوق أبوظبي للمعاشات، منذ 1 ديسمبر 2023"),
        "adpf_2000" => t!("Abu Dhabi Pension Fund, before 1 Dec 2023", "صندوق أبوظبي للمعاشات، قبل 1 ديسمبر 2023"),
        _ => return code.to_owned(),
    };
    name.to_owned()
}

#[component]
fn Overview(p: api::EmployeeDetail, edits: bool, reload: Callback<()>) -> impl IntoView {
    let changing = RwSignal::new(false);
    let who = RwSignal::new(Some((p.id.clone(), i18n::text(&p.name))));
    let has_bank = p.bank.is_some();
    let contract = in_force(&p.contracts, &fmt::uae_today()).cloned();
    let row = |label: &'static str, value: String| view! { <div><dt>{label}</dt><dd>{value}</dd></div> };
    view! {
        <div class="two-one items-start">
            <section class="sheet box">
                <h2>{t!("Person and job", "الشخص والوظيفة")}</h2>
                <dl class="rows pairs mt-2 pairs-two">
                    {row(t!("Email", "البريد"), p.email.clone())}
                    {row(t!("Mobile", "الجوال"), format!("\u{2066}{}\u{2069}", p.phone))}
                    {row(t!("Nationality", "الجنسية"), nationality(&p.nationality))}
                    {row(t!("Gender", "الجنس"), if p.gender == "female" { t!("Female", "أنثى").to_owned() } else { t!("Male", "ذكر").to_owned() })}
                    {row(t!("Born", "تاريخ الميلاد"), day(&p.birth_date))}
                    {row(t!("Joined", "تاريخ الالتحاق"), day(&p.join_date))}
                    {row(t!("Probation ends", "نهاية فترة التجربة"), p.probation_end.as_deref().map(day).unwrap_or_else(|| "—".into()))}
                    {row(t!("Manager", "المدير"), p.manager.as_ref().map(i18n::text).unwrap_or_else(|| "—".into()))}
                    {row(t!("Emirates ID", "الهوية الإماراتية"), p.emirates_id.clone())}
                    {row(t!("MOHRE person id", "الرقم الشخصي"), p.person_id.clone())}
                    {row(t!("Labour card", "بطاقة العمل"), p.labour_card_no.clone())}
                    {row(t!("Pension scheme", "نظام المعاشات"), p.pension_scheme.as_deref().map(pension_scheme).unwrap_or_else(|| "—".into()))}
                </dl>
            </section>
            <div class="sheet">
                <section class="box">
                    <h2>{t!("Pay now", "الراتب الحالي")}</h2>
                    {match contract {
                        Some(c) => view! {
                            <p class="amount mb-2 mt-3 [--as:2.125rem]"><Money raw=c.gross.clone()/></p>
                            <p class="small muted">{format!("{} {} · {} {}", t!("Contract version", "نسخة العقد"), c.version, t!("since", "منذ"), day(&c.effective_from))}</p>
                            <div class="mt-4"><PayRibbon parts=contract_parts(&c) height=16 unfold=true/></div>
                            <ul class="rows mt-2">
                                {contract_parts(&c).into_iter().filter(|(_, v)| !super::payslip::is_zero(v)).map(|(part, v)| view! {
                                    <li class="flex items-center gap-2.5"><Swatch part=part/>{part.label()}<span class="ms-auto font-semibold"><Money raw=v/></span></li>
                                }).collect_view()}
                            </ul>
                        }.into_any(),
                        None => view! { <p class="muted mt-2">{t!("No contract on file.", "لا يوجد عقد مسجل.")}</p> }.into_any(),
                    }}
                </section>
                <section class="box dotted-top">
                    <div class="flex items-center justify-between gap-3">
                        <h2>{t!("Bank (WPS)", "البنك (حماية الأجور)")}</h2>
                        {edits.then(|| view! {
                            <button class="btn btn-ghost btn-sm" data-testid="change-bank" on:click=move |_| changing.set(true)>
                                {if has_bank { t!("Change", "عدّل") } else { t!("Add", "أضف") }}
                            </button>
                        })}
                    </div>
                    {match p.bank.clone() {
                        Some(b) => view! {
                            <p class="mt-2 font-semibold">{b.bank_name}</p>
                            <p class="code"><span class="d">{mask(&b.iban)}</span> " · " <span class="d">{b.routing_code}</span></p>
                        }.into_any(),
                        None => view! { <p class="mt-2 text-danger">{t!("No bank account: the salary cannot go into a WPS file.", "لا يوجد حساب بنكي: لا يمكن إدراج الراتب في ملف حماية الأجور.")}</p> }.into_any(),
                    }}
                </section>
            </div>
        </div>
        {edits.then(|| view! { <BankDialog open=changing who=who saved=reload/> })}
    }
}

#[component]
fn Contracts(p: api::EmployeeDetail, hr: bool, reload: Callback<()>) -> impl IntoView {
    let open = RwSignal::new(false);
    let mut contracts = p.contracts.clone();
    contracts.sort_by_key(|c| std::cmp::Reverse(c.version));
    let current = contracts.first().cloned();
    let today = fmt::uae_today();
    view! {
        <section class="sheet pad">
            <div class="head">
                <div>
                    <h2>{t!("Contracts", "العقود")}</h2>
                    <p class="small muted mt-1 max-w-2xl">{t!("A change of pay is a new version from a day; earlier months keep the version they were paid with.", "تغيير الراتب نسخة جديدة تبدأ من يوم محدد؛ وتحتفظ الأشهر السابقة بالنسخة التي دُفعت بها.")}</p>
                </div>
                {hr.then(|| view! {
                    <button class="btn btn-primary btn-sm" data-testid="new-contract" on:click=move |_| open.set(true)>
                        <Icon name="plus" class="h-4 w-4"/>
                        {t!("New version", "نسخة جديدة")}
                    </button>
                })}
            </div>
            <ul class="rows-dotted mt-3">
                {contracts.into_iter().map(|c| {
                    let to = match c.effective_to.as_deref() {
                        Some(to) => format!(" – {}", day(to)),
                        None if c.effective_from > today => String::new(),
                        None => format!(" – {}", t!("now", "حتى الآن")),
                    };
                    view! {
                        <li class="contract" data-testid="contract-row">
                            <div class="min-w-0">
                                <p class="font-semibold">{format!("{} {}", t!("Version", "النسخة"), c.version)}</p>
                                <p class="small muted">{format!("{}{to}", day(&c.effective_from))}</p>
                                {(!c.note.is_empty()).then(|| view! { <p class="small mt-0.5 break-words">{c.note.clone()}</p> })}
                            </div>
                            <div class="small-legend min-w-0">
                                <PayRibbon parts=contract_parts(&c) height=16/>
                                <div class="mt-2.5"><Legend parts=contract_parts(&c)/></div>
                            </div>
                            <p class="contract-sum">
                                <span class="small muted block">{t!("Gross", "الإجمالي")}</span>
                                <span class="text-base font-semibold"><Money raw=c.gross.clone()/></span>
                            </p>
                        </li>
                    }
                }).collect_view()}
            </ul>
        </section>
        {hr.then(|| view! { <NewContractForm id=p.id.clone() current=current open=open reload=reload/> })}
    }
}

#[component]
fn NewContractForm(
    id: String,
    current: Option<api::ContractView>,
    open: RwSignal<bool>,
    reload: Callback<()>,
) -> impl IntoView {
    let toasts = use_toasts();
    let from = RwSignal::new(fmt::uae_today());
    let basic = RwSignal::new(current.as_ref().map(|c| c.basic.clone()).unwrap_or_default());
    let housing = RwSignal::new(current.as_ref().map(|c| c.housing.clone()).unwrap_or_default());
    let transport = RwSignal::new(current.as_ref().map(|c| c.transport.clone()).unwrap_or_default());
    let other = RwSignal::new(current.as_ref().map(|c| c.other.clone()).unwrap_or_default());
    let note = RwSignal::new(String::new());
    let error = RwSignal::new(None::<ApiError>);
    let busy = RwSignal::new(false);
    let id = StoredValue::new(id);
    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let opt = |s: String| Some(s).filter(|s| !s.is_empty());
        let money = |s: RwSignal<String>| fmt::typed_amount(&s.get_untracked());
        let request = api::NewContract {
            air_ticket_annual: None,
            basic: money(basic),
            effective_from: from.get_untracked(),
            housing: opt(money(housing)),
            note: opt(note.get_untracked().trim().to_owned()),
            other: opt(money(other)),
            rest_days: None,
            transport: opt(money(transport)),
        };
        let id = id.get_value();
        if busy.get_untracked() {
            return;
        }
        busy.set(true);
        error.set(None);
        leptos::task::spawn_local(async move {
            match api::post_employees_contracts(&id, &request).await {
                Ok(_) => {
                    open.set(false);
                    toasts.ok(t!("New contract version saved", "حُفظت نسخة العقد الجديدة"));
                    reload.try_run(());
                }
                Err(e) => error.set(Some(e)),
            }
            busy.set(false);
        });
    };
    let money_field = move |label: &'static str, value: RwSignal<String>, required: bool| {
        view! {
            <label class="block">
                <span class="label">{label}</span>
                <input class="field num" inputmode="decimal" dir="ltr" required=required prop:value=move || value.get() on:input=move |ev| value.set(event_target_value(&ev))/>
            </label>
        }
    };
    view! {
        <Modal open=open title=t!("New contract version", "نسخة عقد جديدة") testid="contract-dialog">
            <form class="space-y-4" on:submit=submit>
                <label class="block">
                    <span class="label">{t!("In force from", "سارية من")}</span>
                    <input class="field" type="date" required prop:value=move || from.get() on:input=move |ev| from.set(event_target_value(&ev))/>
                </label>
                <div class="grid gap-3 sm:grid-cols-2">
                    {money_field(t!("Basic (AED)", "الأساسي (درهم)"), basic, true)}
                    {money_field(t!("Housing (AED)", "السكن (درهم)"), housing, false)}
                    {money_field(t!("Transport (AED)", "المواصلات (درهم)"), transport, false)}
                    {money_field(t!("Other (AED)", "أخرى (درهم)"), other, false)}
                </div>
                <label class="block">
                    <span class="label">{t!("Note", "ملاحظة")}</span>
                    <input class="field" maxlength="200" prop:value=move || note.get() on:input=move |ev| note.set(event_target_value(&ev))/>
                </label>
                <FormError error=error/>
                <div class="foot">
                    <button type="button" class="btn btn-ghost" on:click=move |_| open.set(false)>{t!("Cancel", "إلغاء")}</button>
                    <button type="submit" class="btn btn-primary" disabled=move || busy.get() data-testid="contract-submit">{t!("Save the version", "احفظ النسخة")}</button>
                </div>
            </form>
        </Modal>
    }
}

/// What stands under an input: the kind of an item and how long it goes on, how an advance is recovered, and what
/// somebody typed with it.
fn input_detail(i: &api::InputRow) -> String {
    let mut parts = Vec::new();
    if let Some(category) = &i.category {
        let known = api::Category::ALL.into_iter().find(|c| c.as_str() == category);
        parts.push(known.map_or_else(|| category.clone(), |c| category_label(c).to_owned()));
    }
    match &i.until {
        Some(until) if i.recurring => {
            parts.push(format!("{} {}", t!("every month until", "كل شهر حتى"), period(until)));
        }
        _ if i.recurring => parts.push(t!("every month", "كل شهر").to_owned()),
        _ => {}
    }
    if let Some(instalment) = &i.instalment {
        let mut text = format!("{} {}", money(instalment), t!("a month", "في الشهر"));
        if let Some(from) = &i.from {
            text = format!("{text} {} {}", t!("from", "من"), period(from));
        }
        parts.push(text);
    }
    if !i.note.trim().is_empty() {
        parts.push(i.note.trim().to_owned());
    }
    parts.join(" · ")
}

/// An item counts from a month on, not from a day.
fn input_date(i: &api::InputRow) -> String {
    if i.kind == "item" { period(i.date.get(..7).unwrap_or(&i.date)) } else { day(&i.date) }
}

pub fn category_label(c: api::Category) -> &'static str {
    match c {
        api::Category::Bonus => t!("Bonus", "مكافأة"),
        api::Category::Commission => t!("Commission", "عمولة"),
        api::Category::Allowance => t!("Allowance", "بدل"),
        api::Category::Reimbursement => t!("Reimbursement", "تعويض مصاريف"),
        api::Category::OtherEarning => t!("Other earning", "استحقاق آخر"),
        api::Category::Advance => t!("Advance", "سلفة"),
        api::Category::Loan => t!("Loan", "قرض"),
        api::Category::Overpayment => t!("Overpayment back", "استرداد مبلغ زائد"),
        api::Category::Fine => t!("Fine", "غرامة"),
        api::Category::Damage => t!("Damage", "تعويض أضرار"),
        api::Category::CourtDebt => t!("Court order", "أمر محكمة"),
        api::Category::OtherDeduction => t!("Other deduction", "استقطاع آخر"),
    }
}

pub fn time_label(k: api::TimeKind) -> &'static str {
    match k {
        api::TimeKind::Overtime => t!("Overtime", "عمل إضافي"),
        api::TimeKind::NightOvertime => t!("Night overtime (22:00–04:00)", "عمل إضافي ليلي (22:00–04:00)"),
        api::TimeKind::RestDay => t!("Work on a rest day", "عمل في يوم الراحة"),
        api::TimeKind::PublicHoliday => t!("Work on a public holiday", "عمل في عطلة رسمية"),
        api::TimeKind::UnpaidAbsence => t!("Unpaid absence (hours)", "غياب بدون أجر (ساعات)"),
    }
}

/// The last month of this person that is approved, paid or locked.
fn settled_until(payslips: &[api::PayslipLink]) -> Option<&str> {
    let settled =
        |s: &&api::PayslipLink| matches!(s.status, api::Status::Approved | api::Status::Paid | api::Status::Locked);
    payslips.iter().filter(settled).map(|s| s.period.as_str()).max()
}

/// Whether there is something left to remove: a recurring item that ended with a paid month is history.
fn removable(i: &api::InputRow, settled: Option<&str>) -> bool {
    !(i.recurring && i.until.as_deref().is_some_and(|until| Some(until) <= settled))
}

/// The question before an input is removed, with what follows from it.
fn removal(person: &str, i: &api::InputRow) -> Question {
    let amount = if i.kind == "time" { measured(&i.amount, Counted::Hour) } else { money(&i.amount) };
    let about = format!("{} · {} · {amount}", i18n::text(&i.label), input_date(i));
    let (person, id) = (person.to_owned(), i.id.clone());
    match i.kind.as_str() {
        "time" => Question::new(
            t!("Remove these hours?", "حذف هذه الساعات؟"),
            about,
            t!(
                "They go out of their month. If that month is locked, the difference goes into the next run as a correction.",
                "تخرج من شهرها. وإذا كان ذلك الشهر مقفلًا، يدخل الفرق في المسير التالي كتصحيح."
            ),
            (t!("Remove", "احذف"), t!("Hours removed", "حُذفت الساعات")),
            move || {
                let (person, id) = (person.clone(), id.clone());
                async move { api::delete_employees_time_one(&person, &id).await }.boxed_local()
            },
        ),
        "advance" => Question::new(
            t!("Remove this advance?", "حذف هذه السلفة؟"),
            about,
            t!(
                "Nothing is taken off the salary for it any more. This works only while no approved month has recovered a part of it.",
                "لن يُستقطع شيء من الراتب مقابلها بعد الآن. هذا ممكن فقط ما دام لم يسترد أي شهر معتمد جزءًا منها."
            ),
            (t!("Remove", "احذف"), t!("Advance removed", "حُذفت السلفة")),
            move || {
                let (person, id) = (person.clone(), id.clone());
                async move { api::delete_employees_advances_one(&person, &id).await }.boxed_local()
            },
        ),
        _ => Question::new(
            t!("Remove this pay item?", "حذف بند الراتب هذا؟"),
            about,
            if i.recurring {
                t!(
                    "No open month has it any more. Months that have paid it already keep it.",
                    "لن يكون في أي شهر مفتوح. وتحتفظ به الأشهر التي دفعته بالفعل."
                )
            } else {
                t!(
                    "It goes out of its month. This works only while that month is not approved.",
                    "يخرج من شهره. هذا ممكن فقط ما دام ذلك الشهر غير معتمد."
                )
            },
            (t!("Remove", "احذف"), t!("Pay item removed", "حُذف بند الراتب")),
            move || {
                let (person, id) = (person.clone(), id.clone());
                async move { api::delete_employees_items_one(&person, &id).await }.boxed_local()
            },
        ),
    }
}

#[component]
fn Inputs(p: api::EmployeeDetail, hr: bool, reload: Callback<()>) -> impl IntoView {
    let asking = Asking::new();
    let settled = settled_until(&p.payslips).map(str::to_owned);
    let person = StoredValue::new(p.id.clone());
    let form = RwSignal::new(None::<&'static str>);
    let open = RwSignal::new(false);
    Effect::new(move |_| {
        if !open.get() {
            form.set(None);
        }
    });
    let show = move |f: &'static str| {
        form.set(Some(f));
        open.set(true);
    };
    let id = p.id.clone();
    view! {
        <section class="sheet pad">
            <div class="head">
                <div>
                    <h2>{t!("Pay inputs", "مدخلات الراتب")}</h2>
                    <p class="small muted mt-1 max-w-2xl">{t!("One-off and recurring items, hours and advances that go into the next calculation of the month they belong to.", "البنود لمرة واحدة والمتكررة والساعات والسلف التي تدخل في الاحتساب التالي للشهر الذي تخصه.")}</p>
                </div>
                {hr.then(|| view! {
                    <div class="flex flex-wrap gap-2">
                        <button class="btn btn-ghost btn-sm" data-testid="add-item" on:click=move |_| show("item")><Icon name="plus" class="h-4 w-4"/>{t!("Pay item", "بند راتب")}</button>
                        <button class="btn btn-ghost btn-sm" data-testid="add-time" on:click=move |_| show("time")><Icon name="clock" class="h-4 w-4"/>{t!("Hours", "ساعات")}</button>
                        <button class="btn btn-ghost btn-sm" data-testid="add-advance" on:click=move |_| show("advance")><Icon name="wallet" class="h-4 w-4"/>{t!("Advance", "سلفة")}</button>
                    </div>
                })}
            </div>
            {if p.inputs.is_empty() {
                view! { <div class="mt-4"><Empty title=t!("No pay inputs", "لا توجد مدخلات") body=t!("Items, hours and advances appear here.", "تظهر هنا البنود والساعات والسلف.") icon="coins"/></div> }.into_any()
            } else {
                view! {
                    <table class="table mt-3">
                        <thead>
                            <tr>
                                <th>{t!("What", "البيان")}</th>
                                <th class="no-phone">{t!("Kind", "النوع")}</th>
                                <th class="no-phone">{t!("Day", "اليوم")}</th>
                                <th class="end">{t!("Amount or hours", "المبلغ أو الساعات")}</th>
                                {hr.then(|| view! { <th class="w-11"><span class="sr-only">{t!("Remove", "احذف")}</span></th> })}
                            </tr>
                        </thead>
                        <tbody>
                            {p.inputs.iter().map(|i| view! {
                                <tr data-testid="input-row">
                                    <td>
                                        <p class="font-semibold">{i18n::text(&i.label)}</p>
                                        <p class="small muted break-words">{input_detail(i)}</p>
                                        <p class="small muted only-phone">{format!("{} · {}", input_kind(&i.kind), input_date(i))}</p>
                                    </td>
                                    <td class="no-phone"><span class="chip">{input_kind(&i.kind)}</span></td>
                                    <td class="num no-phone">{input_date(i)}</td>
                                    <td class="num end font-semibold">{if i.kind == "time" { measured(&i.amount, Counted::Hour) } else { money(&i.amount) }}</td>
                                    {hr.then(|| {
                                        let row = i.clone();
                                        let label = format!("{}: {}", t!("Remove", "احذف"), i18n::text(&i.label));
                                        view! {
                                            <td class="!py-0 !ps-0 text-end">
                                                {removable(i, settled.as_deref()).then(|| view! {
                                                    <button
                                                        class="btn-icon -me-2"
                                                        aria-label=label
                                                        title=t!("Remove", "احذف")
                                                        data-testid="remove-input"
                                                        disabled=move || asking.waiting()
                                                        on:click=move |_| asking.ask(removal(&person.get_value(), &row))
                                                    >
                                                        <Icon name="trash" class="h-[18px] w-[18px]"/>
                                                    </button>
                                                })}
                                            </td>
                                        }
                                    })}
                                </tr>
                            }).collect_view()}
                        </tbody>
                    </table>
                }.into_any()
            }}
        </section>
        {hr.then(|| {
            let id = StoredValue::new(id.clone());
            view! {
                <Ask asking=asking reload=reload testid="remove-dialog"/>
                <Modal open=open title=t!("Add a pay input", "أضف مدخلًا للراتب") testid="input-dialog">
                    {move || match form.get() {
                        Some("time") => view! { <TimeForm id=id.get_value() open=open reload=reload/> }.into_any(),
                        Some("advance") => view! { <AdvanceForm id=id.get_value() open=open reload=reload/> }.into_any(),
                        _ => view! { <ItemForm id=id.get_value() open=open reload=reload/> }.into_any(),
                    }}
                </Modal>
            }
        })}
    }
}

fn current_period() -> String {
    fmt::uae_today().get(..7).unwrap_or("2026-12").to_owned()
}

#[component]
fn ItemForm(id: String, open: RwSignal<bool>, reload: Callback<()>) -> impl IntoView {
    let toasts = use_toasts();
    let category = RwSignal::new(api::Category::Bonus);
    let label = RwSignal::new(String::new());
    let label_ar = RwSignal::new(String::new());
    let amount = RwSignal::new(String::new());
    let start = RwSignal::new(current_period());
    let recurring = RwSignal::new(false);
    let end = RwSignal::new(String::new());
    let error = RwSignal::new(None::<ApiError>);
    let busy = RwSignal::new(false);
    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let request = api::NewItem {
            amount: fmt::typed_amount(&amount.get_untracked()),
            category: category.get_untracked(),
            end_period: Some(end.get_untracked()).filter(|e| recurring.get_untracked() && !e.is_empty()),
            label: label.get_untracked().trim().to_owned(),
            label_ar: Some(label_ar.get_untracked().trim().to_owned()).filter(|s| !s.is_empty()),
            recurring: Some(recurring.get_untracked()),
            start_period: start.get_untracked(),
        };
        let id = id.clone();
        if busy.get_untracked() {
            return;
        }
        busy.set(true);
        error.set(None);
        leptos::task::spawn_local(async move {
            match api::post_employees_items(&id, &request).await {
                Ok(_) => {
                    open.set(false);
                    toasts.ok(t!("Pay item saved", "حُفظ بند الراتب"));
                    reload.try_run(());
                }
                Err(e) => error.set(Some(e)),
            }
            busy.set(false);
        });
    };
    view! {
        <form class="space-y-4" on:submit=submit>
            <label class="block">
                <span class="label">{t!("Kind", "النوع")}</span>
                <select class="field" data-testid="item-category" on:change=move |ev| {
                    let v = event_target_value(&ev);
                    if let Some(c) = api::Category::ALL.into_iter().find(|c| c.as_str() == v) {
                        category.set(c);
                    }
                }>
                    {api::Category::ALL.into_iter().filter(|c| *c != api::Category::Advance).map(|c| view! {
                        <option value=c.as_str() selected=c == api::Category::Bonus>{category_label(c)}</option>
                    }).collect_view()}
                </select>
            </label>
            <div class="grid gap-3 sm:grid-cols-2">
                <label class="block">
                    <span class="label">{t!("Label in English", "الوصف بالإنجليزية")}</span>
                    <input class="field" required maxlength="80" data-testid="item-label" prop:value=move || label.get() on:input=move |ev| label.set(event_target_value(&ev))/>
                </label>
                <label class="block">
                    <span class="label">{t!("Label in Arabic", "الوصف بالعربية")}</span>
                    <input class="field" maxlength="80" dir="rtl" prop:value=move || label_ar.get() on:input=move |ev| label_ar.set(event_target_value(&ev))/>
                </label>
                <label class="block">
                    <span class="label">{t!("Amount (AED)", "المبلغ (درهم)")}</span>
                    <input class="field num" required inputmode="decimal" dir="ltr" data-testid="item-amount" prop:value=move || amount.get() on:input=move |ev| amount.set(event_target_value(&ev))/>
                </label>
                <label class="block">
                    <span class="label">{t!("Month", "الشهر")}</span>
                    <input class="field" type="month" required prop:value=move || start.get() on:input=move |ev| start.set(event_target_value(&ev))/>
                </label>
            </div>
            <label class="flex items-center gap-2.5">
                <input type="checkbox" class="check" prop:checked=move || recurring.get() on:change=move |ev| recurring.set(event_target_checked(&ev))/>
                {t!("Every month from then on", "كل شهر من ذلك الحين")}
            </label>
            {move || recurring.get().then(|| view! {
                <label class="block">
                    <span class="label">{t!("Last month (optional)", "آخر شهر (اختياري)")}</span>
                    <input class="field" type="month" prop:value=move || end.get() on:input=move |ev| end.set(event_target_value(&ev))/>
                </label>
            })}
            <FormError error=error/>
            <div class="foot">
                <button type="button" class="btn btn-ghost" on:click=move |_| open.set(false)>{t!("Cancel", "إلغاء")}</button>
                <button type="submit" class="btn btn-primary" disabled=move || busy.get() data-testid="item-submit">{t!("Save", "احفظ")}</button>
            </div>
        </form>
    }
}

#[component]
fn TimeForm(id: String, open: RwSignal<bool>, reload: Callback<()>) -> impl IntoView {
    let toasts = use_toasts();
    let kind = RwSignal::new(api::TimeKind::Overtime);
    let date = RwSignal::new(fmt::uae_today());
    let hours = RwSignal::new(String::new());
    let note = RwSignal::new(String::new());
    let error = RwSignal::new(None::<ApiError>);
    let busy = RwSignal::new(false);
    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let request = api::NewTime {
            date: date.get_untracked(),
            hours: fmt::typed_amount(&hours.get_untracked()),
            kind: kind.get_untracked(),
            note: Some(note.get_untracked().trim().to_owned()).filter(|s| !s.is_empty()),
        };
        let id = id.clone();
        if busy.get_untracked() {
            return;
        }
        busy.set(true);
        error.set(None);
        leptos::task::spawn_local(async move {
            match api::post_employees_time(&id, &request).await {
                Ok(_) => {
                    open.set(false);
                    toasts.ok(t!("Hours saved", "حُفظت الساعات"));
                    reload.try_run(());
                }
                Err(e) => error.set(Some(e)),
            }
            busy.set(false);
        });
    };
    view! {
        <form class="space-y-4" on:submit=submit>
            <label class="block">
                <span class="label">{t!("Kind", "النوع")}</span>
                <select class="field" on:change=move |ev| {
                    let v = event_target_value(&ev);
                    if let Some(k) = api::TimeKind::ALL.into_iter().find(|k| k.as_str() == v) {
                        kind.set(k);
                    }
                }>
                    {api::TimeKind::ALL.into_iter().map(|k| view! { <option value=k.as_str()>{time_label(k)}</option> }).collect_view()}
                </select>
            </label>
            <div class="grid gap-3 sm:grid-cols-2">
                <label class="block">
                    <span class="label">{t!("Day", "اليوم")}</span>
                    <input class="field" type="date" required prop:value=move || date.get() on:input=move |ev| date.set(event_target_value(&ev))/>
                </label>
                <label class="block">
                    <span class="label">{t!("Hours", "الساعات")}</span>
                    <input class="field num" required inputmode="decimal" dir="ltr" data-testid="time-hours" prop:value=move || hours.get() on:input=move |ev| hours.set(event_target_value(&ev))/>
                </label>
            </div>
            <label class="block">
                <span class="label">{t!("Note", "ملاحظة")}</span>
                <input class="field" maxlength="200" prop:value=move || note.get() on:input=move |ev| note.set(event_target_value(&ev))/>
            </label>
            <FormError error=error/>
            <div class="foot">
                <button type="button" class="btn btn-ghost" on:click=move |_| open.set(false)>{t!("Cancel", "إلغاء")}</button>
                <button type="submit" class="btn btn-primary" disabled=move || busy.get() data-testid="time-submit">{t!("Save", "احفظ")}</button>
            </div>
        </form>
    }
}

#[component]
fn AdvanceForm(id: String, open: RwSignal<bool>, reload: Callback<()>) -> impl IntoView {
    let toasts = use_toasts();
    let principal = RwSignal::new(String::new());
    let instalment = RwSignal::new(String::new());
    let granted = RwSignal::new(fmt::uae_today());
    let first = RwSignal::new(current_period());
    let note = RwSignal::new(String::new());
    let error = RwSignal::new(None::<ApiError>);
    let busy = RwSignal::new(false);
    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let request = api::NewAdvance {
            first_period: first.get_untracked(),
            granted_on: granted.get_untracked(),
            instalment: fmt::typed_amount(&instalment.get_untracked()),
            note: Some(note.get_untracked().trim().to_owned()).filter(|s| !s.is_empty()),
            principal: fmt::typed_amount(&principal.get_untracked()),
        };
        let id = id.clone();
        if busy.get_untracked() {
            return;
        }
        busy.set(true);
        error.set(None);
        leptos::task::spawn_local(async move {
            match api::post_employees_advances(&id, &request).await {
                Ok(_) => {
                    open.set(false);
                    toasts.ok(t!("Advance saved", "حُفظت السلفة"));
                    reload.try_run(());
                }
                Err(e) => error.set(Some(e)),
            }
            busy.set(false);
        });
    };
    view! {
        <form class="space-y-4" on:submit=submit>
            <div class="grid gap-3 sm:grid-cols-2">
                <label class="block">
                    <span class="label">{t!("Advance (AED)", "السلفة (درهم)")}</span>
                    <input class="field num" required inputmode="decimal" dir="ltr" data-testid="advance-amount" prop:value=move || principal.get() on:input=move |ev| principal.set(event_target_value(&ev))/>
                </label>
                <label class="block">
                    <span class="label">{t!("Paid back each month (AED)", "القسط الشهري (درهم)")}</span>
                    <input class="field num" required inputmode="decimal" dir="ltr" data-testid="advance-instalment" prop:value=move || instalment.get() on:input=move |ev| instalment.set(event_target_value(&ev))/>
                </label>
                <label class="block">
                    <span class="label">{t!("Given on", "تاريخ المنح")}</span>
                    <input class="field" type="date" required prop:value=move || granted.get() on:input=move |ev| granted.set(event_target_value(&ev))/>
                </label>
                <label class="block">
                    <span class="label">{t!("First month of repayment", "أول شهر للسداد")}</span>
                    <input class="field" type="month" required prop:value=move || first.get() on:input=move |ev| first.set(event_target_value(&ev))/>
                </label>
            </div>
            <p class="note small">{t!("Repayments are capped each month so the employee keeps enough of the wage; the rest is carried to the next month.", "تُحدد الأقساط بسقف شهري ليبقى للموظف ما يكفي من الأجر، ويُرحل الباقي إلى الشهر التالي.")}</p>
            <label class="block">
                <span class="label">{t!("Note", "ملاحظة")}</span>
                <input class="field" maxlength="200" prop:value=move || note.get() on:input=move |ev| note.set(event_target_value(&ev))/>
            </label>
            <FormError error=error/>
            <div class="foot">
                <button type="button" class="btn btn-ghost" on:click=move |_| open.set(false)>{t!("Cancel", "إلغاء")}</button>
                <button type="submit" class="btn btn-primary" disabled=move || busy.get() data-testid="advance-submit">{t!("Save", "احفظ")}</button>
            </div>
        </form>
    }
}

#[component]
fn LeaveTab(p: api::EmployeeDetail, hr: bool) -> impl IntoView {
    let explain = RwSignal::new(None::<api::Explain>);
    let entering = RwSignal::new(false);
    let who = RwSignal::new(Some((p.id.clone(), i18n::text(&p.name))));
    let id = StoredValue::new(p.id);
    let balance: Loaded<api::Balance> = Loaded::new(move || {
        let id = id.get_value();
        async move { api::get_employees_leave_balance(&id, &api::GetEmployeesLeaveBalanceQuery { as_of: None }).await }
    });
    let requests: Loaded<Vec<api::LeaveRow>> = Loaded::new(move || {
        let id = id.get_value();
        let (from, to) = super::portal::own_leave_range(&fmt::uae_today());
        let query = api::GetLeaveQuery { employee: Some(id), from: Some(from), to: Some(to), status: None };
        async move { api::get_leave(&query).await }
    });
    view! {
        <div class="grid items-start gap-[18px] lg:grid-cols-[1fr_1.4fr]">
            {move || match balance.get() {
                None => view! { <Skeleton rows=4/> }.into_any(),
                Some(Err(e)) => view! { <ErrorPanel error=e retry=Callback::new(move |_| balance.refetch())/> }.into_any(),
                Some(Ok(b)) => view! { <BalanceCard b=b explain=explain/> }.into_any(),
            }}
            {move || match requests.get() {
                None => view! { <Skeleton rows=4/> }.into_any(),
                Some(Err(e)) => view! { <ErrorPanel error=e retry=Callback::new(move |_| requests.refetch())/> }.into_any(),
                Some(Ok(rows)) => view! { <RequestList rows=rows enter=hr.then_some(entering)/> }.into_any(),
            }}
        </div>
        {hr.then(|| view! {
            <EnterLeave open=entering who=who saved=Callback::new(move |()| {
                balance.refetch();
                requests.refetch();
            })/>
        })}
        <ExplainDrawer root=explain/>
    }
}

/// Leave days left, with the annual balance explained.
#[component]
pub fn BalanceCard(b: api::Balance, explain: RwSignal<Option<api::Explain>>) -> impl IntoView {
    let text = measured(&b.annual_balance, Counted::Day);
    let fact = |label: &'static str, v: String| view! { <div><dd class="num">{v}</dd><dt>{label}</dt></div> };
    view! {
        <section class="sheet box" data-testid="leave-balance">
            <h2>{t!("Annual leave left", "الإجازة السنوية المتبقية")}</h2>
            <p class="amount mb-4 mt-3 [--as:2.125rem]"><Explained explain=b.annual_explain.clone() open=explain text=text/></p>
            <p class="small muted">{format!("{} {} · {}", t!("On", "في"), day(&b.as_of), counting(api::LeaveKind::Annual))}</p>
            <dl class="facts across mt-4">
                {fact(t!("Earned", "المستحق"), fmt::number(&b.annual_accrued))}
                {fact(t!("Taken", "المأخوذ"), fmt::number(&b.annual_taken))}
                {fact(t!("Asked for", "المطلوب"), fmt::number(&b.annual_pending))}
            </dl>
            <div class="dotted-top mt-5 pt-4">
                <h3 class="font-semibold">{t!("Sick leave in this year of service", "الإجازة المرضية في سنة الخدمة هذه")}</h3>
                <p class="muted mt-1">
                    {format!(
                        "{} {} · {} {} · {} {} · {} {}",
                        b.sick_used, t!("used", "مستخدمة"),
                        b.sick_full_pay_left, t!("on full pay left", "براتب كامل متبقية"),
                        b.sick_half_pay_left, t!("on half pay", "بنصف راتب"),
                        b.sick_unpaid_left, t!("unpaid", "بدون راتب")
                    )}
                </p>
            </div>
            {(!b.entitlements.is_empty()).then(|| view! {
                <div class="dotted-top mt-4 pt-4">
                    <h3 class="font-semibold">{t!("Other leave", "إجازات أخرى")}</h3>
                    <dl class="rows pairs mt-1">
                        {b.entitlements.iter().map(|e| view! {
                            <div><dt>{i18n::text(&e.name)}</dt><dd>{format!("{} {}", e.days, i18n::text(&e.per))}</dd></div>
                        }).collect_view()}
                    </dl>
                </div>
            })}
        </section>
    }
}

#[component]
pub fn RequestList(rows: Vec<api::LeaveRow>, enter: Option<RwSignal<bool>>) -> impl IntoView {
    view! {
        <section class="sheet box">
            <div class="flex items-center justify-between gap-3">
                <h2>{t!("Requests", "الطلبات")}</h2>
                {enter.map(|open| view! {
                    <button class="btn btn-ghost btn-sm" data-testid="enter-leave" on:click=move |_| open.set(true)>
                        <Icon name="plus" class="h-4 w-4"/>
                        {t!("Enter leave", "أدخل إجازة")}
                    </button>
                })}
            </div>
            {if rows.is_empty() {
                view! { <p class="muted mt-3">{t!("No leave requests.", "لا توجد طلبات إجازة.")}</p> }.into_any()
            } else {
                view! {
                    <ul class="rows mt-2">
                        {rows.into_iter().rev().map(|r| view! {
                            <li class="flex flex-wrap items-center gap-3" data-testid="leave-row">
                                <div class="min-w-0 flex-1">
                                    <p class="font-semibold">{leave_kind(r.kind)}</p>
                                    <p class="small muted">{format!("{} – {} · {}", day(&r.start_date), day(&r.end_date), counted_i(r.days, Counted::Day))}</p>
                                    {(!r.reason.is_empty()).then(|| view! { <p class="small mt-0.5 break-words">{r.reason.clone()}</p> })}
                                </div>
                                <StateChip state=r.status.clone()/>
                                {r.can_decide.then(|| view! {
                                    <a class="link small" href=i18n::href("/leave?tab=requests")>{t!("Decide", "اتخذ القرار")}</a>
                                })}
                            </li>
                        }).collect_view()}
                    </ul>
                }.into_any()
            }}
        </section>
    }
}

#[component]
fn PayslipList(p: api::EmployeeDetail) -> impl IntoView {
    let mut slips = p.payslips.clone();
    slips.sort_by(|a, b| b.period.cmp(&a.period));
    if slips.is_empty() {
        return view! { <div class="sheet pad"><Empty title=t!("No payslips yet", "لا توجد قسائم بعد") icon="file"/></div> }.into_any();
    }
    view! {
        <section class="sheet pad">
            <h2>{t!("Payslips", "القسائم")}</h2>
            <ul class="rows mt-2">
                {slips.into_iter().map(|s| view! {
                    <li class="!p-0">
                        <a class="month-row month-row-plain" href=i18n::href(&format!("/payslips/{}", s.id)) data-testid="employee-payslip">
                            <span class="min-w-0 font-semibold">{period(&s.period)}</span>
                            <StatusChip status=s.status/>
                            <span class="text-end"><Money raw=s.net.clone() class="font-semibold"/></span>
                            <Icon name="next" class="flip h-4 w-4 text-ink-3"/>
                        </a>
                    </li>
                }).collect_view()}
            </ul>
        </section>
    }
    .into_any()
}

/// Salary certificate and salary transfer letter, made as PDFs by the API. `made` runs after each new one.
#[component]
pub fn Letters(id: String, hr: bool, #[prop(optional)] made: Option<Callback<()>>) -> impl IntoView {
    let toasts = use_toasts();
    let busy = RwSignal::new(None::<api::Kind>);
    let id = StoredValue::new(id);
    let make = move |kind: api::Kind| {
        if busy.get_untracked().is_some() {
            return;
        }
        busy.set(Some(kind));
        let request = api::DocumentRequest {
            employee_id: Some(id.get_value()).filter(|s| !s.is_empty()),
            kind,
            lang: Some(lang().api()),
            payslip_id: None,
        };
        leptos::task::spawn_local(async move {
            match make_document(request).await {
                Ok(name) => {
                    toasts.ok(format!("{} {name}", t!("Saved", "تم الحفظ")));
                    if let Some(made) = made {
                        made.try_run(());
                    }
                }
                Err(e) => toasts.error(&e),
            }
            busy.set(None);
        });
    };
    let letters = [
        (
            api::Kind::SalaryCertificate,
            t!(
                "For a visa, a landlord or an embassy: confirms the job and the monthly salary.",
                "للتأشيرة أو المؤجر أو السفارة: تؤكد الوظيفة والراتب الشهري."
            ),
        ),
        (
            api::Kind::SalaryTransferLetter,
            t!(
                "For a bank loan or card: the employer confirms the salary is paid into this account.",
                "لقرض أو بطاقة بنكية: يؤكد صاحب العمل تحويل الراتب إلى هذا الحساب."
            ),
        ),
    ];
    view! {
        <div class="sheet letters">
            {letters.into_iter().map(|(kind, body)| view! {
                <div class="box flex flex-col">
                    <Icon name="file" class="h-6 w-6 text-brand"/>
                    <h2 class="mt-3">{super::kind_label(kind)}</h2>
                    <p class="muted mt-1 flex-1">{body}</p>
                    <button
                        class="btn btn-primary mt-4 self-start"
                        data-testid=format!("letter-{}", kind.as_str())
                        disabled=move || busy.get().is_some()
                        on:click=move |_| make(kind)
                    >
                        {move || if busy.get() == Some(kind) {
                            view! { <Spinner/> }.into_any()
                        } else {
                            view! { <Icon name="download" class="h-4 w-4"/> }.into_any()
                        }}
                        {t!("Make the PDF", "أنشئ ملف PDF")}
                    </button>
                </div>
            }).collect_view()}
            {(!hr).then(|| view! { <p class="small muted letters-note">{t!("Letters are made in the language of the page.", "تُنشأ الخطابات بلغة الصفحة.")}</p> })}
        </div>
    }
}

#[component]
fn Exit(p: api::EmployeeDetail, reload: Callback<()>) -> impl IntoView {
    let toasts = use_toasts();
    let last_day = RwSignal::new(p.last_day.clone().unwrap_or_else(fmt::uae_today));
    let reason = RwSignal::new(p.exit_reason.clone().unwrap_or_default());
    let error = RwSignal::new(None::<ApiError>);
    let busy = RwSignal::new(false);
    let id = StoredValue::new(p.id.clone());
    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let request =
            api::NewExit { last_day: last_day.get_untracked(), reason: reason.get_untracked().trim().to_owned() };
        let id = id.get_value();
        if busy.get_untracked() {
            return;
        }
        busy.set(true);
        error.set(None);
        leptos::task::spawn_local(async move {
            match api::post_employees_exit(&id, &request).await {
                Ok(()) => {
                    toasts.ok(t!(
                        "Last day saved; the final settlement goes into that month's run.",
                        "حُفظ آخر يوم؛ وتدخل التسوية النهائية في مسير ذلك الشهر."
                    ));
                    // The buttons stay off until the page that comes now replaces them.
                    reload.try_run(());
                }
                Err(e) => {
                    error.try_set(Some(e));
                    busy.try_set(false);
                }
            }
        });
    };
    let asking = Asking::new();
    let leaving = p.last_day.clone().map(|d| {
        let (person, about) = (p.id.clone(), format!("{} · {} {}", i18n::text(&p.name), t!("Last day", "آخر يوم"), day(&d)));
        move || {
            let person = person.clone();
            Question::new(
                t!("Take back the last day?", "إلغاء آخر يوم عمل؟"),
                about.clone(),
                t!(
                    "The employee stays and is paid as before. If a locked month has paid the final settlement already, the next run takes it back.",
                    "يبقى الموظف ويُدفع راتبه كالسابق. وإذا دفع شهر مقفل التسوية النهائية بالفعل، يستردها المسير التالي."
                ),
                (t!("The employee stays", "الموظف باقٍ"), t!("The last day is taken back", "أُلغي آخر يوم عمل")),
                move || {
                    let person = person.clone();
                    async move { api::delete_employees_exit(&person).await }.boxed_local()
                },
            )
        }
    });
    let eos = i18n::href(&format!("/eos?employee={}", p.id));
    view! {
        <div class="two-one items-start">
            <form class="sheet box space-y-4" on:submit=submit>
                <h2>{t!("Last working day", "آخر يوم عمل")}</h2>
                <p class="muted !mt-1 max-w-2xl">{t!("The month of the last day pays the final settlement: salary to that day, leave not taken, and the end-of-service gratuity.", "يدفع شهر آخر يوم التسوية النهائية: الراتب حتى ذلك اليوم، والإجازة غير المستخدمة، ومكافأة نهاية الخدمة.")}</p>
                <label class="block">
                    <span class="label">{t!("Last day", "آخر يوم")}</span>
                    <input class="field" type="date" required prop:value=move || last_day.get() on:input=move |ev| last_day.set(event_target_value(&ev))/>
                </label>
                <label class="block">
                    <span class="label">{t!("Reason", "السبب")}</span>
                    <input class="field" required minlength="3" maxlength="200" data-testid="exit-reason" prop:value=move || reason.get() on:input=move |ev| reason.set(event_target_value(&ev))/>
                </label>
                <FormError error=error/>
                <div class="flex flex-wrap gap-2">
                    <button type="submit" class="btn btn-primary" disabled=move || busy.get() || asking.waiting() data-testid="exit-submit">{t!("Save the last day", "احفظ آخر يوم")}</button>
                    {leaving.map(|question| view! {
                        <button type="button" class="btn btn-ghost" disabled=move || busy.get() || asking.waiting() data-testid="exit-undo" on:click=move |_| asking.ask(question())>
                            <Icon name="undo" class="h-4 w-4"/>
                            {t!("The employee stays", "الموظف باقٍ")}
                        </button>
                    })}
                </div>
            </form>
            <div class="sheet box">
                <h2>{t!("What it will cost", "كم ستكون التكلفة")}</h2>
                <p class="muted mt-1">{t!("Try last days before you decide: the end-of-service calculator shows the gratuity and the settlement, explained.", "جرّب أيامًا أخيرة مختلفة قبل أن تقرر: تعرض حاسبة نهاية الخدمة المكافأة والتسوية مع الشرح.")}</p>
                <a class="btn btn-ghost mt-4" href=eos>
                    <Icon name="hourglass" class="h-4 w-4"/>
                    {t!("Open the calculator", "افتح الحاسبة")}
                </a>
            </div>
        </div>
        <Ask asking=asking reload=reload testid="exit-undo-dialog"/>
    }
}

/// The four parts of a contract, as the ribbon shows them.
fn contract_parts(c: &api::ContractView) -> Vec<(Part, String)> {
    vec![
        (Part::Basic, c.basic.clone()),
        (Part::Housing, c.housing.clone()),
        (Part::Transport, c.transport.clone()),
        (Part::Other, c.other.clone()),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bank_accounts_are_masked() {
        assert_eq!(mask("AE07 0331 2345 6789 0123 456"), "AE07•••• 3456");
        assert_eq!(mask("AE07"), "AE07");
        // Whatever is on file, it never stops the page.
        assert_eq!(mask("•••••••••3456"), "•••••••••3456");
        assert_eq!(mask(""), "");
    }

    #[test]
    fn an_input_says_how_long_it_goes_on() {
        let input = |kind: &str| api::InputRow {
            amount: "500.00".into(),
            category: None,
            date: "2026-12-01".into(),
            from: None,
            id: "i1".into(),
            instalment: None,
            kind: kind.into(),
            label: api::Text { en: "Site bonus".into(), ar: "مكافأة موقع".into() },
            note: String::new(),
            recurring: false,
            until: None,
        };
        let bonus = api::InputRow { category: Some("bonus".into()), ..input("item") };
        assert_eq!(input_detail(&bonus), "Bonus");
        let monthly = api::InputRow { recurring: true, ..bonus };
        assert_eq!(input_detail(&monthly), "Bonus · every month");
        let ends = api::InputRow { until: Some("2027-03".into()), ..monthly };
        assert_eq!(input_detail(&ends), "Bonus · every month until March 2027");
        let advance = api::InputRow {
            from: Some("2026-12".into()),
            instalment: Some("500.00".into()),
            note: " School fees ".into(),
            ..input("advance")
        };
        assert_eq!(input_detail(&advance), "AED 500.00 a month from December 2026 · School fees");
        assert_eq!(input_detail(&input("time")), "");
    }

    #[test]
    fn an_item_that_ended_with_a_paid_month_has_nothing_to_remove() {
        let slip = |period: &str, status| api::PayslipLink {
            id: period.into(),
            net: "1.00".into(),
            period: period.into(),
            status,
        };
        let slips = [
            slip("2026-12", api::Status::Calculated),
            slip("2026-11", api::Status::Approved),
            slip("2026-10", api::Status::Locked),
        ];
        assert_eq!(settled_until(&slips), Some("2026-11"));
        assert_eq!(settled_until(&slips[..1]), None);
        let item = |recurring: bool, until: Option<&str>| api::InputRow {
            amount: "500.00".into(),
            category: Some("allowance".into()),
            date: "2026-09-01".into(),
            from: None,
            id: "i1".into(),
            instalment: None,
            kind: "item".into(),
            label: api::Text { en: "Site allowance".into(), ar: "بدل موقع".into() },
            note: String::new(),
            recurring,
            until: until.map(Into::into),
        };
        let settled = Some("2026-11");
        assert!(removable(&item(true, None), settled), "goes on in the open month");
        assert!(removable(&item(true, Some("2026-12")), settled));
        assert!(!removable(&item(true, Some("2026-11")), settled), "ended with the last paid month");
        assert!(removable(&item(true, Some("2026-11")), None), "nothing paid yet");
        assert!(removable(&item(false, None), settled), "the API says whether a month has paid it");
    }

    #[test]
    fn a_raise_that_starts_later_is_not_the_pay_of_today() {
        let version = |version: i32, from: &str, to: Option<&str>, basic: &str| api::ContractView {
            air_ticket_annual: "0.00".into(),
            basic: basic.into(),
            effective_from: from.into(),
            effective_to: to.map(Into::into),
            gross: basic.into(),
            housing: "0.00".into(),
            id: format!("c{version}"),
            note: String::new(),
            other: "0.00".into(),
            rest_days: vec![5, 6],
            transport: "0.00".into(),
            version,
        };
        let all = [
            version(1, "2024-01-01", Some("2025-12-31"), "8000.00"),
            version(2, "2026-01-01", Some("2026-12-31"), "9000.00"),
            version(3, "2027-01-01", None, "9900.00"),
        ];
        let basic = |day: &str| in_force(&all, day).map(|c| c.basic.as_str());
        assert_eq!(basic("2026-12-31"), Some("9000.00"));
        assert_eq!(basic("2027-01-01"), Some("9900.00"));
        assert_eq!(basic("2025-06-01"), Some("8000.00"));
        assert_eq!(basic("2023-12-31"), Some("8000.00"), "joins later: the first contract");
        assert_eq!(in_force(&[], "2026-12-31"), None);
    }
}
