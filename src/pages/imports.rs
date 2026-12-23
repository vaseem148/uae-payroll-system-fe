//! CSV imports of hours and pay items. A file is checked as a whole: either every row goes in, or none does and each
//! problem is listed with its line and column.

use super::{Loaded, wait_for_job};
use crate::api::{self, ApiError};
use crate::app::{NotAllowed, allowed};
use crate::format as fmt;
use crate::i18n;
use crate::plural::{Counted, counted, counted_i};
use crate::session::{Area, use_session};
use crate::t;
use crate::ui::{Empty, ErrorPanel, FormError, Icon, PageHeader, SkeletonRows, Spinner, StateChip, use_toasts, when};
use leptos::prelude::*;
use wasm_bindgen::JsCast;

pub const TIME_HEADER: &str = "employee_no,date,kind,hours,note";
pub const ITEMS_HEADER: &str = "employee_no,period,category,label,amount,label_ar";

/// A small file that shows the columns, for the month given ("YYYY-MM").
pub fn sample(kind: api::ImportKind, month: &str) -> String {
    match kind {
        api::ImportKind::Time => format!(
            "{TIME_HEADER}\nQEF1001,{month}-08,overtime,3,Pump room handover\nQEF1002,{month}-09,night_overtime,2.5,Chiller repair\nQEF1003,{month}-12,rest_day,8,\n"
        ),
        api::ImportKind::Items => {
            format!(
                "{ITEMS_HEADER}\nQEF1001,{month},bonus,Project completion bonus,1500.00,\nQEF1004,{month},fine,Late site report,50.00,\n"
            )
        }
    }
}

/// Lines with content after the header.
pub fn data_rows(content: &str) -> usize {
    content.lines().skip(1).filter(|l| !l.trim().is_empty()).count()
}

fn import_kind(k: &str) -> &'static str {
    match k {
        "time" => t!("Hours", "الساعات"),
        "items" => t!("Pay items", "بنود الراتب"),
        _ => t!("Import", "استيراد"),
    }
}

#[component]
pub fn Imports() -> impl IntoView {
    if !allowed(Area::Imports) {
        return view! { <NotAllowed/> }.into_any();
    }
    let session = use_session();
    let hr = session.is(api::Role::Hr);
    let list: Loaded<Vec<api::ImportView>> = Loaded::new(api::get_imports);
    let reload = Callback::new(move |_| list.refetch());
    view! {
        <div class="sheet pad !pb-5 dotted-bottom ask">
            <PageHeader
                title=t!("Imports", "الاستيراد").to_owned()
                subtitle=t!("Hours and pay items from a CSV file. A file goes in whole or not at all; every problem is shown with its line.", "الساعات وبنود الراتب من ملف CSV. يدخل الملف كاملًا أو لا يدخل؛ وتظهر كل مشكلة مع رقم سطرها.")
            />
        </div>
        {hr.then(|| view! { <Upload reload=reload/> })}
        <section class="sheet pad">
            <h2>{t!("Last imports", "آخر عمليات الاستيراد")}</h2>
            {move || match list.get() {
                None => view! { <SkeletonRows rows=4/> }.into_any(),
                Some(Err(e)) => view! { <div class="mt-4"><ErrorPanel error=e retry=reload/></div> }.into_any(),
                Some(Ok(items)) if items.is_empty() => view! { <div class="mt-4"><Empty title=t!("No imports yet", "لا توجد عمليات استيراد بعد") icon="upload"/></div> }.into_any(),
                Some(Ok(items)) => view! {
                    <ul class="rows mt-2">
                        {items.into_iter().map(|i| view! { <ImportItem i=i/> }).collect_view()}
                    </ul>
                }.into_any(),
            }}
        </section>
    }
    .into_any()
}

/// How many problems a file has. The API lists the first 500 and says in a last line (row 0, column "file") how many
/// more there are.
fn problem_count(problems: &[api::RowProblem]) -> usize {
    let more = problems
        .last()
        .filter(|p| p.row == 0 && problems.len() > 1)
        .and_then(|p| p.message.en.strip_prefix("And ")?.strip_suffix(" more problems.")?.parse::<usize>().ok());
    more.map_or(problems.len(), |more| problems.len() - 1 + more)
}

