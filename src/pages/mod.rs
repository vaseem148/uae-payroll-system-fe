//! The pages, one module each, and what they share: loading states, address parameters, waiting for jobs.

pub mod about;
pub mod ask_leave;
pub mod audit;
pub mod bank;
pub mod dashboard;
pub mod employee;
pub mod employees;
pub mod eos;
pub mod imports;
pub mod leave;
pub mod login;
pub mod payslip;
pub mod portal;
pub mod reports;
pub mod run;
pub mod runs;

use crate::api::{self, ApiError};
use crate::app::BareFrame;
use crate::i18n::{self, Lang};
use crate::t;
use crate::ui::{Empty, ErrorPanel, Skeleton, Stamp};
use futures::channel::oneshot;
use leptos::prelude::*;
use leptos_router::hooks::{use_location, use_params_map, use_query_map};

/// What a page loads: nothing yet, the value, or why it could not be loaded.
///
/// It is made for pages whose question changes (a filter, a month, another person): each question is asked at once,
/// only the answer to the last one counts, however late the others arrive, and the answer to an old question does not
/// stay on the page under the new one. A `LocalResource` asks one after the other and keeps showing the old answer
/// meanwhile: with a slow connection, one person's pay under the name of another.
pub struct Loaded<T: Send + Sync + 'static> {
    value: RwSignal<Option<Result<T, ApiError>>>,
    again: RwSignal<u32>,
    /// Who waits until the page shows the last answer ([`Loaded::reload`]).
    waiting: StoredValue<Vec<oneshot::Sender<()>>, LocalStorage>,
}

impl<T: Send + Sync + 'static> Clone for Loaded<T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T: Send + Sync + 'static> Copy for Loaded<T> {}

/// How long an old answer may stay while the new one is on its way: fast answers replace it without a flicker.
const GRACE_MS: u32 = 150;

impl<T: Clone + Send + Sync + 'static> Loaded<T> {
    /// `ask` makes the request; the signals it reads before it returns the future are the question.
    pub fn new<F, Fut>(ask: F) -> Self
    where
        F: Fn() -> Fut + 'static,
        Fut: Future<Output = Result<T, ApiError>> + 'static,
    {
        let value = RwSignal::new(None);
        let again = RwSignal::new(0_u32);
        let turns = StoredValue::new(Turns::default());
        let waiting = StoredValue::new_local(Vec::<oneshot::Sender<()>>::new());
        Effect::new(move |before: Option<u32>| {
            let now = again.get();
            let answer = ask();
            let Some(mine) = turns.try_update_value(Turns::ask) else { return now };
            let same_question = before.is_none_or(|b| b != now);
            if value.with_untracked(|v| matches!(v, Some(Err(_)))) {
                value.set(None);
            } else if !same_question {
                leptos::task::spawn_local(async move {
                    gloo_timers::future::TimeoutFuture::new(GRACE_MS).await;
                    if turns.try_get_value().is_some_and(|t| t.open(mine)) {
                        value.set(None);
                    }
                });
            }
            leptos::task::spawn_local(async move {
                let answer = answer.await;
                if turns.try_update_value(|t| t.answer(mine)) == Some(true) {
                    value.set(Some(answer));
                    for waits in waiting.try_update_value(std::mem::take).unwrap_or_default() {
                        let _ = waits.send(());
                    }
                }
            });
            now
        });
        Self { value, again, waiting }
    }

    pub fn get(&self) -> Option<Result<T, ApiError>> {
        self.value.get()
    }

    /// Asks the same question again; the old answer stays until the new one is there. Does nothing when the page was
    /// left meanwhile.
    pub fn refetch(&self) {
        self.again.try_update(|n| *n += 1);
    }

    /// [`Loaded::refetch`], and waits until the answer is there (or the page was left): the button that changed
    /// something stays off until the page shows it.
    pub async fn reload(self) {
        let (shown, wait) = oneshot::channel();
        if self.waiting.try_update_value(|w| w.push(shown)).is_some() {
            self.refetch();
            let _ = wait.await;
        }
    }
}

/// Which question was asked last, and which one the page shows the answer to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Turns {
    asked: u32,
    answered: u32,
}

impl Turns {
    fn ask(&mut self) -> u32 {
        self.asked += 1;
        self.asked
    }

    /// Takes an answer: only the one to the last question counts.
    fn answer(&mut self, turn: u32) -> bool {
        let last = turn == self.asked;
        if last {
            self.answered = turn;
        }
        last
    }

