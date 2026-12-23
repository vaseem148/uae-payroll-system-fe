//! One payroll month as steps: calculate → review the changes → approve (someone else) → WPS salary files → paid →
//! locked. Each step shows who did it and when; the next step shows only the actions the role may take (the API
//! decides them and sends them as `can`).

use super::bank::BankDialog;
use super::{Loaded, param};
use crate::api::{self, ApiError};
use crate::app::{NotAllowed, allowed};
use crate::format as fmt;
use crate::i18n;
use crate::pages::dashboard::{progress, step_names};
use crate::pages::payslip::is_zero;
use crate::plural::{Counted, counted, counted_i};
use crate::session::{Area, use_session};
use crate::t;
use crate::ui::coupons::Months;
use crate::ui::ribbon::{self, Key, Legend, Part, PayRibbon};
use crate::ui::{
    Bare, Empty, ErrorPanel, Face, FormError, Icon, Modal, Money, PageHeader, SearchField, Skeleton, SkeletonRows,
    Spinner, Stamp, StateChip, StatusChip, Toasts, day, on_open, period, use_toasts, when,
};
use leptos::prelude::*;
use std::future::Future;

#[derive(Clone, Copy)]
struct RunCtx {
    id: Memo<String>,
    detail: Loaded<api::RunDetail>,
    slips: Loaded<Vec<api::PayslipRow>>,
    busy: RwSignal<Option<&'static str>>,
    toasts: Toasts,
}

impl RunCtx {
    /// Runs one action of the run; on success the run and its payslips are loaded again, on failure the reason is
    /// shown. One action at a time.
    fn act<T: 'static>(
        self,
        key: &'static str,
        work: impl Future<Output = Result<T, ApiError>> + 'static,
        done: impl FnOnce(T) + 'static,
    ) {
        if self.busy.get_untracked().is_some() {
            return;
        }
        self.busy.set(Some(key));
        leptos::task::spawn_local(async move {
            match work.await {
                Ok(v) => {
                    done(v);
                    self.slips.refetch();
                    // The buttons stay off until the page shows the month as it is now.
                    self.detail.reload().await;
                }
                Err(e) => {
                    self.toasts.error(&e);
                    // Refused because somebody else went ahead: show how the month stands now.
                    if e.conflict() {
                        self.detail.reload().await;
                    }
                }
            }
            self.busy.try_set(None);
        });
    }
}

#[component]
pub fn RunPage() -> impl IntoView {
    if !allowed(Area::Runs) {
        return view! { <NotAllowed/> }.into_any();
    }
    let id = param("id");
    let detail: Loaded<api::RunDetail> = Loaded::new(move || {
        let id = id.get();
        async move { api::get_runs_one(&id).await }
    });
    let slips: Loaded<Vec<api::PayslipRow>> = Loaded::new(move || {
        let id = id.get();
        async move { api::get_runs_payslips(&id).await }
    });
    // Actions are about the run on the screen, whatever the address says while another one loads.
    let id = Memo::new(move |_| match detail.get() {
        Some(Ok(d)) => d.run.id,
        _ => id.get(),
    });
    provide_context(RunCtx { id, detail, slips, busy: RwSignal::new(None), toasts: use_toasts() });
    view! {
        {move || match detail.get() {
            None => view! { <Skeleton rows=6 cards=true/> }.into_any(),
            Some(Err(e)) => view! { <ErrorPanel error=e retry=Callback::new(move |_| detail.refetch())/> }.into_any(),
            Some(Ok(d)) => view! { <RunBody d=d/> }.into_any(),
        }}
    }
    .into_any()
}

/// What nobody explained yet about one person.
fn still_open(issues: &[api::RunIssue], employee: &str) -> usize {
    issues.iter().filter(|i| i.employee_id.as_deref() == Some(employee) && i.acknowledged.is_none()).count()
}

/// How far the month is: the WPS step counts as done once every salary file is confirmed by the bank.
fn steps_done(d: &api::RunDetail) -> usize {
    let base = progress(d.run.status);
    if d.run.status == api::Status::Approved && !d.files.is_empty() && d.files.iter().all(|f| f.confirmed_at.is_some())
    {
        4
    } else {
        base
    }
}

fn stamp(d: &api::RunDetail, step: &str) -> Option<(String, String)> {
    d.steps
        .iter()
        .find(|s| s.step == step)
        .and_then(|s| s.at.as_ref().map(|at| (s.by.as_ref().map(i18n::text).unwrap_or_default(), when(at))))
}

#[component]
fn RunBody(d: api::RunDetail) -> impl IntoView {
    let run = d.run.clone();
    if let Some(months) = use_context::<Months>() {
        months.heard(&run);
    }
    let subtitle = match &run.rule_set {
        Some(r) => format!("{} {r}", t!("Rules:", "القواعد:")),
        None => t!("No calculation yet", "لم يُحتسب بعد").to_owned(),
    };
    let returned =
        (!d.returned_note.trim().is_empty() && run.status == api::Status::Calculated).then(|| d.returned_note.clone());
    let unpaid_note = (!d.unpaid_note.trim().is_empty()).then(|| d.unpaid_note.clone());
    let has_issues = !d.issues.is_empty();
    let show_files = !d.files.is_empty() || run.status == api::Status::Approved;
    // Once the month is approved, what was looked at is history: the bank's files come first.
    let approved = matches!(run.status, api::Status::Approved | api::Status::Paid | api::Status::Locked);
    let locked = run.status == api::Status::Locked;
    view! {
        <section class="sheet under-coupons">
            <div class="pad !pb-5">
                <PageHeader eyebrow=t!("Payroll run", "مسير الرواتب").to_owned() title=period(&run.period) subtitle=subtitle data=true>
                    {locked.then(|| view! { <Stamp text=t!("Locked", "مقفل") class="me-4"/> })}
                    {run.stale.then(|| view! { <span class="chip chip-warn !whitespace-normal" data-testid="stale">{t!("Inputs changed since the calculation", "تغيرت المدخلات منذ الاحتساب")}</span> })}
                    <StatusChip status=run.status/>
                </PageHeader>
            </div>
            <Stepper d=d.clone()/>
            <div class="pad">
                <Summary run=run.clone() previous=d.previous.clone()/>
                {returned.map(|note| view! {
                    <div class="note mt-5 flex items-start gap-3" role="note" data-testid="returned-note">
                        <Icon name="undo" class="mt-0.5 h-5 w-5 shrink-0 text-accent-ink"/>
                        <div class="min-w-0">
                            <p class="font-semibold text-accent-ink">{t!("Sent back by finance", "أعاده القسم المالي")}</p>
                            <p class="mt-0.5 break-words">{note}</p>
                        </div>
                    </div>
                })}
                {unpaid_note.map(|note| view! {
                    <div class="note mt-5 flex items-start gap-3" role="note" data-testid="unpaid-note">
                        <Icon name="alert" class="mt-0.5 h-5 w-5 shrink-0 text-accent-ink"/>
                        <div class="min-w-0">
                            <p class="font-semibold">{t!("Locked with salaries the bank rejected", "أُقفل مع رواتب رفضها البنك")}</p>
                            <p class="mt-0.5 break-words">{note}</p>
                        </div>
                    </div>
                })}
            </div>
        </section>
        <div class="sheet parts">
            <NextStep d=d.clone()/>
            {(has_issues && !approved).then(|| view! { <Issues d=d.clone()/> })}
        </div>
        {show_files.then(|| view! { <WpsFiles d=d.clone()/> })}
        {(has_issues && approved).then(|| view! { <div class="sheet"><Issues d=d.clone()/></div> })}
        <Payslips/>
        <Timeline d=d/>
    }
}

