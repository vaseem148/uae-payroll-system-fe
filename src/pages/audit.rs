//! The audit log: every change and every look at a salary, newest first, each entry chained to the one before by a
//! hash, so a changed or removed entry shows.

use super::{Loaded, query};
use crate::api::{self, ApiError};
use crate::app::{NotAllowed, allowed};
use crate::format as fmt;
use crate::i18n;
use crate::session::Area;
use crate::t;
use crate::ui::{Empty, ErrorPanel, Icon, PageHeader, SkeletonRows, Stamp, when};
use leptos::prelude::*;

const PAGE: i64 = 50;

/// Groups of actions to filter by: the API matches the group and everything under it ("run" matches "run.approve").
const GROUPS: [&str; 14] = [
    "",
    "auth",
    "run",
    "salary.read",
    "employee",
    "bank",
    "contract",
    "item",
    "time",
    "advance",
    "leave",
    "holiday",
    "wps",
    "import",
];

fn group_label(g: &str) -> &'static str {
    match g {
        "auth" => t!("Sign-ins", "تسجيلات الدخول"),
        "run" => t!("Payroll runs", "مسيرات الرواتب"),
        "salary.read" => t!("Salary looked at", "الاطلاع على الرواتب"),
        "employee" => t!("Joining and leaving", "الالتحاق والمغادرة"),
        "bank" => t!("Bank accounts", "الحسابات البنكية"),
        "contract" => t!("Contracts", "العقود"),
        "item" => t!("Pay items", "بنود الراتب"),
        "time" => t!("Hours", "الساعات"),
        "advance" => t!("Advances", "السلف"),
        "leave" => t!("Leave", "الإجازات"),
        "holiday" => t!("Holidays", "العطل"),
        "wps" => t!("WPS files", "ملفات حماية الأجور"),
        "import" => t!("Imports", "الاستيراد"),
        _ => t!("Everything", "الكل"),
    }
}

/// The action in words.
pub fn action_label(action: &str) -> Option<&'static str> {
    Some(match action {
        "auth.login" => t!("Signed in", "سجّل الدخول"),
        "auth.demo" => t!("Signed in to the demo", "سجّل الدخول إلى العرض التجريبي"),
        "run.create" => t!("Opened a payroll month", "فتح شهر رواتب"),
        "run.calculate" => t!("Calculated the run", "احتسب المسير"),
        "run.submit" => t!("Sent the run for approval", "أرسل المسير للاعتماد"),
        "run.return" => t!("Sent the run back", "أعاد المسير"),
        "run.approve" => t!("Approved the run", "اعتمد المسير"),
        "run.reopen" => t!("Reopened the run", "أعاد فتح المسير"),
        "run.paid" => t!("Marked the run paid", "سجّل المسير مدفوعًا"),
        "run.lock" => t!("Locked the run", "أقفل المسير"),
        "issue.acknowledge" => t!("Explained a warning", "شرح تنبيهًا"),
        "salary.read" => t!("Looked at salaries", "اطلع على رواتب"),
        "employee.create" => t!("Added an employee", "أضاف موظفًا"),
        "employee.exit" => t!("Set a last working day", "حدد آخر يوم عمل"),
        "employee.stay" => t!("Took back a last working day", "ألغى آخر يوم عمل"),
        "bank.change" => t!("Changed a bank account", "غيّر حسابًا بنكيًا"),
        "company.set" => t!("Set up the company", "أعد بيانات الشركة"),
        "contract.add" => t!("Changed a contract", "عدّل عقدًا"),
        "item.add" => t!("Added a pay item", "أضاف بند راتب"),
        "item.remove" => t!("Removed a pay item", "حذف بند راتب"),
        "time.remove" => t!("Removed hours", "حذف ساعات"),
        "advance.remove" => t!("Removed an advance", "حذف سلفة"),
        "time.add" => t!("Added hours", "أضاف ساعات"),
        "advance.add" => t!("Gave an advance", "منح سلفة"),
        "leave.request" => t!("Asked for leave", "طلب إجازة"),
        "leave.approve" => t!("Approved leave", "اعتمد إجازة"),
        "leave.reject" => t!("Rejected leave", "رفض إجازة"),
        "leave.cancel" => t!("Cancelled leave", "ألغى إجازة"),
        "leave.withdraw" => t!("Withdrew approved leave", "سحب إجازة معتمدة"),
        "holiday.set" => t!("Set a public holiday", "حدد عطلة رسمية"),
        "holiday.remove" => t!("Removed a public holiday", "حذف عطلة رسمية"),
        "wps.generate" => t!("Made the WPS salary files", "أنشأ ملفات حماية الأجور"),
        "wps.download" => t!("Downloaded a WPS file", "نزّل ملف حماية الأجور"),
        "wps.confirm" => t!("Imported the bank's answer", "استورد رد البنك"),
        "wps.repay" => t!("Made files to pay again", "أنشأ ملفات لإعادة الدفع"),
        "import.queue" => t!("Sent a CSV file", "أرسل ملف CSV"),
        "import.apply" => t!("Applied a CSV file", "طبّق ملف CSV"),
        "import.reject" => t!("Refused a CSV file", "رفض ملف CSV"),
        "import.fail" => t!("A CSV file could not be read in", "تعذر استيراد ملف CSV"),
        "document.request" => t!("Asked for a letter", "طلب خطابًا"),
        "document.create" => t!("Made a document", "أنشأ مستندًا"),
        "user.add" => t!("Added a user account", "أضاف حساب مستخدم"),
        "demo.seed" => t!("Wrote the demo company", "كتب بيانات الشركة التجريبية"),
        "correction.close" => t!("Closed a correction", "أغلق تصحيحًا"),
        "audit.verify" => t!("Checked the audit chain", "تحقق من سلسلة التدقيق"),
        _ => return None,
    })
}

