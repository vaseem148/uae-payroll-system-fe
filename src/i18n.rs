//! English and Arabic. The language comes from the address only: `/ar/...` is Arabic (right to left), everything else
//! is English. The browser's or the device's language is never read, so `/` always opens in English.
//!
//! Texts are written where they are used, as pairs: `t!("Payroll", "الرواتب")`. A test reads every source file and
//! checks each pair (English without Arabic letters, Arabic with them) and that no Arabic text sits anywhere else,
//! apart from the language switch label and the tables of month names and currency in `format.rs`.

use crate::api::{self, ApiError};
use std::cell::Cell;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Lang {
    En,
    Ar,
}

impl Lang {
    pub fn code(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::Ar => "ar",
        }
    }

    pub fn dir(self) -> &'static str {
        match self {
            Self::En => "ltr",
            Self::Ar => "rtl",
        }
    }

    pub fn other(self) -> Self {
        match self {
            Self::En => Self::Ar,
            Self::Ar => Self::En,
        }
    }

    /// The language of an address: `/ar` and `/ar/...` are Arabic, everything else English.
    pub fn of_path(path: &str) -> Self {
        if path == "/ar" || path.starts_with("/ar/") { Self::Ar } else { Self::En }
    }

    /// The label of the switch to this language, written in that language.
    pub fn name(self) -> &'static str {
        match self {
            Self::En => "English",
            Self::Ar => "العربية",
        }
    }

    pub fn api(self) -> api::Lang {
        match self {
            Self::En => api::Lang::En,
            Self::Ar => api::Lang::Ar,
        }
    }
}

thread_local! {
    static LANG: Cell<Lang> = const { Cell::new(Lang::En) };
}

/// The language of the page being shown. Set by the language root of the routes before anything below it is made;
/// switching the language changes the route, so everything below is made again in the new language.
pub fn lang() -> Lang {
    LANG.with(Cell::get)
}

pub fn set_lang(lang: Lang) {
    LANG.with(|l| l.set(lang));
}

pub fn pick(en: &'static str, ar: &'static str) -> &'static str {
    match lang() {
        Lang::En => en,
        Lang::Ar => ar,
    }
}

/// `t!("English", "العربية")`: the text in the language of the page.
#[macro_export]
macro_rules! t {
    ($en:literal, $ar:literal $(,)?) => {
        $crate::i18n::pick($en, $ar)
    };
}

/// A text from the API, which sends both languages.
pub fn text(t: &api::Text) -> String {
    match lang() {
        Lang::En => t.en.clone(),
        Lang::Ar => {
            if t.ar.trim().is_empty() {
                t.en.clone()
            } else {
                crate::format::signs_stay(&t.ar)
            }
        }
    }
}

/// An address inside the app in the language of the page: `/runs` -> `/ar/runs`, `/` -> `/ar`.
pub fn href(path: &str) -> String {
    localize(lang(), path)
}

pub fn localize(lang: Lang, path: &str) -> String {
    match lang {
        Lang::En => {
            if path.is_empty() {
                "/".to_owned()
            } else {
                path.to_owned()
            }
        }
        Lang::Ar => {
            if path == "/" || path.is_empty() {
                "/ar".to_owned()
            } else {
                format!("/ar{path}")
            }
        }
    }
}

/// The address without its language prefix: `/ar/runs` -> `/runs`, `/ar` -> `/`.
pub fn unlocalize(path: &str) -> String {
    match path.strip_prefix("/ar") {
        Some("") => "/".to_owned(),
        Some(rest) if rest.starts_with('/') => rest.to_owned(),
        _ => {
            if path.is_empty() {
                "/".to_owned()
            } else {
                path.to_owned()
            }
        }
    }
}