/// The six steps as tickets: who signed each one and when, and what the current one still needs.
#[component]
fn Stepper(d: api::RunDetail) -> impl IntoView {
    let done = steps_done(&d);
    let names = step_names();
    let keys = ["calculated", "submitted", "approved", "wps", "paid", "locked"];
    let wps_stamp = d
        .files
        .iter()
        .filter_map(|f| f.confirmed_at.clone())
        .max()
        .map(|at| (t!("Bank confirmation", "تأكيد البنك").to_owned(), when(&at)));
    let needs = if d.run.status == api::Status::Calculated && d.run.errors > 0 {
        counted_i(d.run.errors, Counted::Error)
    } else if d.run.status == api::Status::Calculated && d.run.unacknowledged > 0 {
        counted_i(d.run.unacknowledged, Counted::OpenWarning)
    } else {
        t!("Now", "الآن").to_owned()
    };
    view! {
        <ol class="steps full dotted-top dotted-bottom" aria-label=t!("Steps of the month", "خطوات الشهر") data-testid="stepper">
            {names
                .into_iter()
                .enumerate()
                .map(|(i, name)| {
                    let state = if i < done { "done" } else if i == done { "current" } else { "next" };
                    let stamp = if keys[i] == "wps" { wps_stamp.clone() } else { stamp(&d, keys[i]) };
                    view! {
                        <li class="step" data-step-state=state aria-current=(state == "current").then_some("step")>
                            <p class="name">
                                {if state == "done" {
                                    view! { <Icon name="check" class="h-4 w-4"/> }.into_any()
                                } else {
                                    view! { <b class="num">{i + 1}</b> }.into_any()
                                }}
                                {name}
                            </p>
                            {match (state, stamp) {
                                ("done", Some((by, at))) => view! {
                                    <p class="by">{(!by.is_empty()).then(|| view! { <b>{by}</b> })}<span class="num">{at}</span></p>
                                }.into_any(),
                                ("done", None) => view! { <p class="by">{t!("Done", "تم")}</p> }.into_any(),
                                ("current", _) => view! { <p>{needs.clone()}</p> }.into_any(),
                                _ => view! { <span class="unsigned"></span> }.into_any(),
                            }}
                        </li>
                    }
                })
                .collect_view()}
        </ol>
    }
}

fn change(now: &str, before: &str) -> Option<f64> {
    let a: f64 = now.parse().ok()?;
    let b: f64 = before.parse().ok()?;
    (b.abs() > 0.005).then(|| (a - b) / b * 100.0)
}

fn change_label(pct: f64) -> String {
    format!(
        "{}{:.1}%",
        if pct > 0.0 {
            "+"
        } else if pct < 0.0 {
            "−"
        } else {
            ""
        },
        pct.abs()
    )
}

/// The month as a sum: gross − deductions = net to the banks, each against the month before.
#[component]
fn Summary(run: api::RunSummary, previous: Option<api::RunSummary>) -> impl IntoView {
    let prev_label = previous.as_ref().map(|p| period(&p.period)).unwrap_or_default();
    let against = |now: &str, before: Option<&String>, name: bool| {
        before.and_then(|b| change(now, b)).map(|p| {
            let pct = format!("\u{2066}{}\u{2069}", change_label(p));
            if name { format!("{pct} {} {prev_label}", t!("against", "مقارنة بـ")) } else { pct }
        })
    };
    // A draft has no figures yet: "100% less" would say nothing.
    let before = previous.as_ref().filter(|_| run.status != api::Status::Draft);
    let gross = against(&run.gross, before.map(|p| &p.gross), true);
    let deductions = against(&run.deductions, before.map(|p| &p.deductions), true);
    let net = against(&run.net, before.map(|p| &p.net), true);
    let employer = against(&run.employer_cost, before.map(|p| &p.employer_cost), false);
    let people = before.map(|p| format!("{} {} {}", p.headcount, t!("in", "في"), prev_label));
    let parts = ribbon::of_run(&run);
    let any = !parts.iter().all(|(_, v)| is_zero(v));
    view! {
        <div data-testid="run-summary">
            <div class="sumline">
                <Figure label=t!("Gross", "الإجمالي") raw=run.gross.clone() hint=gross/>
                <span class="op" aria-hidden="true">"−"</span>
                <Figure label=t!("Deductions", "الاستقطاعات") raw=run.deductions.clone() hint=deductions/>
                <span class="op" aria-hidden="true">"="</span>
                <Figure label=t!("Net to banks", "الصافي إلى البنوك") raw=run.net.clone() hint=net class="total"/>
                <div class="rest">
                    <dl>
                        <dt>{t!("People", "الأشخاص")}</dt>
                        <dd><span class="num">{run.headcount}</span><small class="num">{people}</small></dd>
                    </dl>
                    <Figure label=t!("Company contributions", "مساهمات الشركة") raw=run.employer_cost.clone() hint=employer/>
                </div>
            </div>
            {any.then(|| view! { <div class="small-legend mt-[18px]"><PayRibbon parts=parts.clone() height=16 unfold=true/><div class="mt-3"><Legend parts=parts/></div></div> })}
        </div>
    }
}

/// A button for one action of the run, with a spinner while it runs.
#[component]
fn Act(
    name: &'static str,
    label: &'static str,
    #[prop(default = "btn btn-primary")] class: &'static str,
    #[prop(optional)] icon: &'static str,
    action: Callback<()>,
) -> impl IntoView {
    let ctx = expect_context::<RunCtx>();
    view! {
        <button class=class data-testid=format!("act-{name}") disabled=move || ctx.busy.get().is_some() on:click=move |_| action.run(())>
            {move || {
                if ctx.busy.get() == Some(name) {
                    view! { <Spinner/> }.into_any()
                } else if icon.is_empty() {
                    ().into_any()
                } else {
                    view! { <Icon name=icon class="h-4 w-4"/> }.into_any()
                }
            }}
            {label}
        </button>
    }
}