/// The roles of whoever acted, as the API writes them ("hr+employee" for an HR person who is also on the payroll).
pub fn role_label(roles: &str) -> String {
    roles
        .split('+')
        .map(|role| match role.trim() {
            "hr" => t!("HR", "الموارد البشرية"),
            "finance" => t!("Finance", "المالية"),
            "auditor" => t!("Auditor", "المدقق"),
            "employee" => t!("Employee", "موظف"),
            "system" => t!("System", "النظام"),
            "demo" => t!("Demo", "العرض التجريبي"),
            _ => t!("Other", "أخرى"),
        })
        .collect::<Vec<_>>()
        .join(" · ")
}

/// What an entry is about when it names no person.
pub fn entity_label(entity: &str) -> String {
    let label = match entity {
        "employee" => t!("Employee", "موظف"),
        "employees" => t!("Employee list", "قائمة الموظفين"),
        "run" => t!("Payroll run", "مسير الرواتب"),
        "payslip" => t!("Payslip", "قسيمة الراتب"),
        "user" => t!("User account", "حساب المستخدم"),
        "leave" => t!("Leave request", "طلب إجازة"),
        "holiday" => t!("Public holiday", "عطلة رسمية"),
        "wps_file" => t!("WPS file", "ملف حماية الأجور"),
        "import" => t!("Import", "استيراد"),
        "audit" => t!("Audit log", "سجل التدقيق"),
        "report" => t!("Report", "تقرير"),
        "correction" => t!("Correction", "تصحيح"),
        "document" => t!("Document", "مستند"),
        "contract" => t!("Contract", "عقد"),
        "register" => t!("Payroll register", "سجل الرواتب"),
        "provisions" => t!("Provisions", "المخصصات"),
        "eos" => t!("End of service", "نهاية الخدمة"),
        "company" => t!("Company", "الشركة"),
        _ => return entity.replace('_', " "),
    };
    label.to_owned()
}

#[derive(Clone, Debug, PartialEq)]
enum Load {
    Loading,
    Ready { more: bool },
    Failed(ApiError),
}

