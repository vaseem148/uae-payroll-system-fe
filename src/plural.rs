//! Counted things in words: "1 day", "3 days"; in Arabic one, two, 3 to 10, 11 to 99 and the rest each have their form
//! ("يوم واحد", "يومان", "3 أيام", "11 يومًا", "100 يوم").

use crate::format as fmt;
use crate::t;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Counted {
    Day,
    Hour,
    Year,
    Person,
    Row,
    Payslip,
    Error,
    Warning,
    OpenWarning,
    Problem,
    /// Leave requests that wait for a decision.
    WaitingRequest,
    /// Payslips that keep the month from going on.
    BlockedPayslip,
    ExplainedWarning,
    /// Rejected salaries that stand in new files.
    RepaidSalary,
    ReadyFile,
    RemadeFile,
    FaultyFile,
    Salary,
    /// Salaries that the bank refused and nobody paid again.
    RefusedSalary,
}

/// The forms for one, two, 3 to 10, 11 to 99 and the rest. English needs only the first and the last.
fn forms(what: Counted) -> [&'static str; 5] {
    match what {
        Counted::Day => [
            t!("1 day", "يوم واحد"),
            t!("{n} days", "يومان"),
            t!("{n} days", "{n} أيام"),
            t!("{n} days", "{n} يومًا"),
            t!("{n} days", "{n} يوم"),
        ],
        Counted::Hour => [
            t!("1 hour", "ساعة واحدة"),
            t!("{n} hours", "ساعتان"),
            t!("{n} hours", "{n} ساعات"),
            t!("{n} hours", "{n} ساعة"),
            t!("{n} hours", "{n} ساعة"),
        ],
        Counted::Year => [
            t!("1 year", "سنة واحدة"),
            t!("{n} years", "سنتان"),
            t!("{n} years", "{n} سنوات"),
            t!("{n} years", "{n} سنة"),
            t!("{n} years", "{n} سنة"),
        ],
        Counted::Person => [
            t!("1 person", "شخص واحد"),
            t!("{n} people", "شخصان"),
            t!("{n} people", "{n} أشخاص"),
            t!("{n} people", "{n} شخصًا"),
            t!("{n} people", "{n} شخص"),
        ],
        Counted::Row => [
            t!("1 row", "سطر واحد"),
            t!("{n} rows", "سطران"),
            t!("{n} rows", "{n} أسطر"),
            t!("{n} rows", "{n} سطرًا"),
            t!("{n} rows", "{n} سطر"),
        ],
        Counted::Payslip => [
            t!("1 payslip", "قسيمة واحدة"),
            t!("{n} payslips", "قسيمتان"),
            t!("{n} payslips", "{n} قسائم"),
            t!("{n} payslips", "{n} قسيمة"),
            t!("{n} payslips", "{n} قسيمة"),
        ],
        Counted::Error => [
            t!("1 error", "خطأ واحد"),
            t!("{n} errors", "خطآن"),
            t!("{n} errors", "{n} أخطاء"),
            t!("{n} errors", "{n} خطأ"),
            t!("{n} errors", "{n} خطأ"),
        ],
        Counted::Warning => [
            t!("1 warning", "تنبيه واحد"),
            t!("{n} warnings", "تنبيهان"),
            t!("{n} warnings", "{n} تنبيهات"),
            t!("{n} warnings", "{n} تنبيهًا"),
            t!("{n} warnings", "{n} تنبيه"),
        ],
        Counted::OpenWarning => [
            t!("1 open warning", "تنبيه مفتوح واحد"),
            t!("{n} open warnings", "تنبيهان مفتوحان"),
            t!("{n} open warnings", "{n} تنبيهات مفتوحة"),
            t!("{n} open warnings", "{n} تنبيهًا مفتوحًا"),
            t!("{n} open warnings", "{n} تنبيه مفتوح"),
        ],
        Counted::Problem => [
            t!("1 problem", "مشكلة واحدة"),
            t!("{n} problems", "مشكلتان"),
            t!("{n} problems", "{n} مشاكل"),
            t!("{n} problems", "{n} مشكلة"),
            t!("{n} problems", "{n} مشكلة"),
        ],
        Counted::WaitingRequest => [
            t!("1 request waits for a decision", "طلب واحد بانتظار القرار"),
            t!("{n} requests wait for a decision", "طلبان بانتظار القرار"),
            t!("{n} requests wait for a decision", "{n} طلبات بانتظار القرار"),
            t!("{n} requests wait for a decision", "{n} طلبًا بانتظار القرار"),
            t!("{n} requests wait for a decision", "{n} طلب بانتظار القرار"),
        ],
        Counted::BlockedPayslip => [
            t!("1 payslip has errors that block the month.", "قسيمة واحدة فيها أخطاء تمنع الشهر."),
            t!("{n} payslips have errors that block the month.", "قسيمتان فيهما أخطاء تمنع الشهر."),
            t!("{n} payslips have errors that block the month.", "{n} قسائم فيها أخطاء تمنع الشهر."),
            t!("{n} payslips have errors that block the month.", "{n} قسيمة فيها أخطاء تمنع الشهر."),
            t!("{n} payslips have errors that block the month.", "{n} قسيمة فيها أخطاء تمنع الشهر."),
        ],
        Counted::ExplainedWarning => [
            t!("1 warning explained", "شُرح تنبيه واحد"),
            t!("{n} warnings explained", "شُرح تنبيهان"),
            t!("{n} warnings explained", "شُرحت {n} تنبيهات"),
            t!("{n} warnings explained", "شُرح {n} تنبيهًا"),
            t!("{n} warnings explained", "شُرح {n} تنبيه"),
        ],
        Counted::RepaidSalary => [
            t!("1 rejected salary is in a new file for the bank", "راتب مرفوض واحد في ملف جديد للبنك"),
            t!("{n} rejected salaries are in new files for the bank", "راتبان مرفوضان في ملفات جديدة للبنك"),
            t!("{n} rejected salaries are in new files for the bank", "{n} رواتب مرفوضة في ملفات جديدة للبنك"),
            t!("{n} rejected salaries are in new files for the bank", "{n} راتبًا مرفوضًا في ملفات جديدة للبنك"),
            t!("{n} rejected salaries are in new files for the bank", "{n} راتب مرفوض في ملفات جديدة للبنك"),
        ],
        Counted::ReadyFile => [
            t!("1 salary file is ready", "ملف رواتب واحد جاهز"),
            t!("{n} salary files are ready", "ملفا رواتب جاهزان"),
            t!("{n} salary files are ready", "{n} ملفات رواتب جاهزة"),
            t!("{n} salary files are ready", "{n} ملف رواتب جاهزًا"),
            t!("{n} salary files are ready", "{n} ملف رواتب جاهز"),
        ],
        Counted::RemadeFile => [
            t!("1 salary file made again", "أعيد إنشاء ملف رواتب واحد"),
            t!("{n} salary files made again", "أعيد إنشاء ملفي رواتب"),
            t!("{n} salary files made again", "أعيد إنشاء {n} ملفات رواتب"),
            t!("{n} salary files made again", "أعيد إنشاء {n} ملف رواتب"),
            t!("{n} salary files made again", "أعيد إنشاء {n} ملف رواتب"),
        ],
        Counted::FaultyFile => [
            t!("1 file has problems to fix", "ملف واحد فيه مشاكل يجب إصلاحها"),
            t!("{n} files have problems to fix", "ملفان فيهما مشاكل يجب إصلاحها"),
            t!("{n} files have problems to fix", "{n} ملفات فيها مشاكل يجب إصلاحها"),
            t!("{n} files have problems to fix", "{n} ملفًا فيها مشاكل يجب إصلاحها"),
            t!("{n} files have problems to fix", "{n} ملف فيها مشاكل يجب إصلاحها"),
        ],
        Counted::Salary => [
            t!("1 salary", "راتب واحد"),
            t!("{n} salaries", "راتبان"),
            t!("{n} salaries", "{n} رواتب"),
            t!("{n} salaries", "{n} راتبًا"),
            t!("{n} salaries", "{n} راتب"),
        ],
        Counted::RefusedSalary => [
            t!("The bank rejected 1 salary, and it is not paid yet.", "رفض البنك راتبًا واحدًا ولم يُدفع بعد."),
            t!("The bank rejected {n} salaries, and they are not paid yet.", "رفض البنك راتبين ولم يُدفعا بعد."),
            t!("The bank rejected {n} salaries, and they are not paid yet.", "رفض البنك {n} رواتب ولم تُدفع بعد."),
            t!("The bank rejected {n} salaries, and they are not paid yet.", "رفض البنك {n} راتبًا ولم تُدفع بعد."),
            t!("The bank rejected {n} salaries, and they are not paid yet.", "رفض البنك {n} راتب ولم تُدفع بعد."),
        ],
    }
}