    /// Whether this is the last question and still without an answer.
    fn open(&self, turn: u32) -> bool {
        turn == self.asked && turn != self.answered
    }
}

/// A loaded value: grey shapes while it loads, the error with a retry if it failed, the page when it came.
pub fn show<T, V>(res: Loaded<T>, rows: usize, page: impl Fn(T) -> V + Send + Sync + 'static) -> impl IntoView
where
    T: Clone + Send + Sync + 'static,
    V: IntoView + 'static,
{
    move || match res.get() {
        None => view! { <Skeleton rows=rows/> }.into_any(),
        Some(Err(e)) => view! { <ErrorPanel error=e retry=Callback::new(move |_| res.refetch())/> }.into_any(),
        Some(Ok(v)) => page(v).into_any(),
    }
}

/// A parameter of the address (`/runs/:id`).
pub fn param(name: &'static str) -> Memo<String> {
    let params = use_params_map();
    Memo::new(move |_| params.with(|p| p.get(name).unwrap_or_default()))
}

/// A value of the query string (`?tab=cost`).
pub fn query(name: &'static str) -> Memo<String> {
    let q = use_query_map();
    Memo::new(move |_| q.with(|q| q.get(name).unwrap_or_default()))
}

/// Waits for a background job of the API (a PDF, an import) and returns its result.
pub async fn wait_for_job(job_id: &str) -> Result<serde_json::Value, ApiError> {
    for _ in 0..20 {
        let job = api::get_jobs_one(job_id, &api::GetJobsOneQuery { wait: Some(10) }).await?;
        match job.status.as_str() {
            "done" => return Ok(job.result.unwrap_or(serde_json::Value::Null)),
            "failed" => {
                return Err(ApiError::Problem(api::Problem {
                    status: 500,
                    code: "job_failed".into(),
                    detail: job.error,
                    ..Default::default()
                }));
            }
            _ => gloo_timers::future::TimeoutFuture::new(500).await,
        }
    }
    Err(ApiError::Problem(api::Problem { status: 504, code: "job_slow".into(), ..Default::default() }))
}

/// Asks for a document (payslip PDF, salary certificate, transfer letter), waits for it and saves it.
pub async fn make_document(request: api::DocumentRequest) -> Result<String, ApiError> {
    let started = api::post_documents(&request).await?;
    let result = wait_for_job(&started.job_id).await?;
    let id = result.get("document_id").and_then(|v| v.as_str()).unwrap_or_default().to_owned();
    let name = result.get("file_name").and_then(|v| v.as_str()).unwrap_or("document.pdf").to_owned();
    if id.is_empty() {
        return Err(ApiError::Decode("the job gave no document".into()));
    }
    api::get_documents_one(&id, &name).await?;
    Ok(name)
}

pub fn kind_label(k: api::Kind) -> &'static str {
    match k {
        api::Kind::Payslip => t!("Payslip", "قسيمة الراتب"),
        api::Kind::SalaryCertificate => t!("Salary certificate", "شهادة راتب"),
        api::Kind::SalaryTransferLetter => t!("Salary transfer letter", "خطاب تحويل الراتب"),
    }
}

pub fn leave_kind(k: api::LeaveKind) -> &'static str {
    match k {
        api::LeaveKind::Annual => t!("Annual leave", "إجازة سنوية"),
        api::LeaveKind::Sick => t!("Sick leave", "إجازة مرضية"),
        api::LeaveKind::Maternity => t!("Maternity leave", "إجازة أمومة"),
        api::LeaveKind::Parental => t!("Parental leave", "إجازة والدية"),
        api::LeaveKind::Bereavement => t!("Bereavement leave", "إجازة حداد"),
        api::LeaveKind::Study => t!("Study leave", "إجازة دراسية"),
        api::LeaveKind::Unpaid => t!("Unpaid leave", "إجازة بدون راتب"),
    }
}

/// Whole days between two "YYYY-MM-DD" days, both counted (calendar days).
pub fn days_between(from: &str, to: &str) -> Option<i64> {
    let a = crate::format::ymd(from)?;
    let b = crate::format::ymd(to)?;
    Some(day_number(b) - day_number(a) + 1)
}