/// The same page in the other language (the query string is kept).
pub fn switch_href(path: &str, search: &str) -> String {
    let target = Lang::of_path(path).other();
    let base = localize(target, &unlocalize(path));
    if search.is_empty() || search == "?" {
        base
    } else if search.starts_with('?') {
        format!("{base}{search}")
    } else {
        format!("{base}?{search}")
    }
}

/// The names of the fields the API can refuse, so an Arabic page does not show an English field name.
fn field_name(field: &str) -> Option<&'static str> {
    Some(match field {
        "amount" => t!("amount", "المبلغ"),
        "basic" => t!("basic salary", "الراتب الأساسي"),
        "category" => t!("kind", "النوع"),
        "kind" => t!("kind", "النوع"),
        "date" => t!("day", "اليوم"),
        "effective_from" => t!("in force from", "سارية من"),
        "email" => t!("email", "البريد الإلكتروني"),
        "emirates_id" => t!("Emirates ID", "الهوية الإماراتية"),
        "employee_id" => t!("employee", "الموظف"),
        "start_date" => t!("first day", "أول يوم"),
        "end_date" => t!("last day", "آخر يوم"),
        "last_day" => t!("last day", "آخر يوم"),
        "end_period" => t!("last month", "آخر شهر"),
        "start_period" | "period" | "first_period" => t!("month", "الشهر"),
        "gender" => t!("gender", "الجنس"),
        "hours" => t!("hours", "الساعات"),
        "iban" => t!("IBAN", "رقم الآيبان"),
        "instalment" => t!("monthly instalment", "القسط الشهري"),
        "principal" => t!("advance", "السلفة"),
        "name" | "name_en" => t!("name", "الاسم"),
        "name_ar" => t!("Arabic name", "الاسم بالعربية"),
        "nationality" => t!("nationality", "الجنسية"),
        "note" | "unpaid_note" => t!("note", "الملاحظة"),
        "reason" => t!("reason", "السبب"),
        "pension_scheme" => t!("pension scheme", "نظام المعاشات"),
        "person_id" => t!("MOHRE person id", "الرقم الشخصي"),
        "phone" => t!("mobile number", "رقم الجوال"),
        "rest_days" => t!("rest days", "أيام الراحة"),
        "routing_code" => t!("routing code", "رمز التوجيه"),
        "bank_name" => t!("bank name", "اسم البنك"),
        "labour_card_no" => t!("labour card number", "رقم بطاقة العمل"),
        "branch_id" => t!("branch", "الفرع"),
        "department_id" => t!("department", "القسم"),
        "manager_id" => t!("manager", "المدير"),
        "label" | "label_ar" => t!("label", "الوصف"),
        "granted_on" => t!("day it was given", "تاريخ المنح"),
        "value_date" => t!("value date", "تاريخ القيمة"),
        "as_of" | "day" => t!("day", "اليوم"),
        "contract" => t!("contract", "العقد"),
        "housing" => t!("housing allowance", "بدل السكن"),
        "transport" => t!("transport allowance", "بدل المواصلات"),
        "other" => t!("other allowances", "بدلات أخرى"),
        "file_name" => t!("file name", "اسم الملف"),
        "status" => t!("state", "الحالة"),
        "q" => t!("search", "البحث"),
        "query" => t!("address of the page", "عنوان الصفحة"),
        "value" => t!("text", "النص"),
        "from" => t!("from", "من"),
        "to" => t!("until", "إلى"),
        "content" => t!("file content", "محتوى الملف"),
        "rejected" => t!("rejected salaries", "الرواتب المرفوضة"),
        "issues" => t!("warnings", "التنبيهات"),
        "year" => t!("year", "السنة"),
        "join_date" => t!("joining day", "تاريخ الالتحاق"),
        "birth_date" => t!("birth date", "تاريخ الميلاد"),
        "job_title" | "job_title_ar" => t!("job title", "المسمى الوظيفي"),
        _ => return None,
    })
}