#[component]
fn ImportItem(i: api::ImportView) -> impl IntoView {
    let problems = problem_count(&i.problems);
    let open = problems > 0 && i.status == "rejected";
    // The rows of a rejected file are those that could be read: none of them went in.
    let taken = if i.status == "rejected" {
        t!("nothing was taken in", "لم يُسجل منه شيء").to_owned()
    } else {
        counted_i(i.rows, Counted::Row)
    };
    view! {
        <li data-testid="import-row" data-status=i.status.clone()>
            <details open=open>
                <summary class="flex list-none flex-wrap items-center gap-3">
                    <Icon name="file" class="h-5 w-5 shrink-0 text-brand"/>
                    <div class="min-w-0 flex-1">
                        <p class="break-all font-semibold">{i.file_name.clone()}</p>
                        <p class="small muted">{format!("{} · {} · {taken}", import_kind(&i.kind), when(&i.created_at))}</p>
                    </div>
                    {(problems > 0).then(|| view! { <span class="chip chip-danger">{counted(problems, Counted::Problem)}</span> })}
                    <StateChip state=i.status.clone()/>
                </summary>
                {(i.status == "failed").then(|| view! {
                    <p class="stop small mt-3" data-testid="import-failed">{t!("The server could not finish this file. Nothing of it was posted: send it again.", "لم يتمكن الخادم من إكمال هذا الملف. لم يُسجل منه شيء: أرسله مرة أخرى.")}</p>
                })}
                {(problems > 0).then(|| view! {
                    <div class="stop mt-3 overflow-x-auto !text-ink">
                        <table class="table" data-testid="import-problems">
                            <thead>
                                <tr>
                                    <th>{t!("Line", "السطر")}</th>
                                    <th>{t!("Column", "العمود")}</th>
                                    <th>{t!("Value", "القيمة")}</th>
                                    <th>{t!("Problem", "المشكلة")}</th>
                                </tr>
                            </thead>
                            <tbody>
                                {i.problems.iter().map(|p| view! {
                                    <tr>
                                        <td class="num">{if p.row == 0 { t!("file", "الملف").to_owned() } else { p.row.to_string() }}</td>
                                        <td class="code">{p.column.clone()}</td>
                                        <td class="code" dir="ltr">{p.value.clone()}</td>
                                        <td>{i18n::text(&p.message)}</td>
                                    </tr>
                                }).collect_view()}
                            </tbody>
                        </table>
                    </div>
                })}
            </details>
        </li>
    }
}