/// What happens next, for the role that is looking.
#[component]
fn NextStep(d: api::RunDetail) -> impl IntoView {
    let ctx = expect_context::<RunCtx>();
    let session = use_session();
    let hr = session.is(api::Role::Hr);
    let finance = session.is(api::Role::Finance);
    let can = d.can.clone();
    let run = d.run.clone();
    let send_back = RwSignal::new(false);
    let lock = RwSignal::new(false);
    let reopen = RwSignal::new(false);
    let unpaid = d.unpaid;
    let bank_open = RwSignal::new(false);
    let bank_for = RwSignal::new(None::<(String, String)>);

    let calculate = Callback::new(move |_| {
        let id = ctx.id.get_untracked();
        ctx.act("calculate", async move { api::post_runs_calculate(&id).await }, move |o: api::Outcome| {
            ctx.toasts.ok(format!(
                "{} {} · {} · {}",
                t!("Calculated", "تم احتساب"),
                counted_i(o.headcount, Counted::Payslip),
                counted_i(o.errors, Counted::Error),
                counted_i(o.warnings, Counted::Warning)
            ));
        });
    });
    let submit = Callback::new(move |_| {
        let id = ctx.id.get_untracked();
        ctx.act("submit", async move { api::post_runs_submit(&id).await }, move |_| {
            ctx.toasts.ok(t!("Sent for approval", "أُرسل للاعتماد"));
        });
    });
    let approve = Callback::new(move |_| {
        let id = ctx.id.get_untracked();
        ctx.act("approve", async move { api::post_runs_approve(&id).await }, move |_| {
            ctx.toasts
                .ok(t!("Approved. The WPS salary files come next.", "تم الاعتماد. تأتي ملفات حماية الأجور بعد ذلك."));
        });
    });
    let make_files = Callback::new(move |_| {
        let id = ctx.id.get_untracked();
        ctx.act("wps", async move { api::post_runs_wps(&id).await }, move |files: Vec<api::WpsFile>| {
            let bad = files.iter().filter(|f| !f.valid).count();
            if bad == 0 {
                ctx.toasts.ok(counted(files.len(), Counted::ReadyFile));
            } else {
                ctx.toasts.fail(counted(bad, Counted::FaultyFile));
            }
        });
    });
    let pay = Callback::new(move |_| {
        let id = ctx.id.get_untracked();
        ctx.act("pay", async move { api::post_runs_paid(&id).await }, move |p: api::Paid| {
            ctx.toasts.ok(format!("{} {}", t!("Marked as paid on", "سُجل مدفوعًا في"), day(&p.paid_on)));
        });
    });
    let repay = Callback::new(move |_| {
        let id = ctx.id.get_untracked();
        ctx.act("repay", async move { api::post_runs_wps_repay(&id).await }, move |files: Vec<api::WpsFile>| {
            // The answer holds every file of the month: count the new ones only.
            let salaries: i32 = files.iter().filter(|f| repays(f)).map(|f| f.records).sum();
            ctx.toasts.ok(counted_i(salaries, Counted::RepaidSalary));
        });
    });

    let status = run.status;
    // The refused salaries stand in new files, and the bank has not answered yet.
    let repaying = unpaid > 0 && d.files.iter().any(repays);
    // The bank refused a salary: HR corrects the account, then finance pays it again.
    let to_correct = hr && unpaid > 0 && !repaying && status != api::Status::Locked;
    let answered = !d.files.is_empty() && d.files.iter().all(|f| f.valid && f.confirmed_at.is_some());
    let stale = run.stale && status == api::Status::Calculated;
    let (title, body): (&'static str, String) = match status {
        api::Status::Draft => (
            t!("Calculate the month", "احتسب الشهر"),
            t!("Ratib works out every payslip from contracts, leave, overtime and one-off items. Calculating again is safe: unchanged inputs change nothing.", "يحتسب راتب كل قسيمة من العقود والإجازات والعمل الإضافي والبنود لمرة واحدة. إعادة الاحتساب آمنة: المدخلات غير المتغيرة لا تغير شيئًا.").to_owned(),
        ),
        api::Status::Calculated if stale => (
            t!("Calculate again", "أعد الاحتساب"),
            t!("Contracts, hours, leave or pay items changed since the last calculation, so the figures here are from before. Reasons already given stay with warnings that do not change.", "تغيرت العقود أو الساعات أو الإجازات أو بنود الأجر منذ آخر احتساب، فالأرقام هنا سابقة للتغيير. تبقى الأسباب المكتوبة مع التنبيهات التي لا تتغير.").to_owned(),
        ),
        api::Status::Calculated if run.errors > 0 => (
            t!("Fix the errors, then calculate again", "صحّح الأخطاء ثم أعد الاحتساب"),
            format!("{} {}", counted_i(run.errors, Counted::BlockedPayslip), t!("Each one says what is missing.", "كل خطأ يذكر ما الناقص.")),
        ),
        api::Status::Calculated if run.unacknowledged > 0 => (
            t!("Review the changes", "راجع التغييرات"),
            format!("{}. {}", counted_i(run.unacknowledged, Counted::OpenWarning), t!("Each needs a short explanation before the month goes for approval.", "يحتاج كل منها إلى شرح قصير قبل إرسال الشهر للاعتماد.")),
        ),
        api::Status::Calculated => (
            t!("Send for approval", "أرسل للاعتماد"),
            t!("Everything is checked. A finance approver who did not prepare the month approves it.", "تمت مراجعة كل شيء. يعتمد الشهر معتمد مالي لم يُعده.").to_owned(),
        ),
        api::Status::InReview => (
            t!("Approve the month", "اعتمد الشهر"),
            if d.prepared_by_me {
                t!("You prepared this month or changed its inputs, so someone else must approve it.", "أنت من أعد هذا الشهر أو غيّر مدخلاته، لذا يجب أن يعتمده شخص آخر.").to_owned()
            } else if run.stale {
                t!("Something changed since the calculation. Send it back to HR to calculate again.", "تغير شيء منذ الاحتساب. أعده إلى الموارد البشرية لإعادة الاحتساب.").to_owned()
            } else {
                t!("Check the totals and the explained changes, then approve or send back with a note.", "راجع الإجماليات والتغييرات المشروحة، ثم اعتمد أو أعد مع ملاحظة.").to_owned()
            },
        ),
        api::Status::Approved if answered => (
            t!("Mark the month as paid", "سجّل الشهر مدفوعًا"),
            format!(
                "{} {}",
                t!("The bank has answered every salary file.", "ردّ البنك على كل ملفات الرواتب."),
                match d.files.iter().map(|f| f.rejected_count).sum::<i32>() {
                    0 => t!("All salaries went through.", "تم تحويل كل الرواتب.").to_owned(),
                    n => counted_i(n, Counted::RefusedSalary),
                }
            ),
        ),
        api::Status::Approved if !d.files.is_empty() => (
            t!("Import the bank's answers", "استورد ردود البنك"),
            t!("Send each file below to the bank, then import what the bank answers. When every file is confirmed, the month can be marked as paid.", "أرسل كل ملف أدناه إلى البنك، ثم استورد رده. عندما تتأكد كل الملفات يمكن تسجيل الشهر مدفوعًا.").to_owned(),
        ),
        api::Status::Approved => (
            t!("Pay through WPS", "ادفع عبر نظام حماية الأجور"),
            t!("Make one salary file (SIF) per branch, send it to the bank, then import the bank's answer. When every file is confirmed, mark the month as paid.", "أنشئ ملف رواتب واحدًا لكل فرع وأرسله إلى البنك، ثم استورد رد البنك. عندما تتأكد كل الملفات، سجل الشهر مدفوعًا.").to_owned(),
        ),
        api::Status::Paid if repaying => (
            t!("Import the bank's answer to the second payment", "استورد رد البنك على الدفعة الثانية"),
            t!("The rejected salaries stand in a new file below. Send it to the bank and import the answer, then lock the month.", "الرواتب المرفوضة في ملف جديد أدناه. أرسله إلى البنك واستورد رده، ثم أقفل الشهر.").to_owned(),
        ),
        api::Status::Paid if unpaid > 0 => (
            t!("Pay the rejected salaries again", "أعد دفع الرواتب المرفوضة"),
            format!(
                "{} {}",
                counted_i(unpaid, Counted::RefusedSalary),
                t!("HR corrects the bank account, then finance makes a file to pay again, or locks the month with a note that says why.", "تصحح الموارد البشرية الحساب البنكي، ثم ينشئ القسم المالي ملفًا لإعادة الدفع، أو يقفل الشهر مع ملاحظة تذكر السبب.")
            ),
        ),
        api::Status::Paid => (
            t!("Lock the month", "أقفل الشهر"),
            format!(
                "{} {}. {}",
                t!("Paid on", "دُفع في"),
                run.paid_on.as_deref().map(day).unwrap_or_default(),
                t!("Locking makes the month final: changes after that go into the next run as corrections.", "الإقفال يجعل الشهر نهائيًا: أي تغيير بعده يدخل في المسير التالي كتصحيح.")
            ),
        ),
        api::Status::Locked => (
            t!("This month is closed", "هذا الشهر مغلق"),
            t!("The month is locked. Its payslips, files and totals stay as they are; corrections go into the next run.", "الشهر مقفل. تبقى قسائمه وملفاته وإجمالياته كما هي، وتدخل التصحيحات في المسير التالي.").to_owned(),
        ),
    };

    let lock_class = if unpaid > 0 { "btn btn-ghost" } else { "btn btn-primary" };

    // Who else has to act, when this person cannot.
    let waiting: Option<&'static str> = match status {
        api::Status::Draft | api::Status::Calculated if !hr => {
            Some(t!("HR prepares this month.", "تُعد الموارد البشرية هذا الشهر."))
        }
        api::Status::InReview if !finance => Some(t!("Waiting for a finance approver.", "بانتظار معتمد مالي.")),
        api::Status::Approved if !finance && d.files.is_empty() && !can.wps => {
            Some(t!("Finance sends the salary files.", "يرسل القسم المالي ملفات الرواتب."))
        }
        // The text of the step says already what HR and finance do about a refused salary.
        api::Status::Paid if unpaid > 0 => None,
        api::Status::Paid if !finance => Some(t!("Finance locks the month.", "يقفل القسم المالي الشهر.")),
        _ => None,
    };

    // Yellow is what still has to be done; a locked month has nothing left. The warnings follow on the same sheet
    // until the month is approved.
    let paper = match status {
        api::Status::Locked => "piece copy-lilac",
        api::Status::Approved | api::Status::Paid => "piece copy-yellow",
        _ if d.issues.is_empty() => "piece copy-yellow",
        _ => "piece copy-yellow tear-bottom",
    };

    view! {
        <section class=paper data-testid="next-step">
            <div class="next">
                <div class="min-w-0 max-w-2xl">
                    <p class="over !text-accent-ink [.copy-lilac_&]:!text-brand">{t!("Next step", "الخطوة التالية")}</p>
                    <h2 class="mt-1">{title}</h2>
                    <p class="mt-1">{body}</p>
                    {to_correct.then(|| view! {
                        <p class="mt-1">
                            {(status != api::Status::Paid).then(|| format!("{} ", counted_i(unpaid, Counted::RefusedSalary)))}
                            {t!("Finance sees in the bank's answer whose salary it is.", "يرى القسم المالي في رد البنك لمن هذا الراتب.")}
                        </p>
                    })}
                    {waiting.map(|w| view! { <p class="mt-2 flex items-center gap-2 font-semibold"><Icon name="clock" class="h-4 w-4 shrink-0"/>{w}</p> })}
                </div>
                <div class="flex flex-wrap gap-2 sm:shrink-0 sm:justify-end">
                    {can.calculate.then(|| view! {
                        <Act name="calculate" label=if status == api::Status::Draft { t!("Calculate", "احتسب") } else { t!("Calculate again", "أعد الاحتساب") } class=if status == api::Status::Draft || stale { "btn btn-primary" } else { "btn btn-ghost" } icon="refresh" action=calculate/>
                    })}
                    {can.submit.then(|| view! { <Act name="submit" label=t!("Send for approval", "أرسل للاعتماد") class=if stale { "btn btn-ghost" } else { "btn btn-primary" } icon="send" action=submit/> })}
                    {can.send_back.then(|| view! {
                        <button class="btn btn-ghost" data-testid="act-return" on:click=move |_| send_back.set(true)>
                            <Icon name="undo" class="h-4 w-4"/>
                            {t!("Send back", "أعد إلى الموارد البشرية")}
                        </button>
                    })}
                    {can.approve.then(|| view! { <Act name="approve" label=t!("Approve", "اعتمد") icon="check" action=approve/> })}
                    {(status == api::Status::InReview && finance && d.prepared_by_me).then(|| view! {
                        <button class="btn btn-primary" disabled=true title=t!("Nobody approves their own work", "لا أحد يعتمد عمله بنفسه") data-testid="approve-blocked">
                            <Icon name="lock" class="h-4 w-4"/>
                            {t!("Approve", "اعتمد")}
                        </button>
                    })}
                    {(can.wps && d.files.is_empty()).then(|| view! { <Act name="wps" label=t!("Make the salary files", "أنشئ ملفات الرواتب") icon="file" action=make_files/> })}
                    {can.reopen.then(|| view! {
                        <button class="btn btn-ghost" data-testid="act-reopen" on:click=move |_| reopen.set(true)>
                            <Icon name="undo" class="h-4 w-4"/>
                            {t!("Reopen", "أعد الفتح")}
                        </button>
                    })}
                    {can.pay.then(|| view! { <Act name="pay" label=t!("Mark as paid", "سجّل مدفوعًا") icon="wallet" action=pay/> })}
                    {to_correct.then(|| view! {
                        <button class="btn btn-primary" data-testid="run-bank" on:click=move |_| bank_open.set(true)>
                            <Icon name="bank" class="h-4 w-4"/>
                            {t!("New bank account", "حساب بنكي جديد")}
                        </button>
                    })}
                    {(can.repay && !repaying).then(|| view! { <Act name="repay" label=t!("Pay them again", "أعد دفعها") icon="bank" action=repay/> })}
                    {can.lock.then(|| view! {
                        <button class=lock_class data-testid="act-lock" on:click=move |_| lock.set(true)>
                            <Icon name="lock" class="h-4 w-4"/>
                            {t!("Lock the month", "أقفل الشهر")}
                        </button>
                    })}
                </div>
            </div>
        </section>
        {to_correct.then(|| view! { <BankDialog open=bank_open who=bank_for choose=true saved=Callback::new(move |()| ctx.detail.refetch())/> })}
        <SendBack open=send_back/>
        <LockDialog open=lock unpaid=unpaid/>
        <Reopen open=reopen/>
    }
}

