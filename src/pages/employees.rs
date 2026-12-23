//! Employees: search and filter, this month's gross, and (HR) a new employee with their first contract and bank.

use super::{Loaded, query};
use crate::api::{self, ApiError};
use crate::app::{NotAllowed, allowed};
use crate::format as fmt;
use crate::i18n;
use crate::plural::{Counted, counted};
use crate::session::{Area, use_session};
use crate::t;
use crate::ui::ribbon::{self, Key, Part, PayRibbon};
use crate::ui::{
    Empty, ErrorPanel, Face, FormError, Icon, Modal, Money, PageHeader, SkeletonRows, day, on_open, use_toasts,
};
use leptos::prelude::*;
use leptos_router::NavigateOptions;
use leptos_router::hooks::use_navigate;

#[component]
pub fn Employees() -> impl IntoView {
    if !allowed(Area::Employees) {
        return view! { <NotAllowed/> }.into_any();
    }
    let session = use_session();
    let hr = session.is(api::Role::Hr);
    // The filters stand in the address too: whoever comes back from a person finds the same list again.
    let asked = |name| RwSignal::new(query(name).get_untracked());
    let q = asked("q");
    let typed = RwSignal::new(q.get_untracked());
    let department = asked("department");
    let branch = asked("branch");
    let status = asked("status");
    if !["leaving", "left", "all"].contains(&status.get_untracked().as_str()) {
        status.set("active".to_owned());
    }
    let navigate = use_navigate();
    Effect::new(move |before: Option<String>| {
        let mut parts = Vec::new();
        for (name, value) in [("q", q.get()), ("department", department.get()), ("branch", branch.get())] {
            if !value.trim().is_empty() {
                parts.push(format!("{name}={}", api::encode(value.trim())));
            }
        }
        if status.get() != "active" {
            parts.push(format!("status={}", status.get()));
        }
        let query = parts.join("&");
        if before.is_some_and(|b| b != query) {
            let path = i18n::href(if query.is_empty() { "/employees" } else { "/employees?" });
            navigate(&format!("{path}{query}"), NavigateOptions { replace: true, scroll: false, ..Default::default() });
        }
        query
    });
    let adding = RwSignal::new(false);
    let org: Loaded<api::Organisation> = Loaded::new(api::get_organisation);
    let list: Loaded<Vec<api::EmployeeRow>> = Loaded::new(move || {
        let query = api::GetEmployeesQuery {
            q: Some(q.get()).filter(|s| !s.trim().is_empty()),
            branch: Some(branch.get()).filter(|s| !s.is_empty()),
            department: Some(department.get()).filter(|s| !s.is_empty()),
            status: Some(status.get()),
        };
        async move { api::get_employees(&query).await }
    });
    // Search after a short pause in typing, not on every key.
    let pending = StoredValue::new(0u32);
    let on_type = move |ev: leptos::ev::Event| {
        let value = event_target_value(&ev);
        typed.set(value.clone());
        let ticket = pending.get_value().wrapping_add(1);
        pending.set_value(ticket);
        leptos::task::spawn_local(async move {
            gloo_timers::future::TimeoutFuture::new(300).await;
            if pending.try_get_value() == Some(ticket) {
                q.set(value);
            }
        });
    };

    view! {
        <section class="sheet pad">
        <PageHeader
            title=t!("Employees", "الموظفون").to_owned()
            subtitle=t!("Contracts, bank accounts, pay inputs and leave of everyone on the payroll.", "العقود والحسابات البنكية ومدخلات الرواتب والإجازات لكل من في كشف الرواتب.").to_owned()
        >
            {hr.then(|| view! {
                <button class="btn btn-primary" data-testid="new-employee" disabled=move || !matches!(org.get(), Some(Ok(_))) on:click=move |_| adding.set(true)>
                    <Icon name="plus" class="h-4 w-4"/>
                    {t!("Add an employee", "أضف موظفًا")}
                </button>
            })}
        </PageHeader>
        <div class="mt-5 grid grid-cols-[1fr_1fr_1.35fr] gap-x-2 gap-y-3 sm:grid-cols-2 sm:gap-3 lg:grid-cols-[2fr_1fr_1fr_1fr]">
            <label class="col-span-full block sm:col-span-1">
                <span class="label">{t!("Search", "بحث")}</span>
                <span class="relative block">
                    <Icon name="search" class="pointer-events-none absolute start-3 top-1/2 h-4 w-4 -translate-y-1/2 text-ink-3"/>
                    <input
                        id="employee-search"
                        class="field !ps-9"
                        type="search"
                        placeholder=t!("Name, number or job title", "الاسم أو الرقم أو المسمى")
                        data-testid="employee-search"
                        prop:value=move || typed.get()
                        on:input=on_type
                    />
                </span>
            </label>
            {move || {
                let choices = org.get().and_then(Result::ok);
                let departments = choices.as_ref().map(|o| o.departments.clone()).unwrap_or_default();
                let branches = choices.as_ref().map(|o| o.branches.clone()).unwrap_or_default();
                view! {
                    <label class="block">
                        <span class="label">{t!("Department", "القسم")}</span>
                        <select class="field" data-testid="filter-department" on:change=move |ev| department.set(event_target_value(&ev))>
                            <option value="">{t!("All", "الكل")}</option>
                            {departments.into_iter().map(|c| {
                                let selected = department.get_untracked() == c.id;
                                view! { <option value=c.id.clone() selected=selected>{i18n::text(&c.name)}</option> }
                            }).collect_view()}
                        </select>
                    </label>
                    <label class="block">
                        <span class="label">{t!("Branch", "الفرع")}</span>
                        <select class="field" data-testid="filter-branch" on:change=move |ev| branch.set(event_target_value(&ev))>
                            <option value="">{t!("All", "الكل")}</option>
                            {branches.into_iter().map(|c| {
                                let selected = branch.get_untracked() == c.id;
                                view! { <option value=c.id.clone() selected=selected>{i18n::text(&c.name)}</option> }
                            }).collect_view()}
                        </select>
                    </label>
                }
            }}
            <label class="block">
                <span class="label">{t!("Status", "الحالة")}</span>
                <select class="field" data-testid="filter-status" on:change=move |ev| status.set(event_target_value(&ev))>
                    <option value="active" selected=status.get_untracked() == "active">{t!("Employed", "على رأس العمل")}</option>
                    <option value="leaving" selected=status.get_untracked() == "leaving">{t!("Leaving", "مغادر قريبًا")}</option>
                    <option value="left" selected=status.get_untracked() == "left">{t!("Left", "غادر")}</option>
                    <option value="all" selected=status.get_untracked() == "all">{t!("Everyone", "الجميع")}</option>
                </select>
            </label>
        </div>
        {move || match list.get() {
            None => view! { <div class="mt-3"><SkeletonRows rows=9/></div> }.into_any(),
            Some(Err(e)) => view! { <div class="mt-5"><ErrorPanel error=e retry=Callback::new(move |_| list.refetch())/></div> }.into_any(),
            Some(Ok(rows)) if rows.is_empty() => view! {
                <div class="mt-5"><Empty title=t!("Nobody matches", "لا يوجد تطابق") body=t!("Try another name, or clear the filters.", "جرّب اسمًا آخر أو امسح عوامل التصفية.") icon="search"/></div>
            }.into_any(),
            Some(Ok(rows)) => {
                let count = rows.len();
                // The bars compare the people of this list with each other.
                let longest = rows.iter().filter_map(|r| r.monthly_gross.parse::<f64>().ok()).fold(0.0, f64::max);
                view! {
                    <div class="only-wide mt-4 flex items-baseline justify-between gap-6">
                        <p class="small muted">{counted(count, Counted::Person)}</p>
                        <Key parts=vec![Part::Basic, Part::Housing, Part::Transport, Part::Other]/>
                    </div>
                    <table class="table mt-1">
                        <thead>
                            <tr>
                                <th>{t!("Employee", "الموظف")}</th>
                                <th class="no-phone">{t!("Department", "القسم")}</th>
                                <th class="only-wide">{t!("Branch", "الفرع")}</th>
                                <th class="only-wide">{t!("Joined", "تاريخ الالتحاق")}</th>
                                <th class="only-wide">{t!("Made of", "يتكون من")}</th>
                                <th class="end">{t!("Monthly gross", "الإجمالي الشهري")}</th>
                            </tr>
                        </thead>
                        <tbody>
                            {rows.into_iter().map(|r| {
                                let href = i18n::href(&format!("/employees/{}", r.id));
                                view! {
                                    <tr data-testid="employee-row">
                                        <td>
                                            <span class="flex flex-wrap items-center gap-x-3 gap-y-1">
                                                <a class="reach person group" href=href>
                                                    <Face name=i18n::text(&r.name)/>
                                                    <span>
                                                        <b class="break-words group-hover:text-brand group-hover:underline" data-testid="employee-name">{i18n::text(&r.name)}</b>
                                                        <small><span class="code">{r.employee_no.clone()}</span>{format!(" · {}", i18n::text(&r.job_title))}</small>
                                                    </span>
                                                </a>
                                                {r.uae_national.then(|| view! { <span class="chip chip-brand max-md:ms-[46px]">{t!("UAE national", "مواطن")}</span> })}
                                                {r.last_day.as_ref().map(|d| view! { <span class="chip chip-warn max-md:ms-[46px]">{format!("{} {}", t!("Last day", "آخر يوم"), day(d))}</span> })}
                                            </span>
                                        </td>
                                        <td class="muted no-phone">{i18n::text(&r.department)}</td>
                                        <td class="muted only-wide">{i18n::text(&r.branch)}</td>
                                        <td class="num muted only-wide">{day(&r.join_date)}</td>
                                        <td class="only-wide w-[17rem]">
                                            <span class="block" style=format!("width:{:.1}%", ribbon::share(&r.monthly_gross, longest))>
                                                <PayRibbon parts=ribbon::of_contract(&r) height=12/>
                                            </span>
                                        </td>
                                        <td class="end font-semibold"><Money raw=r.monthly_gross.clone()/></td>
                                    </tr>
                                }
                            }).collect_view()}
                        </tbody>
                    </table>
                    <p class="small muted mt-4 min-[1100px]:hidden">{counted(count, Counted::Person)}</p>
                }.into_any()
            }
        }}
        </section>
        {move || org.get().map(|o| match o {
            Ok(o) => view! { <NewEmployee open=adding org=o/> }.into_any(),
            // Without departments and branches there is nobody to add and nothing to filter by.
            Err(e) => view! { <ErrorPanel error=e retry=Callback::new(move |_| org.refetch())/> }.into_any(),
        })}
    }
    .into_any()
}