/// The row or line problems an answer lists (a bank confirmation that does not match, for example), as short lines:
/// "Line 3 · 10012345678901: No answer for this salary." At most `max`, in the language of the page.
pub fn problem_lines(err: &ApiError, max: usize) -> Vec<String> {
    err.problems()
        .iter()
        .take(max)
        .map(|p| {
            let line = p.get("line").or_else(|| p.get("row")).and_then(serde_json::Value::as_i64).unwrap_or(0);
            let value = p.get("value").and_then(serde_json::Value::as_str).unwrap_or("").trim();
            let message = p
                .get("message")
                .and_then(|m| serde_json::from_value::<api::Text>(m.clone()).ok())
                .map(|m| text(&m))
                .unwrap_or_default();
            let mut head = if line > 0 { format!("{} {line}", t!("Line", "السطر")) } else { String::new() };
            if !value.is_empty() {
                if !head.is_empty() {
                    head.push_str(" · ");
                }
                head.push_str(value);
            }
            if head.is_empty() { message } else { format!("{head}: {message}") }
        })
        .collect()
}

/// What went wrong, in words. English pages show the API's own explanation (`detail`, written for people, with the
/// numbers in it); Arabic pages show the translation of the stable `code`. Unknown codes fall back to a general text
/// with the code, so nothing fails silently.
pub fn problem(err: &ApiError) -> String {
    if lang() == Lang::En
        && let Some(d) = err.detail().filter(|d| !d.trim().is_empty() && err.code() != "decode")
    {
        return d.to_owned();
    }
    let known = match err.code() {
        "offline" => Some(t!(
            "The server cannot be reached. Check your connection and try again.",
            "تعذر الوصول إلى الخادم. تحقق من الاتصال وحاول مرة أخرى."
        )),
        "other_person" => Some(t!(
            "Somebody else signed in on this browser. The page opens again for them; nothing was sent.",
            "سجّل شخص آخر الدخول على هذا المتصفح. ستُفتح الصفحة من جديد له؛ ولم يُرسل شيء."
        )),
        "decode" => Some(t!(
            "The server sent an answer this page does not understand. Reload the page.",
            "أرسل الخادم ردًا لا تفهمه هذه الصفحة. أعد تحميل الصفحة."
        )),
        "unavailable" => Some(t!(
            "The database cannot be reached at the moment. Nothing was changed; try again shortly.",
            "تعذر الوصول إلى قاعدة البيانات حاليًا. لم يتغير شيء؛ حاول مرة أخرى بعد قليل."
        )),
        "timeout" | "http_408" => Some(t!(
            "The server took too long and stopped. Check whether it was saved, then try again.",
            "استغرق الخادم وقتًا طويلًا فتوقف. تحقق مما إذا تم الحفظ، ثم حاول مرة أخرى."
        )),
        "job_slow" => Some(t!(
            "This takes longer than usual. Look again in a minute.",
            "يستغرق هذا وقتًا أطول من المعتاد. تحقق مرة أخرى بعد دقيقة."
        )),
        "method_not_allowed" | "http_405" => Some(t!(
            "This app and its server do not fit together. Reload the page.",
            "لا يتوافق هذا التطبيق مع خادمه. أعد تحميل الصفحة."
        )),
        "no_company" => Some(t!(
            "No company is set up yet. Whoever runs the server does it once.",
            "لم يتم إعداد أي شركة بعد. يقوم مشغل الخادم بذلك مرة واحدة."
        )),
        "internal" | "http_500" | "http_502" | "http_503" | "http_504" => Some(t!(
            "Something went wrong on the server. Try again in a moment.",
            "حدث خطأ في الخادم. حاول مرة أخرى بعد قليل."
        )),
        "unauthorized" | "http_401" => {
            Some(t!("Your session has ended. Please sign in again.", "انتهت الجلسة. يرجى تسجيل الدخول مرة أخرى."))
        }
        "wrong_password" => {
            Some(t!("The email or the password is not right.", "البريد الإلكتروني أو كلمة المرور غير صحيحة."))
        }
        "too_many_attempts" | "http_429" => Some(t!(
            "Too many attempts. Wait a few minutes and try again.",
            "محاولات كثيرة. انتظر بضع دقائق ثم حاول مرة أخرى."
        )),
        "forbidden" | "http_403" => Some(t!("Your role does not allow this.", "لا يسمح دورك بهذا الإجراء.")),
        "immutable" => Some(t!("This record cannot be changed any more.", "لم يعد من الممكن تعديل هذا السجل.")),
        "maker_checker" => Some(t!(
            "Someone else must approve this: you prepared this month or changed its inputs.",
            "يجب أن يعتمد هذا شخص آخر: أنت من أعد هذا الشهر أو غيّر مدخلاته."
        )),
        "own_record" => Some(t!(
            "You cannot change your own pay. Another HR person has to do it.",
            "لا يمكنك تعديل راتبك بنفسك. يجب أن يقوم بذلك موظف موارد بشرية آخر."
        )),
        "not_found" | "http_404" => {
            Some(t!("There is nothing here, or it is not yours to see.", "لا يوجد شيء هنا، أو لا يحق لك الاطلاع عليه."))
        }
        "busy" => Some(t!(
            "Somebody else changed this at the same moment. Try again.",
            "قام شخص آخر بتعديل هذا في اللحظة نفسها. حاول مرة أخرى."
        )),
        "duplicate" => Some(t!("This already exists.", "هذا موجود بالفعل.")),
        "locked" => Some(t!(
            "This payroll month is locked. Corrections go into the next run.",
            "شهر الرواتب هذا مقفل. تدخل التصحيحات في المسير التالي."
        )),
        "wrong_step" => Some(t!(
            "This step is not possible in the run's current state.",
            "هذه الخطوة غير ممكنة في الحالة الحالية للمسير."
        )),
        "stale" => Some(t!(
            "Something changed since the last calculation. Calculate again first.",
            "تغير شيء منذ آخر احتساب. أعد الاحتساب أولًا."
        )),
        "blocking" => Some(t!("An error blocks the run until it is fixed.", "يوجد خطأ يمنع المسير حتى يتم تصحيحه.")),
        "unacknowledged" => Some(t!(
            "Some warnings are not checked yet. Check and explain them first.",
            "هناك تنبيهات لم تتم مراجعتها بعد. راجعها واشرحها أولًا."
        )),
        "in_review" => Some(t!(
            "The run is in review. The approver has to send it back first.",
            "المسير قيد المراجعة. يجب أن يعيده المعتمد أولًا."
        )),
        "run_exists" | "not_next" => Some(t!(
            "There is a run for this month or a later one already.",
            "يوجد مسير لهذا الشهر أو لشهر لاحق بالفعل."
        )),
        "previous_open" => Some(t!(
            "Pay last month's run before you open the next one.",
            "ادفع مسير الشهر الماضي قبل فتح المسير التالي."
        )),
        "run_approved" | "closed_month" => Some(t!(
            "That month is approved or closed. Put the change in the current month.",
            "ذلك الشهر معتمد أو مغلق. أدخل التعديل في الشهر الحالي."
        )),
        "no_run" => Some(t!("There is no run for that month.", "لا يوجد مسير لذلك الشهر.")),
        "not_approved" => Some(t!("This needs an approved run.", "يتطلب هذا مسيرًا معتمدًا.")),
        "no_rules" => Some(t!("No rule set is in force for that month.", "لا توجد مجموعة قواعد سارية لذلك الشهر.")),
        "no_wps" => Some(t!("Create the WPS salary files first.", "أنشئ ملفات رواتب نظام حماية الأجور أولًا.")),
        "wps_invalid" => Some(t!(
            "A salary file did not pass validation. Fix the problems first.",
            "لم يجتز أحد ملفات الرواتب التحقق. صحّح المشاكل أولًا."
        )),
        "unconfirmed" => Some(t!(
            "Import the bank's confirmation of every salary file first.",
            "استورد تأكيد البنك لكل ملف رواتب أولًا."
        )),
        "confirmed" => Some(t!("This file is confirmed already.", "تم تأكيد هذا الملف بالفعل.")),
        "unpaid_salaries" => Some(t!(
            "The bank rejected some salaries and they are unpaid. Pay them again, or add a note to lock anyway.",
            "رفض البنك بعض الرواتب وهي غير مدفوعة. أعد دفعها، أو أضف ملاحظة للإقفال على أي حال."
        )),
        "decided" => Some(t!("This request is decided already.", "تم البت في هذا الطلب بالفعل.")),
        "overlap" => Some(t!("There is a request for some of these days already.", "يوجد طلب لبعض هذه الأيام بالفعل.")),
        "not_enough_leave" => Some(t!(
            "This is more leave than there is left, or than the law gives for it.",
            "هذه الإجازة أطول من الرصيد المتبقي أو من المدة التي يمنحها القانون."
        )),
        "not_employed" => Some(t!("Not employed at that time.", "غير موظف في ذلك الوقت.")),
        "no_contract" => Some(t!("There is no contract in force today.", "لا يوجد عقد ساري اليوم.")),
        "no_bank" => Some(t!("There is no bank account on file.", "لا يوجد حساب بنكي مسجل.")),
        "no_user" => Some(t!("An import needs the person who sent it.", "يحتاج الاستيراد إلى الشخص الذي أرسله.")),
        "imported_before" => Some(t!("This file was imported before.", "تم استيراد هذا الملف من قبل.")),
        "demo_rebuilding" => Some(t!(
            "The demo is being reset. It will be back in a minute.",
            "يجري إعادة ضبط العرض التجريبي. سيعود خلال دقيقة."
        )),
        "not_enough_service" => {
            Some(t!("Study leave is given after two years of service.", "تُمنح الإجازة الدراسية بعد سنتين من الخدمة."))
        }
        "paid_already" => Some(t!(
            "An approved month has paid this, or recovered a part of it, already. Enter the opposite item instead.",
            "دفع شهر معتمد هذا أو استرد جزءًا منه بالفعل. أدخل بندًا معاكسًا بدلًا من ذلك."
        )),
        "not_leaving" => Some(t!("No last day is recorded for this employee.", "لا يوجد آخر يوم عمل مسجل لهذا الموظف.")),
        "wps_withdrawn" => Some(t!(
            "This file was withdrawn. Do not send it to the bank; use the newest one.",
            "سُحب هذا الملف. لا ترسله إلى البنك، واستخدم أحدث ملف."
        )),
        "too_large" | "http_413" => Some(t!("This is too large.", "هذا كبير جدًا.")),
        "bank_confirmed" => Some(t!(
            "The bank confirmed a salary file already: the month cannot be reopened.",
            "أكد البنك ملف رواتب بالفعل: لا يمكن إعادة فتح الشهر."
        )),
        "own_request" => Some(t!("Somebody else has to decide on your own leave.", "يجب أن يبت شخص آخر في إجازتك.")),
        "nothing_to_repay" => Some(t!(
            "Every salary of this run reached the bank: there is nothing to pay again.",
            "وصلت جميع رواتب هذا المسير إلى البنك: لا يوجد ما يُدفع مرة أخرى."
        )),
        "closed" => Some(t!("This is paid or closed already.", "تم دفع هذا أو إغلاقه بالفعل.")),
        "job_failed" => Some(t!("The job failed on the server. Try again.", "فشلت المهمة على الخادم. حاول مرة أخرى.")),
        _ => None,
    };
    if let Some(k) = known {
        return k.to_owned();
    }
    match (err.field(), err.detail()) {
        (Some(f), _) => {
            let name = field_name(f).map(str::to_owned).unwrap_or_else(|| f.replace('_', " "));
            format!("{} ({name})", t!("This value is not accepted", "هذه القيمة غير مقبولة"))
        }
        (None, Some(d)) if !d.trim().is_empty() => {
            format!("{}: {d}", t!("The server refused this", "رفض الخادم هذا الطلب"))
        }
        _ => format!("{} ({})", t!("Something went wrong", "حدث خطأ ما"), err.code()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::Problem;
    use std::path::Path;

    fn arabic(c: char) -> bool {
        matches!(c, '\u{0600}'..='\u{06FF}' | '\u{0750}'..='\u{077F}' | '\u{08A0}'..='\u{08FF}' | '\u{FB50}'..='\u{FDFF}' | '\u{FE70}'..='\u{FEFF}')
    }

    /// Reads a Rust string literal at the start of `s` (after spaces); returns its text and the rest.
    fn literal(s: &str) -> Option<(String, &str)> {
        let s = s.trim_start();
        let rest = s.strip_prefix('"')?;
        let mut out = String::new();
        let mut chars = rest.char_indices();
        while let Some((i, c)) = chars.next() {
            match c {
                '\\' => {
                    if let Some((_, n)) = chars.next() {
                        out.push(n);
                    }
                }
                '"' => return Some((out, &rest[i + 1..])),
                _ => out.push(c),
            }
        }
        None
    }

    fn sources(dir: &Path, out: &mut Vec<(String, String)>) {
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() {
                sources(&p, out);
            } else if p.extension().is_some_and(|x| x == "rs")
                && let Ok(text) = std::fs::read_to_string(&p)
            {
                out.push((p.display().to_string(), text));
            }
        }
    }

    /// Every `t!("…", "…")` pair in the app.
    fn pairs() -> Vec<(String, String, String)> {
        let mut files = Vec::new();
        sources(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut files);
        let mut found = Vec::new();
        for (name, text) in files {
            let mut rest = text.split("#[cfg(test)]").next().unwrap_or_default();
            while let Some(at) = rest.find("t!(") {
                let after = &rest[at + 3..];
                rest = after;
                let Some((en, tail)) = literal(after) else { continue };
                let Some(tail) = tail.trim_start().strip_prefix(',') else { continue };
                let Some((ar, _)) = literal(tail) else { continue };
                found.push((name.clone(), en, ar));
            }
        }
        found
    }

    #[test]
    fn every_pair_has_english_and_arabic() {
        let pairs = pairs();
        assert!(pairs.len() > 300, "only {} texts found", pairs.len());
        for (file, en, ar) in &pairs {
            assert!(!en.trim().is_empty(), "{file}: empty English text");
            assert!(!en.chars().any(arabic), "{file}: Arabic letters in the English text {en:?}");
            assert!(ar.chars().any(arabic), "{file}: the Arabic text of {en:?} has no Arabic letters: {ar:?}");
        }
    }

    /// English pages show no Arabic: Arabic letters appear only in the Arabic half of a pair, in the language switch
    /// label, and in the month and currency tables used for Arabic pages.
    #[test]
    fn no_arabic_outside_the_pairs() {
        let mut files = Vec::new();
        sources(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut files);
        for (name, text) in files {
            if name.ends_with("generated.rs") {
                continue;
            }
            // Tests may hold Arabic samples; the app's code ends where its tests begin.
            let code = text.split("#[cfg(test)]").next().unwrap_or_default();
            for (n, line) in code.lines().enumerate() {
                if !line.chars().any(arabic) {
                    continue;
                }
                let allowed = line.contains("t!(")
                    || line.trim_start().starts_with("//")
                    || line.contains("\"العربية\"")
                    || line.contains("MONTHS_AR")
                    || line.contains("د.إ")
                    || line.contains("assert")
                    || is_second_half(&text, n, "t!(")
                    || is_second_half(&text, n, "MONTHS_AR");
                assert!(allowed, "{name}:{}: Arabic text outside a t!() pair: {line}", n + 1);
            }
        }
    }

    /// The Arabic half of a pair (or the Arabic month names) that rustfmt put on a line of its own.
    fn is_second_half(text: &str, line: usize, marker: &str) -> bool {
        let lines: Vec<&str> = text.lines().collect();
        (line.saturating_sub(3)..line).any(|i| lines.get(i).is_some_and(|l| l.contains(marker)))
    }

    #[test]
    fn the_language_comes_from_the_address_only() {
        assert_eq!(Lang::of_path("/"), Lang::En);
        assert_eq!(Lang::of_path("/runs"), Lang::En);
        assert_eq!(Lang::of_path("/ar"), Lang::Ar);
        assert_eq!(Lang::of_path("/ar/runs/7"), Lang::Ar);
        assert_eq!(Lang::of_path("/arabic"), Lang::En);
        assert_eq!(Lang::of_path("/army"), Lang::En);
    }

    #[test]
    fn addresses_switch_language() {
        assert_eq!(localize(Lang::Ar, "/"), "/ar");
        assert_eq!(localize(Lang::Ar, "/runs"), "/ar/runs");
        assert_eq!(localize(Lang::En, "/runs"), "/runs");
        assert_eq!(unlocalize("/ar"), "/");
        assert_eq!(unlocalize("/ar/leave"), "/leave");
        assert_eq!(unlocalize("/archive"), "/archive");
        assert_eq!(switch_href("/", ""), "/ar");
        assert_eq!(switch_href("/ar", ""), "/");
        assert_eq!(switch_href("/ar/reports", "?tab=cost"), "/reports?tab=cost");
        assert_eq!(switch_href("/reports", "tab=cost"), "/ar/reports?tab=cost");
    }

    #[test]
    fn texts_from_the_api_follow_the_page() {
        let t = api::Text { en: "Basic salary".into(), ar: "الراتب الأساسي".into() };
        set_lang(Lang::En);
        assert_eq!(text(&t), "Basic salary");
        set_lang(Lang::Ar);
        assert_eq!(text(&t), "الراتب الأساسي");
        let missing = api::Text { en: "Only English".into(), ar: String::new() };
        assert_eq!(text(&missing), "Only English");
        set_lang(Lang::En);
    }

    #[test]
    fn problems_are_explained_by_code() {
        set_lang(Lang::En);
        let p = |code: &str, detail: Option<&str>, field: Option<&str>| {
            ApiError::Problem(Problem {
                status: 409,
                code: code.into(),
                detail: detail.map(Into::into),
                field: field.map(Into::into),
                problems: vec![],
            })
        };
        assert!(problem(&p("maker_checker", None, None)).contains("Someone else must approve"));
        assert_eq!(problem(&p("invalid", Some("Not a month."), Some("period"))), "Not a month.");
        assert_eq!(
            problem(&p("not_enough_leave", Some("This needs 5 days; 3 are free by 2026-12-31."), None)),
            "This needs 5 days; 3 are free by 2026-12-31."
        );
        assert!(problem(&ApiError::Offline).contains("cannot be reached"));
        set_lang(Lang::Ar);
        let ar = problem(&p("invalid", Some("Not a month."), Some("start_period")));
        assert!(ar.chars().any(arabic) && ar.contains(field_name("start_period").unwrap_or("?")), "{ar}");
        let ar = problem(&p("invalid", None, Some("brand_new_field")));
        assert!(ar.chars().any(arabic) && ar.contains("brand new field"), "{ar}");
        let ar = problem(&p("maker_checker", Some("You prepared this run."), None));
        assert!(ar.chars().any(arabic) && !ar.contains("prepared"), "{ar}");
        set_lang(Lang::En);
        assert!(problem(&p("brand_new_code", None, None)).contains("brand_new_code"));
    }
}