#[component]
pub fn Audit() -> impl IntoView {
    if !allowed(Area::Audit) {
        return view! { <NotAllowed/> }.into_any();
    }
    let subject = query("subject");
    let action = RwSignal::new(String::new());
    let rows = RwSignal::new(Vec::<api::AuditRow>::new());
    let state = RwSignal::new(Load::Loading);
    let generation = StoredValue::new(0u32);
    let load = move |reset: bool| {
        if reset {
            // Entries of another filter must not stay above the new ones, nor above an error.
            rows.set(Vec::new());
        }
        let before = rows.with_untracked(|r| r.last().map(|x| x.seq));
        let turn = generation.get_value().wrapping_add(u32::from(reset));
        generation.set_value(turn);
        state.set(Load::Loading);
        let q = api::GetAuditQuery {
            action: Some(action.get_untracked()).filter(|a| !a.is_empty()),
            subject: Some(subject.get_untracked()).filter(|s| !s.is_empty()),
            before,
            limit: Some(PAGE),
        };
        leptos::task::spawn_local(async move {
            let answer = api::get_audit(&q).await;
            if generation.try_get_value() != Some(turn) {
                return;
            }
            match answer {
                Ok(list) => {
                    let more = i64::try_from(list.len()).unwrap_or(0) == PAGE;
                    if reset {
                        rows.set(list);
                    } else {
                        rows.update(|r| r.extend(list));
                    }
                    state.set(Load::Ready { more });
                }
                Err(e) => state.set(Load::Failed(e)),
            }
        });
    };
    Effect::new(move |_| {
        action.track();
        subject.track();
        load(true);
    });
    view! {
        <div class="sheet parts">
        <Verify>
        <PageHeader
            title=t!("Audit log", "سجل التدقيق").to_owned()
            subtitle=t!("Every change and every look at a salary, newest first. Each entry carries a hash of the one before, so nothing can be changed or taken out unseen.", "كل تعديل وكل اطلاع على راتب، الأحدث أولًا. يحمل كل سجل بصمة السجل الذي قبله، فلا يمكن تعديل شيء أو حذفه دون أن يظهر ذلك.")
        />
        </Verify>
        <section class="piece tear-top pad">
        {move || (!subject.get().is_empty()).then(|| view! {
            <div class="note mb-4 flex flex-wrap items-center justify-between gap-3">
                <span>{t!("Only entries about one employee.", "السجلات الخاصة بموظف واحد فقط.")}</span>
                <a class="link" href=i18n::href("/audit")>{t!("Show everything", "اعرض الكل")}</a>
            </div>
        })}
        <div class="flex flex-wrap gap-1.5" role="group" aria-label=t!("Show", "اعرض")>
            {GROUPS.into_iter().map(|g| view! {
                <button
                    class="choice"
                    aria-pressed=move || (action.get() == g).to_string()
                    data-testid=format!("audit-filter-{}", if g.is_empty() { "all" } else { g })
                    on:click=move |_| action.set(g.to_owned())
                >
                    {group_label(g)}
                </button>
            }).collect_view()}
        </div>
        <div class="mt-3">
            <ul data-testid="audit-list">
                <For each=move || rows.get() key=|r| r.seq let:r>
                    <Entry r=r/>
                </For>
            </ul>
            {move || match state.get() {
                Load::Loading => view! { <SkeletonRows rows=6/> }.into_any(),
                Load::Failed(e) => view! { <div class="mt-4"><ErrorPanel error=e retry=Callback::new(move |_| load(rows.with_untracked(Vec::is_empty)))/></div> }.into_any(),
                Load::Ready { more } => {
                    if rows.with(Vec::is_empty) {
                        view! { <div class="mt-4"><Empty title=t!("Nothing logged here", "لا يوجد شيء مسجل هنا") icon="shield"/></div> }.into_any()
                    } else if more {
                        view! {
                            <div class="pt-5 text-center">
                                <button class="btn btn-ghost" data-testid="audit-more" on:click=move |_| load(false)>{t!("Show older entries", "اعرض السجلات الأقدم")}</button>
                            </div>
                        }.into_any()
                    } else {
                        view! { <p class="small muted pt-4 text-center">{t!("That is the first entry.", "هذا أول سجل.")}</p> }.into_any()
                    }
                }
            }}
        </div>
        </section>
        </div>
    }
    .into_any()
}

#[component]
fn Entry(r: api::AuditRow) -> impl IntoView {
    let label = action_label(&r.action).map(str::to_owned).unwrap_or_else(|| r.action.replace(['.', '_'], " "));
    let about = r.subject.as_ref().map(i18n::text).unwrap_or_else(|| entity_label(&r.entity));
    let details = (!r.details.is_null() && r.details.as_object().is_none_or(|o| !o.is_empty()))
        .then(|| serde_json::to_string_pretty(&r.details).unwrap_or_default());
    view! {
        <li class="log" data-testid="audit-row" data-action=r.action.clone()>
            <span class="code">{format!("#{}", r.seq)}</span>
            <div class="min-w-0">
                <b class="font-semibold" data-testid="audit-actor">{i18n::text(&r.actor)}</b>
                " "
                <span class="chip mx-1">{role_label(&r.role)}</span>
                " "
                <span>{label}</span>
                <p>{format!("{} · {}", when(&r.at), about)}</p>
                {details.map(|d| view! {
                    <details class="mt-1">
                        <summary class="link small inline-block">{t!("Details", "التفاصيل")}</summary>
                        <pre class="code-block mt-1.5 max-h-64" dir="ltr" tabindex="0">{d}</pre>
                    </details>
                })}
            </div>
            <span class="code no-phone" dir="ltr" title=t!("Hash, chained to the entry before", "البصمة، مرتبطة بالسجل السابق")>{r.hash.clone()}</span>
        </li>
    }
}