/// Days since 1970-01-01 of a date (proleptic Gregorian).
pub fn day_number((y, m, d): (i32, u32, u32)) -> i64 {
    let y = i64::from(y) - i64::from(m <= 2);
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (i64::from(m) + 9) % 12;
    let doy = (153 * mp + 2) / 5 + i64::from(d) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// The day so many days after another one ("2026-12-23", 9 -> "2027-01-01").
pub fn shift_day(day: &str, by: i64) -> Option<String> {
    let days = day_number(crate::format::ymd(day)?) + by + 719_468;
    let era = days.div_euclid(146_097);
    let doe = days.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    Some(format!("{:04}-{m:02}-{d:02}", yoe + era * 400 + i64::from(m <= 2)))
}

/// The weekday of a date, 0 = Monday.
pub fn weekday(date: (i32, u32, u32)) -> u32 {
    // 1970-01-01 was a Thursday (3).
    u32::try_from((day_number(date) + 3).rem_euclid(7)).unwrap_or(0)
}

/// The month after "YYYY-MM" ("2026-12" -> "2027-01").
pub fn next_period(p: &str) -> String {
    shift_period(p, 1)
}

pub fn shift_period(p: &str, by: i32) -> String {
    let y: i32 = p.get(..4).and_then(|s| s.parse().ok()).unwrap_or(2026);
    let m: i32 = p.get(5..7).and_then(|s| s.parse().ok()).unwrap_or(1);
    let total = y * 12 + (m - 1) + by;
    format!("{:04}-{:02}", total.div_euclid(12), total.rem_euclid(12) + 1)
}

#[component]
pub fn NotFound() -> impl IntoView {
    let location = use_location();
    let lang = Lang::of_path(&location.pathname.get_untracked());
    i18n::set_lang(lang);
    crate::dom::set_lang(lang.code(), lang.dir());
    crate::ui::dom_title(t!("Not found", "غير موجود"));
    view! {
        <BareFrame>
            <main id="main" class="desk">
                <div class="sheet sheet-out pad mx-auto w-full max-w-2xl text-center" data-testid="not-found">
                    <Stamp text="404" class="mb-5"/>
                    <Empty
                        title=t!("There is no page at this address", "لا توجد صفحة بهذا العنوان")
                        body=t!("The link may be old, or the address has a typo.", "ربما يكون الرابط قديمًا، أو في العنوان خطأ.")
                        icon="search"
                    >
                        <a class="btn btn-primary" href=i18n::href("/")>{t!("Go to the start", "اذهب إلى البداية")}</a>
                    </Empty>
                </div>
            </main>
        </BareFrame>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calendar_arithmetic() {
        assert_eq!(day_number((1970, 1, 1)), 0);
        assert_eq!(day_number((2000, 3, 1)), 11_017);
        assert_eq!(days_between("2026-12-01", "2026-12-31"), Some(31));
        assert_eq!(days_between("2024-02-28", "2024-03-01"), Some(3));
        assert_eq!(days_between("2026-12-14", "2026-12-14"), Some(1));
        // 2026-12-22 is a Tuesday, 2027-01-01 a Friday.
        assert_eq!(weekday((2026, 12, 22)), 1);
        assert_eq!(weekday((2027, 1, 1)), 4);
        assert_eq!(shift_day("2026-12-23", 9).as_deref(), Some("2027-01-01"));
        assert_eq!(shift_day("2028-03-01", -1).as_deref(), Some("2028-02-29"));
        assert_eq!(shift_day("2026-12-23", -365).as_deref(), Some("2025-12-23"));
        assert_eq!(shift_day("no day", 1), None);
        for by in -800..800 {
            let there = shift_day("2026-12-23", by).unwrap_or_default();
            assert_eq!(shift_day(&there, -by).as_deref(), Some("2026-12-23"), "{by}: {there}");
        }
    }

    #[test]
    fn only_the_answer_to_the_last_question_counts() {
        let mut t = Turns::default();
        let slow = t.ask();
        let fast = t.ask();
        assert!(!t.open(slow) && t.open(fast));
        assert!(t.answer(fast), "the newer answer is taken");
        assert!(!t.answer(slow), "the older one comes later and is dropped");
        assert!(!t.open(fast), "answered in time: the page does not go blank");
        let again = t.ask();
        assert!(t.open(again) && !t.answer(fast));
    }

    #[test]
    fn months_roll_over_the_year() {
        assert_eq!(next_period("2026-12"), "2027-01");
        assert_eq!(shift_period("2027-01", -1), "2026-12");
        assert_eq!(shift_period("2026-05", -14), "2025-03");
    }
}