#[component]
fn Upload(reload: Callback<()>) -> impl IntoView {
    let toasts = use_toasts();
    let kind = RwSignal::new(api::ImportKind::Time);
    let file = RwSignal::new(None::<(String, String)>);
    let error = RwSignal::new(None::<ApiError>);
    let busy = RwSignal::new(false);
    let month = fmt::uae_today().get(..7).unwrap_or("2026-12").to_owned();
    let month = StoredValue::new(month);
    let pick = move |ev: leptos::ev::Event| {
        let Some(input) = ev.target().and_then(|t| t.dyn_into::<web_sys::HtmlInputElement>().ok()) else { return };
        let Some(f) = input.files().and_then(|l| l.get(0)) else { return };
        // Emptied, so that the same file, corrected, can be picked again.
        input.set_value("");
        let name = f.name();
        error.set(None);
        leptos::task::spawn_local(async move {
            match crate::dom::read_file(f).await {
                Ok(text) => file.set(Some((name, text))),
                Err(_) => {
                    file.set(None);
                    toasts.fail(t!("The file cannot be read as text.", "تعذرت قراءة الملف كنص."));
                }
            }
        });
    };
    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let Some((file_name, content)) = file.get_untracked() else { return };
        let request = api::NewImport { content, file_name, kind: kind.get_untracked() };
        if busy.get_untracked() {
            return;
        }
        busy.set(true);
        error.set(None);
        leptos::task::spawn_local(async move {
            let outcome = async {
                let queued = api::post_imports(&request).await?;
                let result = wait_for_job(&queued.job_id).await?;
                Ok::<_, ApiError>(result.get("status").and_then(|s| s.as_str()) == Some("applied"))
            }
            .await;
            match outcome {
                Ok(applied) => {
                    file.set(None);
                    if applied {
                        toasts.ok(t!("The file is in: calculate the month again.", "سُجل الملف: أعد احتساب الشهر."));
                    } else {
                        toasts.fail(t!(
                            "Nothing was taken in: the problems are listed below.",
                            "لم يُسجل شيء: المشاكل مدرجة أدناه."
                        ));
                    }
                    reload.try_run(());
                }
                Err(e) => {
                    error.set(Some(e));
                    // The file may have arrived all the same: the list below shows how far it got.
                    reload.try_run(());
                }
            }
            busy.set(false);
        });
    };
    let save_sample = move |_| {
        let k = kind.get_untracked();
        let text = sample(k, &month.get_value());
        let name = if k == api::ImportKind::Time { "ratib-hours-sample.csv" } else { "ratib-items-sample.csv" };
        if crate::dom::save_bytes(text.as_bytes(), "text/csv", name).is_err() {
            toasts.fail(t!("The browser did not save the file.", "لم يحفظ المتصفح الملف."));
        }
    };
    view! {
        <div class="sheet parts tear-x lg:grid-cols-[1.25fr_1fr]">
            <form class="piece tear-end pad space-y-4" on:submit=submit data-testid="import-form">
                <h2>{t!("Import a file", "استيراد ملف")}</h2>
                <div class="flex gap-1.5" role="group" aria-label=t!("What the file holds", "محتوى الملف")>
                    {api::ImportKind::ALL.into_iter().map(|k| view! {
                        <button type="button" class="choice" aria-pressed=move || (kind.get() == k).to_string() data-testid=format!("import-kind-{}", k.as_str()) on:click=move |_| kind.set(k)>
                            {import_kind(k.as_str())}
                        </button>
                    }).collect_view()}
                </div>
                <label class="drop">
                    <Icon name="upload" class="h-6 w-6 text-brand"/>
                    {move || match file.get() {
                        Some((name, text)) => view! {
                            <span class="break-all font-semibold" data-testid="import-file">{name}</span>
                            <span class="small muted">{format!("{} {}", counted(data_rows(&text), Counted::Row), t!("after the header", "بعد العنوان"))}</span>
                        }.into_any(),
                        None => view! {
                            <span class="font-semibold">{t!("Choose a CSV file", "اختر ملف CSV")}</span>
                            <span class="small muted">{t!("At most 5,000 rows, UTF-8, comma separated", "بحد أقصى 5,000 سطر، بترميز UTF-8، مفصولة بفواصل")}</span>
                        }.into_any(),
                    }}
                    <input type="file" accept=".csv,text/csv" class="sr-only" data-testid="import-input" on:change=pick/>
                </label>
                <FormError error=error/>
                <button type="submit" class="btn btn-primary" disabled=move || busy.get() || file.get().is_none() data-testid="import-submit">
                    {move || if busy.get() {
                        view! { <Spinner/> }.into_any()
                    } else {
                        view! { <Icon name="upload" class="h-4 w-4"/> }.into_any()
                    }}
                    {move || if busy.get() { t!("Checking the file…", "جارٍ فحص الملف…") } else { t!("Check and import", "افحص واستورد") }}
                </button>
            </form>
            <aside class="piece copy-lilac tear-start pad">
                <h2>{t!("What the file looks like", "شكل الملف")}</h2>
                <p class="mt-1">{t!("The first line names the columns, in this order:", "يحدد السطر الأول الأعمدة بهذا الترتيب:")}</p>
                <pre class="code-block mt-3 !whitespace-pre-wrap" dir="ltr">{move || if kind.get() == api::ImportKind::Time { TIME_HEADER } else { ITEMS_HEADER }}</pre>
                <ul class="mt-3 list-disc space-y-1.5 ps-5">
                    {move || if kind.get() == api::ImportKind::Time {
                        view! {
                            <li>{t!("kind: overtime, night_overtime, rest_day, public_holiday or unpaid_absence", "النوع: overtime أو night_overtime أو rest_day أو public_holiday أو unpaid_absence")}</li>
                            <li>{t!("hours: more than 0 and at most 16 in a day", "الساعات: أكثر من 0 وبحد أقصى 16 في اليوم")}</li>
                            <li>{t!("date: YYYY-MM-DD, in a month that is still open", "التاريخ: YYYY-MM-DD في شهر ما زال مفتوحًا")}</li>
                        }.into_any()
                    } else {
                        view! {
                            <li>{t!("period: YYYY-MM, a month that is still open", "الفترة: YYYY-MM لشهر ما زال مفتوحًا")}</li>
                            <li>{t!("category: bonus, commission, allowance, fine, loan and the like (not advance)", "الفئة: bonus أو commission أو allowance أو fine أو loan وما شابه (وليس advance)")}</li>
                            <li>{t!("amount: up to two decimals, more than 0", "المبلغ: حتى منزلتين عشريتين وأكبر من 0")}</li>
                        }.into_any()
                    }}
                </ul>
                <button type="button" class="btn btn-ghost mt-4" data-testid="import-sample" on:click=save_sample>
                    <Icon name="download" class="h-4 w-4"/>
                    {t!("Save a sample file", "احفظ ملفًا نموذجيًا")}
                </button>
            </aside>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_line_says_how_many_more_problems_there_are() {
        let problem = |row: i64, message: &str| api::RowProblem {
            column: "file".into(),
            message: api::Text { en: message.into(), ar: String::new() },
            row,
            value: String::new(),
        };
        let mut all = vec![problem(1, "Not a number."), problem(2, "Not a number.")];
        assert_eq!(problem_count(&all), 2);
        all.push(problem(0, "And 1200 more problems."));
        assert_eq!(problem_count(&all), 1202);
        assert_eq!(problem_count(&[problem(0, "The file is empty.")]), 1);
        assert_eq!(problem_count(&[]), 0);
    }

    #[test]
    fn samples_have_the_columns_the_api_reads() {
        let time = sample(api::ImportKind::Time, "2026-12");
        assert!(time.starts_with("employee_no,date,kind,hours,note\n"));
        assert_eq!(data_rows(&time), 3);
        let items = sample(api::ImportKind::Items, "2026-12");
        assert!(items.starts_with("employee_no,period,category,label,amount,label_ar\n"));
        assert!(items.contains(",2026-12,bonus,"));
        assert_eq!(data_rows("a,b\n\n1,2\n"), 1);
    }
}