#[component]
fn SendBack(open: RwSignal<bool>) -> impl IntoView {
    let ctx = expect_context::<RunCtx>();
    let note = RwSignal::new(String::new());
    let error = RwSignal::new(None::<ApiError>);
    on_open(open, move || error.set(None));
    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let id = ctx.id.get_untracked();
        let request = api::Note { note: note.get_untracked().trim().to_owned() };
        error.set(None);
        if ctx.busy.get_untracked().is_some() {
            return;
        }
        ctx.busy.set(Some("return"));
        leptos::task::spawn_local(async move {
            match api::post_runs_return(&id, &request).await {
                Ok(()) => {
                    open.set(false);
                    note.set(String::new());
                    ctx.toasts.ok(t!("Sent back to HR", "أُعيد إلى الموارد البشرية"));
                    ctx.detail.refetch();
                }
                Err(e) => error.set(Some(e)),
            }
            ctx.busy.set(None);
        });
    };
    view! {
        <Modal open=open title=t!("Send the month back to HR", "أعد الشهر إلى الموارد البشرية") testid="return-dialog">
            <form class="space-y-4" on:submit=submit>
                <label class="block">
                    <span class="label">{t!("What should HR look at?", "ما الذي يجب أن تراجعه الموارد البشرية؟")}</span>
                    <textarea class="field min-h-28" required maxlength="1000" data-testid="return-note" prop:value=move || note.get() on:input=move |ev| note.set(event_target_value(&ev))></textarea>
                </label>
                <FormError error=error/>
                <div class="foot">
                    <button type="button" class="btn btn-ghost" on:click=move |_| open.set(false)>{t!("Cancel", "إلغاء")}</button>
                    <button type="submit" class="btn btn-primary" disabled=move || ctx.busy.get().is_some() data-testid="return-submit">{t!("Send back", "أعد")}</button>
                </div>
            </form>
        </Modal>
    }
}

#[component]
fn LockDialog(open: RwSignal<bool>, unpaid: i64) -> impl IntoView {
    let ctx = expect_context::<RunCtx>();
    let error = RwSignal::new(None::<ApiError>);
    let note = RwSignal::new(String::new());
    on_open(open, move || error.set(None));
    let confirm = move |_| {
        let id = ctx.id.get_untracked();
        if ctx.busy.get_untracked().is_some() {
            return;
        }
        let request = api::LockBody {
            unpaid_note: Some(note.get_untracked().trim().to_owned()).filter(|n| unpaid > 0 && !n.is_empty()),
        };
        ctx.busy.set(Some("lock"));
        error.set(None);
        leptos::task::spawn_local(async move {
            match api::post_runs_lock(&id, &request).await {
                Ok(()) => {
                    open.set(false);
                    ctx.toasts.ok(t!("The month is locked", "تم إقفال الشهر"));
                    ctx.detail.refetch();
                }
                Err(e) => error.set(Some(e)),
            }
            ctx.busy.set(None);
        });
    };
    view! {
        <Modal open=open title=t!("Lock this month?", "إقفال هذا الشهر؟") testid="lock-dialog">
            <div class="space-y-4">
                <p class="text-sm text-ink-2">
                    {t!("After locking, the payslips, salary files and totals of this month never change. A mistake found later is corrected in the next run.", "بعد الإقفال لا تتغير قسائم هذا الشهر وملفاته وإجمالياته أبدًا. ويُصحح أي خطأ يُكتشف لاحقًا في المسير التالي.")}
                </p>
                {(unpaid > 0).then(|| view! {
                    <div class="note">
                        {format!("{} {}", counted_i(unpaid, Counted::RefusedSalary), t!("Say why the month is locked anyway (10 to 300 characters).", "اذكر سبب إقفال الشهر رغم ذلك (من 10 إلى 300 حرف)."))}
                    </div>
                    <label class="block">
                        <span class="label">{t!("Why lock with unpaid salaries", "سبب الإقفال مع رواتب غير مدفوعة")}</span>
                        <textarea class="field min-h-24" required minlength="10" maxlength="300" data-testid="lock-note" prop:value=move || note.get() on:input=move |ev| note.set(event_target_value(&ev))></textarea>
                    </label>
                })}
                <FormError error=error/>
                <div class="foot">
                    <button type="button" class="btn btn-ghost" on:click=move |_| open.set(false)>{t!("Cancel", "إلغاء")}</button>
                    <button type="button" class="btn btn-primary" disabled=move || ctx.busy.get().is_some() || (unpaid > 0 && note.get().trim().chars().count() < 10) data-testid="lock-confirm" on:click=confirm>
                        <Icon name="lock" class="h-4 w-4"/>
                        {t!("Lock", "أقفل")}
                    </button>
                </div>
            </div>
        </Modal>
    }
}

/// Finance takes an approved month back to "calculated", before the bank confirmed any salary file.
#[component]
fn Reopen(open: RwSignal<bool>) -> impl IntoView {
    let ctx = expect_context::<RunCtx>();
    let note = RwSignal::new(String::new());
    let error = RwSignal::new(None::<ApiError>);
    on_open(open, move || error.set(None));
    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        if ctx.busy.get_untracked().is_some() {
            return;
        }
        let id = ctx.id.get_untracked();
        let request = api::Note { note: note.get_untracked().trim().to_owned() };
        ctx.busy.set(Some("reopen"));
        error.set(None);
        leptos::task::spawn_local(async move {
            match api::post_runs_reopen(&id, &request).await {
                Ok(()) => {
                    open.set(false);
                    note.set(String::new());
                    ctx.toasts.ok(t!(
                        "The month is open again; its salary files are withdrawn.",
                        "أُعيد فتح الشهر وسُحبت ملفات رواتبه."
                    ));
                    ctx.detail.refetch();
                    ctx.slips.refetch();
                }
                Err(e) => error.set(Some(e)),
            }
            ctx.busy.set(None);
        });
    };
    view! {
        <Modal open=open title=t!("Reopen the approved month", "أعد فتح الشهر المعتمد") testid="reopen-dialog">
            <form class="space-y-4" on:submit=submit>
                <p class="text-sm text-ink-2">{t!("The month goes back to HR as calculated, and its salary files are withdrawn. This is possible only before the bank confirmed a file.", "يعود الشهر إلى الموارد البشرية كمحتسب، وتُسحب ملفات رواتبه. هذا ممكن فقط قبل أن يؤكد البنك أي ملف.")}</p>
                <label class="block">
                    <span class="label">{t!("Why (3 to 300 characters)", "السبب (من 3 إلى 300 حرف)")}</span>
                    <textarea class="field min-h-24" required minlength="3" maxlength="300" data-testid="reopen-note" prop:value=move || note.get() on:input=move |ev| note.set(event_target_value(&ev))></textarea>
                </label>
                <FormError error=error/>
                <div class="foot">
                    <button type="button" class="btn btn-ghost" on:click=move |_| open.set(false)>{t!("Cancel", "إلغاء")}</button>
                    <button type="submit" class="btn btn-primary" disabled=move || ctx.busy.get().is_some() data-testid="reopen-submit">{t!("Reopen", "أعد الفتح")}</button>
                </div>
            </form>
        </Modal>
    }
}