/// The head of the log with what the check of the chain found: stamped when it is intact, all of it pink when not.
#[component]
fn Verify(children: ChildrenFn) -> impl IntoView {
    let check = Loaded::new(api::get_audit_verify);
    let broken = Memo::new(move |_| matches!(check.get(), Some(Ok(v)) if !v.intact));
    view! {
        <header class=move || if broken.get() { "piece copy-pink tear-bottom pad" } else { "piece tear-bottom pad" }>
            {children()}
            <div class="verify">
                {move || match check.get() {
                    None => view! { <div class="skeleton h-9 w-80 max-w-full"></div> }.into_any(),
                    Some(Err(e)) => view! { <ErrorPanel error=e retry=Callback::new(move |_| check.refetch())/> }.into_any(),
                    Some(Ok(v)) => {
                        let text = if v.intact {
                            format!("{} {} {}", t!("The chain is intact:", "السلسلة سليمة:"), fmt::count(v.checked), t!("entries checked, each against the one before.", "سجلًا تم فحصها، كل سجل مقابل الذي قبله."))
                        } else {
                            format!("{} #{}", t!("The chain breaks at entry", "تنقطع السلسلة عند السجل"), v.broken_at.unwrap_or_default())
                        };
                        view! {
                            <div class="flex flex-wrap items-center gap-x-5 gap-y-3" data-testid="audit-verify" data-intact=v.intact.to_string() role="status">
                                {if v.intact {
                                    view! { <Stamp text=t!("Intact", "سليم") class="!text-ok"/> }.into_any()
                                } else {
                                    view! { <Icon name="alert" class="h-7 w-7 shrink-0 text-danger"/> }.into_any()
                                }}
                                <div class="min-w-0 flex-1 basis-44">
                                    <p class=if v.intact { "font-semibold text-ok" } else { "font-semibold text-danger" }>{text}</p>
                                    {v.head.map(|h| view! { <p class="code break-all" dir="ltr">{h}</p> })}
                                </div>
                                <button class="btn btn-ghost btn-sm" on:click=move |_| check.refetch()><Icon name="refresh" class="h-4 w-4"/>{t!("Check again", "تحقق مرة أخرى")}</button>
                            </div>
                        }.into_any()
                    }
                }}
            </div>
        </header>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// All that the API writes (`audit::record`, `audit::system`, `audit::salary_read`): a word that is missing here
    /// would stand in English on the Arabic page.
    #[test]
    fn every_entry_of_the_api_has_words() {
        for action in "advance.add audit.verify auth.demo auth.login contract.add correction.close demo.seed \
                       document.create document.request employee.create employee.exit holiday.remove holiday.set \
                       import.apply import.queue import.reject issue.acknowledge item.add leave.approve leave.cancel \
                       leave.reject leave.request leave.withdraw run.approve run.calculate run.create run.lock run.paid \
                       run.reopen run.return run.submit salary.read time.add user.add wps.confirm wps.download \
                       wps.generate wps.repay"
            .split_whitespace()
        {
            assert!(action_label(action).is_some(), "{action}");
        }
        for entity in ["register", "provisions", "eos", "company", "employees", "run", "wps_file"] {
            assert_ne!(entity_label(entity), entity.replace('_', " "), "{entity}");
        }
    }

    #[test]
    fn every_group_has_a_name() {
        for g in GROUPS {
            assert!(!group_label(g).is_empty());
        }
        assert_eq!(action_label("run.approve"), Some("Approved the run"));
        assert_eq!(action_label("something.new"), None);
    }

    #[test]
    fn combined_roles_and_entities_have_names() {
        assert_eq!(role_label("hr+employee"), "HR · Employee");
        assert_eq!(role_label("auditor"), "Auditor");
        assert_eq!(entity_label("wps_file"), "WPS file");
        assert_eq!(entity_label("something_new"), "something new");
    }
}