/// The fields of a new employee, kept as text until sent.
#[derive(Clone, Default)]
struct Draft {
    name: String,
    name_ar: String,
    email: String,
    phone: String,
    nationality: String,
    gender: String,
    birth_date: String,
    person_id: String,
    labour_card_no: String,
    emirates_id: String,
    job_title: String,
    job_title_ar: String,
    department_id: String,
    branch_id: String,
    manager_id: String,
    pension_scheme: String,
    join_date: String,
    basic: String,
    housing: String,
    transport: String,
    other: String,
    bank_name: String,
    iban: String,
    routing_code: String,
}

impl Draft {
    fn request(&self) -> api::NewEmployee {
        let opt = |s: &str| Some(s.trim().to_owned()).filter(|s| !s.is_empty());
        let money = |s: &str| fmt::typed_amount(s);
        api::NewEmployee {
            bank: api::NewBank {
                bank_name: self.bank_name.trim().to_owned(),
                iban: self.iban.replace(' ', "").to_uppercase(),
                routing_code: self.routing_code.trim().to_owned(),
            },
            birth_date: self.birth_date.clone(),
            branch_id: self.branch_id.clone(),
            contract: api::NewContract {
                air_ticket_annual: None,
                basic: money(&self.basic),
                effective_from: self.join_date.clone(),
                housing: opt(&money(&self.housing)),
                note: None,
                other: opt(&money(&self.other)),
                rest_days: None,
                transport: opt(&money(&self.transport)),
            },
            department_id: self.department_id.clone(),
            email: self.email.trim().to_owned(),
            emirates_id: self.emirates_id.trim().to_owned(),
            gender: self.gender.clone(),
            job_title: self.job_title.trim().to_owned(),
            job_title_ar: self.job_title_ar.trim().to_owned(),
            join_date: self.join_date.clone(),
            labour_card_no: self.labour_card_no.trim().to_owned(),
            manager_id: opt(&self.manager_id),
            name: self.name.trim().to_owned(),
            name_ar: self.name_ar.trim().to_owned(),
            nationality: self.nationality.trim().to_uppercase(),
            pension_scheme: opt(&self.pension_scheme),
            person_id: self.person_id.trim().to_owned(),
            phone: self.phone.trim().to_owned(),
        }
    }
}