/// Errors block the month; warnings need a short reason from HR before it goes for approval.
#[component]
fn Issues(d: api::RunDetail) -> impl IntoView {
    let ctx = expect_context::<RunCtx>();
    let can_ack = d.can.acknowledge;
    let approved = matches!(d.run.status, api::Status::Approved | api::Status::Paid | api::Status::Locked);
    let selected = RwSignal::new(Vec::<String>::new());
    let explain = RwSignal::new(false);
    let reason = RwSignal::new(String::new());
    let error = RwSignal::new(None::<ApiError>);
    let mut issues = d.issues.clone();
    // Errors first, then open warnings, then the explained ones; what belongs to one person stands together.
    let order: Vec<Option<String>> = issues.iter().map(|i| i.employee_id.clone()).collect();
    issues.sort_by_key(|i| {
        let first = order.iter().position(|e| *e == i.employee_id);
        (i.severity != "error", i.acknowledged.is_some(), first)
    });
    let open_ids: Vec<String> =
        issues.iter().filter(|i| i.severity != "error" && i.acknowledged.is_none()).map(|i| i.id.clone()).collect();
    let open_count = open_ids.len();
    let errors = issues.iter().filter(|i| i.severity == "error").count();
    let state = if errors + open_count == 0 {
        format!("{} · {}", counted(issues.len(), Counted::Warning), t!("all explained", "كلها مشروحة"))
    } else {
        format!("{} · {}", counted(errors, Counted::Error), counted(open_count, Counted::OpenWarning))
    };
    // Approved: folded away, one click from whoever wants to know.
    let shown = RwSignal::new(matches!(d.run.status, api::Status::Calculated | api::Status::InReview));
    let open_ids = StoredValue::new(open_ids);
    // A missing or wrong account is put right here, by HR and never one's own.
    let session = use_session();
    let hr = session.is(api::Role::Hr);
    let me = session.employee_id();
    let bank_for = RwSignal::new(None::<(String, String)>);
    let bank_open = RwSignal::new(false);

    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let id = ctx.id.get_untracked();
        let request =
            api::Acknowledge { issues: selected.get_untracked(), reason: reason.get_untracked().trim().to_owned() };
        if ctx.busy.get_untracked().is_some() {
            return;
        }
        ctx.busy.set(Some("acknowledge"));
        error.set(None);
        leptos::task::spawn_local(async move {
            match api::post_runs_acknowledge(&id, &request).await {
                Ok(a) => {
                    explain.set(false);
                    selected.set(Vec::new());
                    reason.set(String::new());
                    ctx.toasts.ok(counted_i(a.acknowledged, Counted::ExplainedWarning));
                    ctx.detail.refetch();
                }
                Err(e) => error.set(Some(e)),
            }
            ctx.busy.set(None);
        });
    };

    view! {
        <section class=if approved { "piece" } else { "piece tear-top" } data-testid="issues">
            <div class="head pad !pb-3">
                <div>
                    <h2>{t!("What to look at", "ما يجب مراجعته")}</h2>
                    <p class="small muted">{state}</p>
                </div>
                {(!shown.get_untracked()).then(|| view! {
                    <button class="btn btn-ghost btn-sm" aria-expanded=move || shown.get().to_string() data-testid="issues-toggle" on:click=move |_| shown.update(|s| *s = !*s)>
                        {move || if shown.get() { t!("Hide them", "أخفها") } else { t!("Show them", "أظهرها") }}
                    </button>
                })}
                {(can_ack && open_count > 0).then(|| view! {
                    <div class="flex flex-wrap gap-2">
                        <button class="btn btn-ghost btn-sm" data-testid="select-all" on:click=move |_| selected.set(open_ids.get_value())>
                            {t!("Select all open warnings", "حدد كل التنبيهات المفتوحة")}
                        </button>
                        <button class="btn btn-primary btn-sm" data-testid="explain-selected" disabled=move || selected.with(Vec::is_empty) on:click=move |_| explain.set(true)>
                            {move || format!("{} ({})", t!("Explain the selected", "اشرح المحدد"), selected.with(Vec::len))}
                        </button>
                    </div>
                })}
            </div>
            <ul class="warns" class:hidden=move || !shown.get()>
                {issues
                    .into_iter()
                    .map(|i| {
                        let id = i.id.clone();
                        let id2 = i.id.clone();
                        let bad = i.severity == "error";
                        let selectable = can_ack && !bad && i.acknowledged.is_none();
                        let who = i.name.as_ref().map(i18n::text).unwrap_or_else(|| t!("The whole run", "المسير كله").to_owned());
                        let person = i.employee_id.clone();
                        let about_bank = matches!(i.code.as_str(), "NO_BANK_ACCOUNT" | "INVALID_IBAN");
                        let bank = person.clone().filter(|p| hr && about_bank && me.as_ref() != Some(p)).map(|p| (p, who.clone()));
                        let label = format!("{}: {who}", t!("Select this warning", "حدد هذا التنبيه"));
                        view! {
                            <li class=if bad { "warn bad" } else { "warn" } data-testid="issue" data-severity=i.severity.clone()>
                                {if selectable {
                                    view! {
                                        <input
                                            type="checkbox"
                                            class="check"
                                            aria-label=label
                                            prop:checked=move || selected.with(|s| s.contains(&id))
                                            on:change=move |ev| {
                                                let on = event_target_checked(&ev);
                                                let id = id2.clone();
                                                selected.update(|s| {
                                                    s.retain(|x| *x != id);
                                                    if on {
                                                        s.push(id);
                                                    }
                                                });
                                            }
                                        />
                                    }
                                    .into_any()
                                } else if bad {
                                    view! { <Icon name="alert" class="mt-0.5 h-[18px] w-[18px] text-danger"/> }.into_any()
                                } else if i.acknowledged.is_some() {
                                    view! { <Icon name="check" class="mt-0.5 h-[18px] w-[18px] text-ok"/> }.into_any()
                                } else {
                                    view! { <span></span> }.into_any()
                                }}
                                <div class="min-w-0">
                                    {match person {
                                        Some(p) => view! { <a class="reach block font-semibold hover:text-brand hover:underline" href=i18n::href(&format!("/employees/{p}"))>{who}</a> }.into_any(),
                                        None => view! { <span class="block font-semibold">{who}</span> }.into_any(),
                                    }}
                                    {i.employee_no.clone().map(|n| view! { <span class="code">{n}</span> })}
                                </div>
                                <div class="min-w-0">
                                    <p>{i18n::text(&i.message)}</p>
                                    {bank.map(|person| view! {
                                        <button class="btn btn-ghost btn-sm mt-2" data-testid="issue-bank" on:click=move |_| {
                                            bank_for.set(Some(person.clone()));
                                            bank_open.set(true);
                                        }>
                                            <Icon name="bank" class="h-4 w-4"/>
                                            {t!("New bank account", "حساب بنكي جديد")}
                                        </button>
                                    })}
                                    {(!i.reasons.is_empty()).then(|| view! {
                                        <ul class="small muted mt-0.5 space-y-0.5">
                                            {i.reasons.iter().map(|r| view! { <li>{i18n::text(r)}</li> }).collect_view()}
                                        </ul>
                                    })}
                                    {i.acknowledged.as_ref().map(|a| view! {
                                        <p class="small mt-1.5 break-words">
                                            <span class="font-semibold">{a.reason.clone()}</span>
                                            <span class="muted">{format!(" · {} · {}", i18n::text(&a.by), when(&a.at))}</span>
                                        </p>
                                    })}
                                </div>
                                {if i.acknowledged.is_some() {
                                    view! { <span class="chip chip-ok">{t!("Explained", "مشروح")}</span> }.into_any()
                                } else {
                                    view! { <StateChip state=i.severity.clone()/> }.into_any()
                                }}
                            </li>
                        }
                    })
                    .collect_view()}
            </ul>
        </section>
        {hr.then(|| view! { <BankDialog open=bank_open who=bank_for saved=Callback::new(move |()| ctx.detail.refetch())/> })}
        <Modal open=explain title=t!("Explain the selected warnings", "اشرح التنبيهات المحددة") testid="explain-dialog">
            <form class="space-y-4" on:submit=submit>
                <p class="text-sm text-ink-2">{t!("The reason is kept with each warning and shown to the approver and the auditor.", "يُحفظ السبب مع كل تنبيه ويظهر للمعتمد والمدقق.")}</p>
                <label class="block">
                    <span class="label">{t!("Reason", "السبب")}</span>
                    <textarea class="field min-h-24" required minlength="3" maxlength="300" data-testid="explain-reason" prop:value=move || reason.get() on:input=move |ev| reason.set(event_target_value(&ev))></textarea>
                </label>
                <FormError error=error/>
                <div class="foot">
                    <button type="button" class="btn btn-ghost" on:click=move |_| explain.set(false)>{t!("Cancel", "إلغاء")}</button>
                    <button type="submit" class="btn btn-primary" disabled=move || ctx.busy.get().is_some() data-testid="explain-submit">{t!("Save the reason", "احفظ السبب")}</button>
                </div>
            </form>
        </Modal>
    }
}