/// "1 day", "12 days"; "يوم واحد", "12 يومًا".
pub fn counted(n: usize, what: Counted) -> String {
    let form = match n {
        1 => 0,
        2 => 1,
        _ => match n % 100 {
            3..=10 => 2,
            11..=99 => 3,
            _ => 4,
        },
    };
    forms(what)[form].replace("{n}", &fmt::count(i64::try_from(n).unwrap_or(i64::MAX)))
}

/// A count as the API sends it.
pub fn counted_i(n: impl Into<i64>, what: Counted) -> String {
    counted(usize::try_from(n.into()).unwrap_or(0), what)
}

/// The same for a decimal number: "17.5 days" ("17.5 يوم"), and "1 day" for "1.00".
pub fn measured(raw: &str, what: Counted) -> String {
    let shown = fmt::number(raw);
    match shown.replace(',', "").parse::<usize>() {
        Ok(n) => counted(n, what),
        Err(_) => forms(what)[4].replace("{n}", &shown),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::{Lang, set_lang};

    #[test]
    fn english_has_one_and_many() {
        set_lang(Lang::En);
        let days: Vec<String> = [0, 1, 2, 11, 1200].into_iter().map(|n| counted(n, Counted::Day)).collect();
        assert_eq!(days, ["0 days", "1 day", "2 days", "11 days", "1,200 days"]);
        assert_eq!(measured("17.5000", Counted::Day), "17.5 days");
        assert_eq!(measured("1.00", Counted::Day), "1 day");
        assert_eq!(measured("0.5", Counted::Hour), "0.5 hours");
        assert_eq!(measured("-2", Counted::Day), "−2 days");
    }

    #[test]
    fn arabic_has_five_forms() {
        set_lang(Lang::Ar);
        let days: Vec<String> =
            [0, 1, 2, 3, 10, 11, 99, 100, 102, 103, 111].into_iter().map(|n| counted(n, Counted::Day)).collect();
        assert_eq!(
            days,
            [
                "0 يوم",
                "يوم واحد",
                "يومان",
                "3 أيام",
                "10 أيام",
                "11 يومًا",
                "99 يومًا",
                "100 يوم",
                "102 يوم",
                "103 أيام",
                "111 يومًا"
            ]
        );
        assert_eq!(measured("17.5", Counted::Day), "17.5 يوم");
        set_lang(Lang::En);
    }
}