#[component]
fn NewEmployee(open: RwSignal<bool>, org: api::Organisation) -> impl IntoView {
    let draft = RwSignal::new(Draft { gender: "female".into(), nationality: "IN".into(), ..Draft::default() });
    let error = RwSignal::new(None::<ApiError>);
    let busy = RwSignal::new(false);
    let toasts = use_toasts();
    let navigate = StoredValue::new_local(use_navigate());
    let org = StoredValue::new(org);
    on_open(open, move || error.set(None));

    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let request = draft.with_untracked(Draft::request);
        if busy.get_untracked() {
            return;
        }
        busy.set(true);
        error.set(None);
        leptos::task::spawn_local(async move {
            match api::post_employees(&request).await {
                Ok(created) => {
                    open.set(false);
                    toasts.ok(format!("{} {}", request.name, t!("is on the payroll", "أُضيف إلى كشف الرواتب")));
                    navigate
                        .try_with_value(|n| n(&i18n::href(&format!("/employees/{}", created.id)), Default::default()));
                }
                Err(e) => error.set(Some(e)),
            }
            busy.set(false);
        });
    };

    // One text field bound to one part of the draft. It has the name that the API gives it, so that a refusal finds it.
    let field = move |name: &'static str,
                      label: &'static str,
                      kind: &'static str,
                      get: fn(&Draft) -> String,
                      set: fn(&mut Draft, String),
                      extra: &'static str| {
        let required = extra != "optional";
        let dir = if extra == "ltr" { "ltr" } else { "auto" };
        view! {
            <label class="block">
                <span class="label">{label}</span>
                <input
                    class="field"
                    type=kind
                    required=required
                    dir=dir
                    name=name
                    prop:value=move || draft.with(get)
                    on:input=move |ev| {
                        let v = event_target_value(&ev);
                        draft.update(|d| set(d, v));
                    }
                />
            </label>
        }
    };
    let choice = move |name: &'static str,
                       label: &'static str,
                       list: Vec<api::Choice>,
                       get: fn(&Draft) -> String,
                       set: fn(&mut Draft, String),
                       optional: bool| {
        let required = !optional;
        let none = if optional { t!("None", "لا يوجد") } else { t!("Choose…", "اختر…") };
        view! {
            <label class="block">
                <span class="label">{label}</span>
                <select class="field" name=name required=required on:change=move |ev| {
                    let v = event_target_value(&ev);
                    draft.update(|d| set(d, v));
                }>
                    <option value="">{none}</option>
                    // The draft outlives the dialog: opened again, it shows what will be sent.
                    {list.into_iter().map(|c| {
                        let selected = draft.with_untracked(get) == c.id;
                        view! { <option value=c.id.clone() selected=selected>{i18n::text(&c.name)}</option> }
                    }).collect_view()}
                </select>
            </label>
        }
    };

    view! {
        <Modal open=open title=t!("Add an employee", "أضف موظفًا") wide=true testid="new-employee-dialog">
            <form class="space-y-6" on:submit=submit>
                <fieldset class="grid gap-3 sm:grid-cols-2">
                    <legend class="legend-title">{t!("Person", "الشخص")}</legend>
                    {field("name", t!("Name in English", "الاسم بالإنجليزية"), "text", |d| d.name.clone(), |d, v| d.name = v, "")}
                    {field("name_ar", t!("Name in Arabic", "الاسم بالعربية"), "text", |d| d.name_ar.clone(), |d, v| d.name_ar = v, "")}
                    {field("email", t!("Email", "البريد الإلكتروني"), "email", |d| d.email.clone(), |d, v| d.email = v, "ltr")}
                    {field("phone", t!("Mobile (+9715…)", "الجوال (+9715…)"), "tel", |d| d.phone.clone(), |d, v| d.phone = v, "ltr")}
                    {field("nationality", t!("Nationality (two letters)", "الجنسية (حرفان)"), "text", |d| d.nationality.clone(), |d, v| d.nationality = v, "ltr")}
                    <label class="block">
                        <span class="label">{t!("Gender", "الجنس")}</span>
                        <select class="field" on:change=move |ev| { let v = event_target_value(&ev); draft.update(|d| d.gender = v); }>
                            <option value="female" selected=draft.with_untracked(|d| d.gender == "female")>{t!("Female", "أنثى")}</option>
                            <option value="male" selected=draft.with_untracked(|d| d.gender == "male")>{t!("Male", "ذكر")}</option>
                        </select>
                    </label>
                    {field("birth_date", t!("Birth date", "تاريخ الميلاد"), "date", |d| d.birth_date.clone(), |d, v| d.birth_date = v, "")}
                    {field("emirates_id", t!("Emirates ID (784-…)", "الهوية الإماراتية (784-…)"), "text", |d| d.emirates_id.clone(), |d, v| d.emirates_id = v, "ltr")}
                    {field("person_id", t!("MOHRE person id (14 digits)", "الرقم الشخصي لدى الوزارة (14 رقمًا)"), "text", |d| d.person_id.clone(), |d, v| d.person_id = v, "ltr")}
                    {field("labour_card_no", t!("Labour card number", "رقم بطاقة العمل"), "text", |d| d.labour_card_no.clone(), |d, v| d.labour_card_no = v, "ltr")}
                </fieldset>
                <fieldset class="grid gap-3 sm:grid-cols-2">
                    <legend class="legend-title">{t!("Job", "الوظيفة")}</legend>
                    {field("job_title", t!("Job title in English", "المسمى بالإنجليزية"), "text", |d| d.job_title.clone(), |d, v| d.job_title = v, "")}
                    {field("job_title_ar", t!("Job title in Arabic", "المسمى بالعربية"), "text", |d| d.job_title_ar.clone(), |d, v| d.job_title_ar = v, "")}
                    {choice("department_id", t!("Department", "القسم"), org.with_value(|o| o.departments.clone()), |d| d.department_id.clone(), |d, v| d.department_id = v, false)}
                    {choice("branch_id", t!("Branch", "الفرع"), org.with_value(|o| o.branches.clone()), |d| d.branch_id.clone(), |d, v| d.branch_id = v, false)}
                    {choice("manager_id", t!("Manager", "المدير"), org.with_value(|o| o.managers.clone()), |d| d.manager_id.clone(), |d, v| d.manager_id = v, true)}
                    {choice("pension_scheme", t!("Pension scheme (UAE nationals)", "نظام المعاشات (للمواطنين)"), org.with_value(|o| o.pension_schemes.clone()), |d| d.pension_scheme.clone(), |d, v| d.pension_scheme = v, true)}
                    {field("join_date", t!("Joins on", "تاريخ الالتحاق"), "date", |d| d.join_date.clone(), |d, v| d.join_date = v, "")}
                </fieldset>
                <fieldset class="grid gap-3 sm:grid-cols-4">
                    <legend class="legend-title">{t!("Monthly pay (AED)", "الراتب الشهري (درهم)")}</legend>
                    {field("basic", t!("Basic", "الأساسي"), "text", |d| d.basic.clone(), |d, v| d.basic = v, "ltr")}
                    {field("housing", t!("Housing", "السكن"), "text", |d| d.housing.clone(), |d, v| d.housing = v, "optional")}
                    {field("transport", t!("Transport", "المواصلات"), "text", |d| d.transport.clone(), |d, v| d.transport = v, "optional")}
                    {field("other", t!("Other", "أخرى"), "text", |d| d.other.clone(), |d, v| d.other = v, "optional")}
                </fieldset>
                <fieldset class="grid gap-3 sm:grid-cols-3">
                    <legend class="legend-title">{t!("Bank (for WPS)", "البنك (لحماية الأجور)")}</legend>
                    {field("bank_name", t!("Bank name", "اسم البنك"), "text", |d| d.bank_name.clone(), |d, v| d.bank_name = v, "")}
                    {field("iban", t!("IBAN (AE…)", "رقم الآيبان (AE…)"), "text", |d| d.iban.clone(), |d, v| d.iban = v, "ltr")}
                    {field("routing_code", t!("Routing code (9 digits)", "رمز التوجيه (9 أرقام)"), "text", |d| d.routing_code.clone(), |d, v| d.routing_code = v, "ltr")}
                </fieldset>
                <FormError error=error/>
                <div class="foot">
                    <button type="button" class="btn btn-ghost" on:click=move |_| open.set(false)>{t!("Cancel", "إلغاء")}</button>
                    <button type="submit" class="btn btn-primary" disabled=move || busy.get() data-testid="new-employee-submit">{t!("Add to the payroll", "أضف إلى كشف الرواتب")}</button>
                </div>
            </form>
        </Modal>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_employee_is_sent_clean() {
        let d = Draft {
            name: " Priya Raman ".into(),
            nationality: "in".into(),
            iban: "ae07 0331 2345 6789 0123 456".into(),
            housing: "".into(),
            transport: "500".into(),
            manager_id: "".into(),
            basic: "9,000.00".into(),
            join_date: "2026-12-14".into(),
            ..Draft::default()
        };
        let r = d.request();
        assert_eq!(r.name, "Priya Raman");
        assert_eq!(r.nationality, "IN");
        assert_eq!(r.bank.iban, "AE070331234567890123456");
        assert_eq!(r.contract.housing, None);
        assert_eq!(r.contract.transport.as_deref(), Some("500"));
        assert_eq!(r.contract.basic, "9000.00", "typed the way the app shows amounts");
        assert_eq!(r.contract.effective_from, "2026-12-14");
        assert_eq!(r.manager_id, None);
    }
}