#[component]
fn WpsFiles(d: api::RunDetail) -> impl IntoView {
    let ctx = expect_context::<RunCtx>();
    let can = d.can.clone();
    let files = d.files.clone();
    let answer_for = RwSignal::new(None::<api::WpsFile>);
    let answer_open = RwSignal::new(false);
    let remake = Callback::new(move |_| {
        let id = ctx.id.get_untracked();
        ctx.act("wps-again", async move { api::post_runs_wps(&id).await }, move |files: Vec<api::WpsFile>| {
            ctx.toasts.ok(counted(files.len(), Counted::RemadeFile));
        });
    });
    let any_confirmed = files.iter().any(|f| f.confirmed_at.is_some());
    view! {
        <section class="sheet pad" data-testid="wps-files">
            <div class="head">
                <div>
                    <h2>{t!("WPS salary files", "ملفات رواتب نظام حماية الأجور")}</h2>
                    <p class="small muted mt-1">{t!("One Salary Information File per branch (establishment), checked field by field before it can be downloaded.", "ملف معلومات رواتب واحد لكل فرع (منشأة)، يُتحقق منه حقلًا حقلًا قبل تنزيله.")}</p>
                </div>
                {(can.wps && !files.is_empty() && !any_confirmed).then(|| view! {
                    <Act name="wps-again" label=t!("Make them again", "أنشئها من جديد") class="btn btn-ghost btn-sm" icon="refresh" action=remake/>
                })}
            </div>
            {if files.is_empty() {
                view! { <p class="muted mt-4">{t!("No salary files yet.", "لا توجد ملفات رواتب بعد.")}</p> }.into_any()
            } else {
                view! {
                    <ul class="rows mt-3">
                        {files
                            .into_iter()
                            .map(|f| {
                                let branch = if i18n::lang() == i18n::Lang::Ar && !f.branch_ar.is_empty() { f.branch_ar.clone() } else { f.branch.clone() };
                                let file = StoredValue::new(f.clone());
                                let download = move |_| {
                                    let f = file.get_value();
                                    leptos::task::spawn_local(async move {
                                        if let Err(e) = api::get_wps_download(&f.id, &f.file_name).await {
                                            ctx.toasts.error(&e);
                                        }
                                    });
                                };
                                let confirmed = f.confirmed_at.is_some();
                                view! {
                                    <li data-testid="wps-file">
                                        <div class="bank-file">
                                            <div class="min-w-0">
                                                <p class="flex flex-wrap items-center gap-2 font-semibold">
                                                    {branch}
                                                    {(f.purpose == "repayment").then(|| view! { <span class="chip chip-info">{t!("Paid again", "إعادة دفع")}</span> })}
                                                </p>
                                                <p class="code break-all" dir="ltr">{f.file_name.clone()}</p>
                                            </div>
                                            <div class="flex flex-wrap items-center gap-2">
                                                {if f.valid {
                                                    view! { <span class="chip chip-ok"><Icon name="check" class="h-3 w-3"/>{t!("Valid", "صحيح")}</span> }.into_any()
                                                } else {
                                                    view! { <span class="chip chip-danger">{counted(f.problems.len(), Counted::Problem)}</span> }.into_any()
                                                }}
                                                {if confirmed {
                                                    view! { <span class={if f.rejected_count > 0 { "chip chip-warn" } else { "chip chip-ok" }}>{answer_of(f.paid_count, f.rejected_count)}</span> }.into_any()
                                                } else {
                                                    view! { <span class="chip chip-warn">{t!("Waiting for the bank", "بانتظار البنك")}</span> }.into_any()
                                                }}
                                            </div>
                                            <div class="bank-sum">
                                                <span class="block font-semibold"><Money raw=f.total.clone()/></span>
                                                <span class="num small muted">{counted_i(f.records, Counted::Salary)}</span>
                                            </div>
                                            <div class="flex flex-wrap items-center gap-2 lg:justify-end">
                                                {f.valid.then(|| view! {
                                                    <button class="btn btn-ghost btn-sm" data-testid="wps-download" on:click=download>
                                                        <Icon name="download" class="h-4 w-4"/>
                                                        {t!("Download", "تنزيل")}
                                                    </button>
                                                })}
                                                {(can.confirm && f.valid && !confirmed).then(|| {
                                                    let f2 = f.clone();
                                                    view! {
                                                        <button class="btn btn-primary btn-sm" data-testid="wps-answer" on:click=move |_| {
                                                            answer_for.set(Some(f2.clone()));
                                                            answer_open.set(true);
                                                        }>
                                                            <Icon name="bank" class="h-4 w-4"/>
                                                            {t!("Import the bank's answer", "استورد رد البنك")}
                                                        </button>
                                                    }
                                                })}
                                            </div>
                                        </div>
                                        {(!f.problems.is_empty()).then(|| view! {
                                            <div class="stop mt-3 overflow-x-auto !text-ink">
                                                <table class="table">
                                                    <thead>
                                                        <tr>
                                                            <th>{t!("Line", "السطر")}</th>
                                                            <th>{t!("Record", "السجل")}</th>
                                                            <th>{t!("Field", "الحقل")}</th>
                                                            <th>{t!("Value", "القيمة")}</th>
                                                            <th>{t!("Problem", "المشكلة")}</th>
                                                        </tr>
                                                    </thead>
                                                    <tbody>
                                                        {f.problems.iter().map(|p| view! {
                                                            <tr>
                                                                <td class="num">{p.line}</td>
                                                                <td class="code">{p.record.clone()}</td>
                                                                <td class="code">{p.field.clone()}</td>
                                                                <td class="code" dir="ltr">{p.value.clone()}</td>
                                                                <td>{i18n::text(&p.message)}</td>
                                                            </tr>
                                                        }).collect_view()}
                                                    </tbody>
                                                </table>
                                            </div>
                                        })}
                                    </li>
                                }
                            })
                            .collect_view()}
                    </ul>
                }
                .into_any()
            }}
        </section>
        <BankAnswer file=answer_for open=answer_open/>
    }
}

/// A file that pays refused salaries again and waits for the bank.
fn repays(f: &api::WpsFile) -> bool {
    f.purpose == "repayment" && f.confirmed_at.is_none()
}

fn count_i(n: usize) -> i32 {
    i32::try_from(n).unwrap_or(i32::MAX)
}

/// "83 paid", "31 paid · 1 rejected".
fn answer_of(paid: i32, refused: i32) -> String {
    let paid = format!("{} {}", fmt::count(paid.into()), t!("paid", "مدفوع"));
    match refused {
        0 => paid,
        n => format!("{paid} · {} {}", fmt::count(n.into()), t!("rejected", "مرفوض")),
    }
}

/// What a confirmation file says before it is imported: how many salaries were paid, and the person id and amount of
/// each one that was not. The API checks the file properly.
fn read_answer(file: &str) -> (usize, Vec<(String, String)>) {
    let mut lines = file.lines();
    let head: Vec<&str> = lines.next().unwrap_or_default().split(',').map(str::trim).collect();
    let at = |name: &str| head.iter().position(|h| h.eq_ignore_ascii_case(name));
    let (Some(person), Some(amount), Some(status)) = (at("person_id"), at("amount"), at("status")) else {
        return (0, Vec::new());
    };
    let mut paid = 0;
    let mut refused = Vec::new();
    for line in lines {
        let cells: Vec<&str> = line.split(',').map(str::trim).collect();
        match cells.get(status) {
            Some(s) if s.eq_ignore_ascii_case("paid") => paid += 1,
            Some(s) if !s.is_empty() => {
                let cell = |i: usize| cells.get(i).copied().unwrap_or_default().to_owned();
                refused.push((cell(person), cell(amount)));
            }
            _ => {}
        }
    }
    (paid, refused)
}

/// The bank's confirmation of a salary file: pasted or picked as a file, or (in the demo) simulated.
#[component]
fn BankAnswer(file: RwSignal<Option<api::WpsFile>>, open: RwSignal<bool>) -> impl IntoView {
    let ctx = expect_context::<RunCtx>();
    let content = RwSignal::new(String::new());
    let value_date = RwSignal::new(fmt::uae_today());
    let refuse = RwSignal::new(String::new());
    let error = RwSignal::new(None::<ApiError>);
    let busy = RwSignal::new(false);
    // Another file: the answer (and the refusal) of the last one must not wait here.
    on_open(open, move || {
        content.set(String::new());
        refuse.set(String::new());
        error.set(None);
    });

    // Who stands in this file, by name. A file of refused salaries holds only a few, and the API does not say who.
    let people = Memo::new(move |_| {
        let Some(f) = file.get().filter(|f| f.purpose != "repayment") else { return Vec::new() };
        let Some(Ok(rows)) = ctx.slips.get() else { return Vec::new() };
        let mut people: Vec<(String, String)> = rows
            .into_iter()
            .filter(|r| r.branch.en == f.branch && !is_zero(&r.net))
            .map(|r| (r.employee_id, format!("{} · {}", i18n::text(&r.name), r.employee_no)))
            .collect();
        people.sort_by(|a, b| a.1.cmp(&b.1));
        people
    });

    let simulate = move |_| {
        let Some(f) = file.get_untracked() else { return };
        let (value_date, refuse) = (value_date.get_untracked(), refuse.get_untracked());
        if busy.get_untracked() {
            return;
        }
        busy.set(true);
        error.set(None);
        leptos::task::spawn_local(async move {
            // The bank knows people by the number of their work permit, not by their name.
            let rejected = match refuse.as_str() {
                "" => Ok(Vec::new()),
                id => api::get_employees_one(id).await.map(|e| vec![e.person_id]),
            };
            let answer = match rejected {
                Ok(rejected) => api::post_wps_simulate(&f.id, &api::Simulate { value_date, rejected }).await,
                Err(e) => Err(e),
            };
            match answer {
                Ok(a) => content.set(a.content),
                Err(e) => error.set(Some(e)),
            }
            busy.set(false);
        });
    };
    let pick = move |ev: leptos::ev::Event| {
        use wasm_bindgen::JsCast;
        let input = ev.target().and_then(|t| t.dyn_into::<web_sys::HtmlInputElement>().ok());
        let file = input.as_ref().and_then(|i| i.files()).and_then(|l| l.get(0));
        // Emptied, so that the same file, corrected, can be picked again.
        if let Some(i) = input {
            i.set_value("");
        }
        if let Some(file) = file {
            leptos::task::spawn_local(async move {
                match crate::dom::read_file(file).await {
                    Ok(text) => content.set(text),
                    Err(_) => ctx.toasts.fail(t!("The file cannot be read as text.", "تعذرت قراءة الملف كنص.")),
                }
            });
        }
    };
    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let Some(f) = file.get_untracked() else { return };
        let request = api::Confirmation { content: content.get_untracked() };
        if busy.get_untracked() {
            return;
        }
        busy.set(true);
        error.set(None);
        leptos::task::spawn_local(async move {
            match api::post_wps_confirmation(&f.id, &request).await {
                Ok(c) => {
                    open.set(false);
                    content.set(String::new());
                    ctx.toasts.ok(format!("{} · {}", answer_of(c.paid, c.rejected), day(&c.value_date)));
                    ctx.detail.refetch();
                }
                Err(e) => error.set(Some(e)),
            }
            busy.set(false);
        });
    };
    view! {
        <Modal open=open title=t!("The bank's answer", "رد البنك") wide=true testid="bank-dialog">
            <form class="space-y-4" on:submit=submit>
                <p class="text-sm text-ink-2">
                    {t!("Paste the confirmation file the bank sent for this salary file, or pick it. In the demo you can let the bank answer.", "الصق ملف التأكيد الذي أرسله البنك لملف الرواتب هذا أو اختره. في العرض التجريبي يمكنك جعل البنك يرد.")}
                </p>
                <div class="rounded-md border-2 border-dotted border-line-2 p-4">
                    <p class="font-semibold">{t!("Demo: simulate the bank", "عرض تجريبي: محاكاة البنك")}</p>
                    <div class="mt-3 grid gap-3 sm:grid-cols-[10rem_1fr_auto] sm:items-end">
                        <label class="block">
                            <span class="label">{t!("Value date", "تاريخ القيمة")}</span>
                            <input class="field" type="date" data-testid="bank-date" prop:value=move || value_date.get() on:input=move |ev| value_date.set(event_target_value(&ev))/>
                        </label>
                        {move || (!people.with(Vec::is_empty)).then(|| view! {
                            <label class="block min-w-0">
                                <span class="label">{t!("Reject one salary", "ارفض راتبًا واحدًا")}</span>
                                <select class="field" data-testid="bank-refuse" on:change=move |ev| refuse.set(event_target_value(&ev))>
                                    <option value="">{t!("No, pay everybody", "لا، ادفع للجميع")}</option>
                                    {people.get().into_iter().map(|(id, name)| view! { <option value=id>{name}</option> }).collect_view()}
                                </select>
                            </label>
                        })}
                        <button type="button" class="btn btn-ghost" disabled=move || busy.get() data-testid="bank-simulate" on:click=simulate>
                            {t!("Let the bank answer", "دع البنك يرد")}
                        </button>
                    </div>
                </div>
                <label class="block">
                    <span class="label">{t!("Confirmation file", "ملف التأكيد")}</span>
                    <textarea class="field min-h-36 code whitespace-pre" wrap="off" dir="ltr" required data-testid="bank-content" prop:value=move || content.get() on:input=move |ev| content.set(event_target_value(&ev))></textarea>
                </label>
                {move || {
                    let (paid, refused) = content.with(|c| read_answer(c));
                    let class = if refused.is_empty() { "small font-semibold text-ok" } else { "note small" };
                    let says = answer_of(count_i(paid), count_i(refused.len()));
                    (paid + refused.len() > 0).then(|| view! {
                        <div class=class role="status" data-testid="bank-reads">
                            <p>{format!("{}: {says}", t!("This file says", "يقول هذا الملف"))}</p>
                            {refused.into_iter().take(5).map(|(person, amount)| view! {
                                <p class="flex flex-wrap gap-x-3"><span class="code" dir="ltr">{person}</span><Money raw=amount/></p>
                            }).collect_view()}
                        </div>
                    })
                }}
                <input type="file" accept=".txt,.csv,.sif,text/plain" class="block text-sm text-ink-2" aria-label=t!("Pick the confirmation file", "اختر ملف التأكيد") on:change=pick/>
                <FormError error=error/>
                <div class="foot">
                    <button type="button" class="btn btn-ghost" on:click=move |_| open.set(false)>{t!("Cancel", "إلغاء")}</button>
                    <button type="submit" class="btn btn-primary" disabled=move || busy.get() || content.with(String::is_empty) data-testid="bank-import">{t!("Import", "استورد")}</button>
                </div>
            </form>
        </Modal>
    }
}

/// How many payslips show before somebody asks for all of them.
const FIRST_ROWS: usize = 25;

/// Every payslip of the month with its change against last month, biggest changes first.
#[component]
fn Payslips() -> impl IntoView {
    let ctx = expect_context::<RunCtx>();
    let search = RwSignal::new(String::new());
    let by_change = RwSignal::new(true);
    let all = RwSignal::new(false);
    view! {
        <section class="sheet pad" data-testid="payslips">
            <div class="head">
                <div>
                    <h2>{t!("Payslips and changes", "القسائم والتغييرات")}</h2>
                    <p class="small muted mt-1">{t!("Open any payslip to see how each number was worked out.", "افتح أي قسيمة لترى كيف احتُسب كل رقم.")}</p>
                </div>
                <div class="flex w-full flex-wrap items-center gap-2 sm:w-auto">
                    <button class="btn btn-ghost btn-sm" on:click=move |_| by_change.update(|b| *b = !*b)>
                        <Icon name="sort" class="h-4 w-4"/>
                        {move || if by_change.get() { t!("Biggest changes first", "الأكبر تغيرًا أولًا") } else { t!("By number", "حسب الرقم") }}
                    </button>
                    <SearchField
                        value=search
                        placeholder=t!("Name or number", "الاسم أو الرقم")
                        label=t!("Find a payslip", "ابحث عن قسيمة")
                        testid="payslip-search"
                        class="field-sm w-full sm:w-56"
                    />
                </div>
            </div>
            {move || match ctx.slips.get() {
                None => view! { <SkeletonRows rows=5/> }.into_any(),
                Some(Err(e)) => view! { <div class="mt-4"><ErrorPanel error=e retry=Callback::new(move |_| ctx.slips.refetch())/></div> }.into_any(),
                Some(Ok(rows)) if rows.is_empty() => view! {
                    <div class="mt-4"><Empty title=t!("No payslips yet", "لا توجد قسائم بعد") body=t!("They appear once the month is calculated.", "تظهر بعد احتساب الشهر.") icon="file"/></div>
                }.into_any(),
                Some(Ok(rows)) => {
                    let q = search.get().trim().to_lowercase();
                    let mut rows: Vec<_> = rows
                        .into_iter()
                        .filter(|r| q.is_empty() || r.employee_no.to_lowercase().contains(&q) || r.name.en.to_lowercase().contains(&q) || r.name.ar.contains(&q))
                        .collect();
                    if by_change.get() {
                        rows.sort_by(|a, b| {
                            let ca = a.previous_net.as_deref().and_then(|p| change(&a.net, p)).map(f64::abs).unwrap_or(f64::INFINITY);
                            let cb = b.previous_net.as_deref().and_then(|p| change(&b.net, p)).map(f64::abs).unwrap_or(f64::INFINITY);
                            cb.total_cmp(&ca).then_with(|| a.employee_no.cmp(&b.employee_no))
                        });
                    } else {
                        rows.sort_by(|a, b| a.employee_no.cmp(&b.employee_no));
                    }
                    let count = rows.len();
                    let issues = ctx.detail.get().and_then(Result::ok).map(|d| d.issues).unwrap_or_default();
                    // The biggest changes are what a reviewer reads; the rest is one click away. A search shows all it finds.
                    let short = !all.get() && q.is_empty() && count > FIRST_ROWS + 5;
                    if short {
                        rows.truncate(FIRST_ROWS);
                    }
                    view! {
                        <div class="only-wide mt-3 flex justify-end">
                            <Key parts=vec![Part::Basic, Part::Allowances, Part::Overtime, Part::Once, Part::Off]/>
                        </div>
                        <table class="table mt-1">
                            <thead>
                                <tr>
                                    <th>{t!("Employee", "الموظف")}</th>
                                    <th class="only-wide">{t!("Made of", "يتكون من")}</th>
                                    <th class="end no-phone">{t!("Gross", "الإجمالي")}</th>
                                    <th class="end only-wide">{t!("Deductions", "الاستقطاعات")}</th>
                                    <th class="end">{t!("Net", "الصافي")}</th>
                                    <th class="end only-wide">{t!("Last month", "الشهر الماضي")}</th>
                                    <th class="end">{t!("Change", "التغير")}</th>
                                </tr>
                            </thead>
                            <tbody>
                                {rows.into_iter().map(|r| {
                                    let href = i18n::href(&format!("/payslips/{}", r.id));
                                    let name = i18n::text(&r.name);
                                    let pct = r.previous_net.as_deref().and_then(|p| change(&r.net, p));
                                    let flag = pct.is_some_and(|p| p.abs() >= 10.0) || r.previous_net.is_none();
                                    view! {
                                        <tr data-testid="payslip-row">
                                            <td>
                                                <span class="person">
                                                    <span class="no-phone"><Face name=i18n::text(&r.name)/></span>
                                                    <span>
                                                        <a class="reach block font-semibold hover:text-brand hover:underline" href=href>{name}</a>
                                                        <small class="flex flex-wrap items-center gap-x-2 gap-y-1">
                                                            <span><span class="code">{r.employee_no.clone()}</span><span class="only-wide">{format!(" · {}", i18n::text(&r.department))}</span></span>
                                                            {(r.issues > 0).then(|| {
                                                                let open = still_open(&issues, &r.employee_id);
                                                                if open > 0 {
                                                                    view! { <span class="chip chip-warn">{format!("{open} {}", t!("to look at", "للمراجعة"))}</span> }
                                                                } else {
                                                                    view! { <span class="chip">{t!("Explained", "مشروح").to_owned()}</span> }
                                                                }
                                                            })}
                                                        </small>
                                                    </span>
                                                </span>
                                            </td>
                                            <td class="only-wide w-60"><PayRibbon parts=ribbon::of_row(&r) height=12/></td>
                                            <td class="end no-phone"><Bare raw=r.gross.clone()/></td>
                                            <td class="end only-wide"><Bare raw=r.deductions.clone()/></td>
                                            <td class="end font-semibold"><Bare raw=r.net.clone()/></td>
                                            <td class="end only-wide muted">{r.previous_net.as_deref().map(|v| view! { <Bare raw=v/> }.into_any()).unwrap_or_else(|| "—".into_any())}</td>
                                            <td class="end">
                                                <span class=if flag { "chip chip-warn num" } else { "chip num" }>
                                                    {match pct {
                                                        Some(p) => format!("\u{2066}{}\u{2069}", change_label(p)),
                                                        // Nothing was paid last month: there is no percentage of it.
                                                        None if r.previous_net.is_some() => "—".to_owned(),
                                                        None => t!("New", "جديد").to_owned(),
                                                    }}
                                                </span>
                                            </td>
                                        </tr>
                                    }
                                }).collect_view()}
                            </tbody>
                        </table>
                        {short.then(|| view! {
                            <button class="btn btn-ghost mt-4 w-full" data-testid="payslips-all" on:click=move |_| all.set(true)>
                                {format!("{} {}", t!("Show all", "أظهر الكل:"), counted(count, Counted::Payslip))}
                            </button>
                        })}
                        <p class="small muted mt-4">{counted(count, Counted::Payslip)} " · " {t!("Amounts in dirhams (AED).", "المبالغ بالدرهم الإماراتي.")}</p>
                    }.into_any()
                }
            }}
        </section>
    }
}

#[component]
fn Timeline(d: api::RunDetail) -> impl IntoView {
    let names = [
        ("created", t!("Opened", "فُتح")),
        ("calculated", t!("Calculated", "احتُسب")),
        ("submitted", t!("Sent for approval", "أُرسل للاعتماد")),
        ("approved", t!("Approved", "اعتُمد")),
        ("paid", t!("Paid", "دُفع")),
        ("locked", t!("Locked", "أُقفل")),
    ];
    let rows: Vec<(String, String, String)> =
        names.iter().filter_map(|(key, label)| stamp(&d, key).map(|(by, at)| ((*label).to_owned(), by, at))).collect();
    view! {
        <section class="sheet pad" data-testid="timeline">
            <h2>{t!("History of the month", "سجل الشهر")}</h2>
            <ol class="rows-dotted mt-2">
                {rows.into_iter().map(|(label, by, at)| view! {
                    <li class="grid grid-cols-[7.5rem_minmax(0,1fr)] items-baseline gap-x-5 gap-y-0.5 sm:flex">
                        <span class="font-semibold sm:w-40">{label}</span>
                        <span class="muted">{by}</span>
                        <span class="num muted max-sm:col-start-2 sm:ms-auto">{at}</span>
                    </li>
                }).collect_view()}
            </ol>
        </section>
    }
}

/// One amount of a sum, with a line below it.
#[component]
pub fn Figure(
    label: &'static str,
    #[prop(into)] raw: String,
    #[prop(optional_no_strip)] hint: Option<String>,
    #[prop(optional)] class: &'static str,
) -> impl IntoView {
    view! {
        <dl class=class>
            <dt>{label}</dt>
            <dd><Money raw=raw/><small>{hint}</small></dd>
        </dl>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_answer_of_the_bank_is_read_before_it_is_imported() {
        let file = "person_id,iban,amount,status,value_date,bank_reference\n\
                    10004250055433,AE77,6540.32,PAID,2026-12-23,W1\n\
                    10004250087109,AE36,26894.00,REJECTED,2026-12-23,W2\n\n";
        assert_eq!(read_answer(file), (1, vec![("10004250087109".to_owned(), "26894.00".to_owned())]));
        assert_eq!(read_answer("something else"), (0, vec![]));
        assert_eq!(answer_of(83, 0), "83 paid");
        assert_eq!(answer_of(31, 1), "31 paid · 1 rejected");
    }

    #[test]
    fn changes_are_percentages_of_last_month() {
        assert_eq!(change("110.00", "100.00").map(|p| (p * 10.0).round() / 10.0), Some(10.0));
        assert_eq!(change("90", "100"), Some(-10.0));
        assert_eq!(change("90", "0.00"), None);
        assert_eq!(change_label(12.345), "+12.3%");
        assert_eq!(change_label(-3.0), "−3.0%");
        assert_eq!(change_label(0.0), "0.0%");
    }
}
