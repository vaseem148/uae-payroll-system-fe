//! Numbers, money and dates as people read them. Digits are Latin in both languages (as on UAE payslips and bank
//! files); month names and the currency follow the language. The API sends money as strings ("12500.50") and days as
//! "YYYY-MM-DD": they are formatted here without ever going through a float.

use crate::i18n::Lang;

const MONTHS_EN: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
const MONTHS_EN_SHORT: [&str; 12] =
    ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
const MONTHS_AR: [&str; 12] =
    ["يناير", "فبراير", "مارس", "أبريل", "مايو", "يونيو", "يوليو", "أغسطس", "سبتمبر", "أكتوبر", "نوفمبر", "ديسمبر"];

/// A decimal number ("-12500.505") with exactly `places` decimals: whether it is negative, its whole part and its
/// fraction. Rounded half away from zero, as the API rounds, on the digits and never through a float. None when it is
/// not a decimal number.
fn rounded(raw: &str, places: usize) -> Option<(bool, String, String)> {
    let s = raw.trim();
    let (negative, digits) = s.strip_prefix('-').map_or((false, s), |rest| (true, rest));
    let (int, frac) = digits.split_once('.').unwrap_or((digits, ""));
    let number = |p: &str| p.bytes().all(|b| b.is_ascii_digit());
    if int.is_empty() || !number(int) || !number(frac) {
        return None;
    }
    let mut kept: Vec<u8> = int.bytes().chain(frac.bytes().chain(std::iter::repeat(b'0')).take(places)).collect();
    if frac.as_bytes().get(places).is_some_and(|next| *next >= b'5') {
        let mut at = kept.len();
        loop {
            if at == 0 {
                kept.insert(0, b'1');
                break;
            }
            at -= 1;
            if kept[at] == b'9' {
                kept[at] = b'0';
            } else {
                kept[at] += 1;
                break;
            }
        }
    }
    let negative = negative && kept.iter().any(|d| *d != b'0');
    let digits: String = kept.into_iter().map(char::from).collect();
    let (int, frac) = digits.split_at(digits.len() - places);
    let int = int.trim_start_matches('0');
    Some((negative, if int.is_empty() { "0".to_owned() } else { int.to_owned() }, frac.to_owned()))
}

/// "1234567" -> "1,234,567".
fn grouped(int: &str) -> String {
    let mut out = String::with_capacity(int.len() + int.len() / 3);
    for (i, c) in int.chars().enumerate() {
        if i > 0 && (int.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// "12500.5" -> "12,500.50"; "-300" -> "−300.00"; "37.4975" -> "37.50". Anything that is not a decimal number is shown
/// as it came.
pub fn amount(raw: &str) -> String {
    match rounded(raw, 2) {
        Some((negative, int, frac)) => format!("{}{}.{frac}", if negative { "−" } else { "" }, grouped(&int)),
        None => raw.to_owned(),
    }
}

/// A decimal number as people read it: "1234.5" -> "1,234.5", "17.0000" -> "17", "0.0322580645" -> "0.0323".
/// At most four decimals.
pub fn number(raw: &str) -> String {
    match rounded(raw, 4) {
        Some((negative, int, frac)) => {
            let frac = frac.trim_end_matches('0');
            let dot = if frac.is_empty() { "" } else { "." };
            format!("{}{}{dot}{frac}", if negative { "−" } else { "" }, grouped(&int))
        }
        None => raw.to_owned(),
    }
}

/// An amount in an explanation. Wages per day and hour are kept to four decimals, and the formula next to them uses
/// all four ("41.6667 × 1.25"): shown with two, nobody could work it out again. "41.6667" stays, "300" is "300.00".
pub fn exact_money(lang: Lang, raw: &str) -> String {
    let shown = match rounded(raw, 4) {
        Some((_, _, frac)) if !frac.ends_with("00") => number(raw),
        _ => amount(raw),
    };
    with_currency(lang, &shown)
}

fn with_currency(lang: Lang, shown: &str) -> String {
    match lang {
        Lang::En => format!("AED {shown}"),
        Lang::Ar => format!("{shown} د.إ"),
    }
}

/// Money with its currency: "AED 12,500.50" / "12,500.50 د.إ".
pub fn money(lang: Lang, raw: &str) -> String {
    with_currency(lang, &amount(raw))
}

/// Numbers with a sign or a percent sign inside Arabic text keep them on their own side: "+210%", not "%210+".
pub fn signs_stay(text: &str) -> String {
    let sign = |c: char| matches!(c, '+' | '-' | '\u{2212}');
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < chars.len() {
        let free = i == 0 || !chars[i - 1].is_alphanumeric();
        let signed = sign(chars[i]) && free && chars.get(i + 1).is_some_and(char::is_ascii_digit);
        if !signed && !(chars[i].is_ascii_digit() && free) {
            out.push(chars[i]);
            i += 1;
            continue;
        }
        let mut end = i + 1;
        while end < chars.len()
            && (chars[end].is_ascii_digit()
                || (matches!(chars[end], '.' | ',') && chars.get(end + 1).is_some_and(char::is_ascii_digit)))
        {
            end += 1;
        }
        let percent = chars.get(end) == Some(&'%');
        end += usize::from(percent);
        let number: String = chars[i..end].iter().collect();
        if signed || percent {
            out.push_str(&format!("\u{2066}{number}\u{2069}"));
        } else {
            out.push_str(&number);
        }
        i = end;
    }
    out
}

/// A formula reads from left to right in both languages. Arabic words in it must not turn the numbers and signs around
/// them, so each run of words stands by itself.
pub fn formula(text: &str) -> String {
    let arabic = |c: char| matches!(c, '\u{600}'..='\u{6ff}' | '\u{750}'..='\u{77f}');
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find(arabic) {
        let (before, words) = rest.split_at(start);
        let end = words.find(|c: char| !arabic(c) && c != ' ').unwrap_or(words.len());
        let run = words[..end].trim_end();
        out.push_str(before);
        out.push_str(&format!("\u{2067}{run}\u{2069}"));
        rest = &words[run.len()..];
    }
    out.push_str(rest);
    out
}

pub fn is_negative(raw: &str) -> bool {
    raw.trim().starts_with('-') && amount(raw).starts_with('−')
}

/// Splits "2026-12-14" (or the date part of a timestamp) into numbers.
pub fn ymd(raw: &str) -> Option<(i32, u32, u32)> {
    let date = raw.get(..10)?;
    let mut parts = date.split('-');
    let y = parts.next()?.parse().ok()?;
    let m: u32 = parts.next()?.parse().ok()?;
    let d: u32 = parts.next()?.parse().ok()?;
    ((1..=12).contains(&m) && (1..=31).contains(&d)).then_some((y, m, d))
}

/// "14 Dec 2026" / "14 ديسمبر 2026".
pub fn day(lang: Lang, raw: &str) -> String {
    match ymd(raw) {
        Some((y, m, d)) => match lang {
            Lang::En => format!("{d} {} {y}", MONTHS_EN_SHORT[m as usize - 1]),
            Lang::Ar => format!("{d} {} {y}", MONTHS_AR[m as usize - 1]),
        },
        None => raw.to_owned(),
    }
}

/// A timestamp from the API (UTC) as the UAE wall clock: "14 Dec 2026, 09:30".
pub fn moment(lang: Lang, raw: &str) -> String {
    let Some((y, m, d)) = ymd(raw) else { return raw.to_owned() };
    let time = raw.get(11..16).unwrap_or("00:00");
    let (h, min) = time
        .split_once(':')
        .and_then(|(h, m)| Some((h.parse::<u32>().ok()?, m.parse::<u32>().ok()?)))
        .unwrap_or((0, 0));
    // UTC+4 all year; a day that rolls over moves the date by one.
    let (mut y, mut m, mut d, mut h) = (y, m, d, h + 4);
    if h >= 24 {
        h -= 24;
        d += 1;
        if d > days_in(y, m) {
            d = 1;
            m += 1;
            if m > 12 {
                m = 1;
                y += 1;
            }
        }
    }
    let date = day(lang, &format!("{y:04}-{m:02}-{d:02}"));
    format!("{date}, {h:02}:{min:02}")
}

pub fn days_in(y: i32, m: u32) -> u32 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        _ if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 => 29,
        _ => 28,
    }
}

/// "2026-12" -> "December 2026" / "ديسمبر 2026".
pub fn period(lang: Lang, raw: &str) -> String {
    let mut parts = raw.split('-');
    let (Some(y), Some(m)) =
        (parts.next().and_then(|y| y.parse::<i32>().ok()), parts.next().and_then(|m| m.parse::<usize>().ok()))
    else {
        return raw.to_owned();
    };
    if !(1..=12).contains(&m) {
        return raw.to_owned();
    }
    match lang {
        Lang::En => format!("{} {y}", MONTHS_EN[m - 1]),
        Lang::Ar => format!("{} {y}", MONTHS_AR[m - 1]),
    }
}

pub fn month_name(lang: Lang, m: u32) -> &'static str {
    let i = (m.clamp(1, 12) - 1) as usize;
    match lang {
        Lang::En => MONTHS_EN[i],
        Lang::Ar => MONTHS_AR[i],
    }
}

/// "Dec"; Arabic months have no short form ("ديسمبر").
pub fn month_short(lang: Lang, m: u32) -> &'static str {
    match lang {
        Lang::En => MONTHS_EN_SHORT[(m.clamp(1, 12) - 1) as usize],
        Lang::Ar => month_name(lang, m),
    }
}

/// A share with one decimal: "0.1234" -> "12.3%".
pub fn percent(raw: &str) -> String {
    match hundredfold(raw).as_deref().and_then(|p| rounded(p, 1)) {
        Some((negative, int, frac)) => format!("{}{int}.{frac}%", if negative { "−" } else { "" }),
        None => raw.to_owned(),
    }
}

/// A rate as the rules write it, without rounding it away: "0.125" -> "12.5%", "1.25" -> "125%", "0.0275" -> "2.75%".
pub fn rate(raw: &str) -> String {
    hundredfold(raw).map_or_else(|| raw.to_owned(), |p| format!("{}%", number(&p)))
}

/// A decimal number times 100, by moving the dot.
fn hundredfold(raw: &str) -> Option<String> {
    let s = raw.trim();
    let (int, frac) = s.split_once('.').unwrap_or((s, ""));
    let frac = format!("{frac:0<2}");
    let (up, rest) = (frac.get(..2)?, frac.get(2..)?);
    let moved = format!("{int}{up}.{rest}");
    rounded(&moved, 0).map(|_| moved)
}

/// An amount or a number of hours as a person types it, in the form the API reads: Arabic digits become Latin ones and
/// the commas of thousands go ("12,500.50", as this app shows it, and "١٢٬٥٠٠٫٥٠" are 12500.50). A comma anywhere else
/// stays, so that the API refuses it: "12,5" could mean 12.5 or 125.
pub fn typed_amount(typed: &str) -> String {
    let latin: String = typed
        .trim()
        .chars()
        .map(|c| match c {
            '\u{0660}'..='\u{0669}' => char::from(b'0' + (u32::from(c) - 0x0660) as u8),
            '\u{06F0}'..='\u{06F9}' => char::from(b'0' + (u32::from(c) - 0x06F0) as u8),
            '\u{066B}' => '.',
            '\u{066C}' => ',',
            _ => c,
        })
        .collect();
    let int = latin.split('.').next().unwrap_or_default();
    let mut groups = int.split(',');
    let first = groups.next().unwrap_or_default();
    let thousands = int.contains(',') && (1..=3).contains(&first.len()) && groups.all(|g| g.len() == 3);
    if thousands { latin.replacen(',', "", int.matches(',').count()) } else { latin }
}

/// Whole number with thousands separators.
pub fn count(n: i64) -> String {
    amount(&n.to_string()).trim_end_matches(".00").to_owned()
}

/// Today in the UAE as "YYYY-MM-DD", from the browser's clock.
pub fn uae_today() -> String {
    let now = js_sys::Date::new_0();
    let ms = now.get_time() + 4.0 * 3_600_000.0;
    let d = js_sys::Date::new(&wasm_bindgen::JsValue::from_f64(ms));
    format!("{:04}-{:02}-{:02}", d.get_utc_full_year(), d.get_utc_month() + 1, d.get_utc_date())
}

/// Adds amounts given as strings with at most two decimals ("1250.50"), exactly (in fils). Unreadable ones count as 0.
pub fn sum<'a>(amounts: impl IntoIterator<Item = &'a str>) -> String {
    let fils: i128 = amounts
        .into_iter()
        .map(|raw| {
            let s = raw.trim();
            let (negative, digits) = s.strip_prefix('-').map_or((false, s), |r| (true, r));
            let (int, frac) = digits.split_once('.').unwrap_or((digits, ""));
            let frac: String = frac.chars().chain("00".chars()).take(2).collect();
            let value = int.parse::<i128>().unwrap_or(0) * 100 + frac.parse::<i128>().unwrap_or(0);
            if negative { -value } else { value }
        })
        .sum();
    let sign = if fils < 0 { "-" } else { "" };
    format!("{sign}{}.{:02}", fils.abs() / 100, fils.abs() % 100)
}

/// Takes the currency off a formatted amount: the currency, the digits with their sign, and whether the currency
/// stands first. None when the text is not an amount of money.
pub fn split_currency(text: &str) -> Option<(&str, &str, bool)> {
    if let Some(digits) = text.strip_prefix("AED ") {
        return Some(("AED", digits, true));
    }
    text.strip_suffix(" د.إ").map(|digits| ("د.إ", digits, false))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_currency_comes_off_an_amount_in_both_languages() {
        assert_eq!(split_currency(&money(Lang::En, "-1340")), Some(("AED", "−1,340.00", true)));
        let ar = money(Lang::Ar, "17800");
        let (_, digits, first) = split_currency(&ar).unwrap_or_default();
        assert_eq!((digits, first), ("17,800.00", false));
        assert_eq!(split_currency("31 days"), None);
    }

    #[test]
    fn numbers_keep_four_decimals_at_most() {
        assert_eq!(number("1234.5"), "1,234.5");
        assert_eq!(number("17.0000"), "17");
        assert_eq!(number("0.0322580645"), "0.0323");
        assert_eq!(number("9.99996"), "10");
        assert_eq!(number("-2.50"), "−2.5");
        assert_eq!(number("-0.00001"), "0");
        assert_eq!(number("abc"), "abc");
        assert_eq!(number("322.58064516"), "322.5806");
        assert_eq!(number("999.99996"), "1,000");
        assert_eq!(number("1.2.3"), "1.2.3");
    }

    #[test]
    fn typed_amounts_are_read_as_the_app_shows_them() {
        assert_eq!(typed_amount(" 12500.50 "), "12500.50");
        assert_eq!(typed_amount("12,500.50"), "12500.50");
        assert_eq!(typed_amount("1,234,567"), "1234567");
        assert_eq!(typed_amount("١٢٬٥٠٠٫٥٠"), "12500.50");
        assert_eq!(typed_amount("۷٫۵"), "7.5");
        // Not clear what is meant: left as it is, so that the API refuses it.
        for unclear in ["12,5", "1,2500", ",500", "12500,50", "1234,567", "12.500,50", "-5", "abc", ""] {
            assert_eq!(typed_amount(unclear), unclear);
        }
    }

    #[test]
    fn explanations_show_the_numbers_of_the_formula() {
        assert_eq!(exact_money(Lang::En, "41.6667"), "AED 41.6667");
        assert_eq!(exact_money(Lang::En, "322.5806"), "AED 322.5806");
        assert_eq!(exact_money(Lang::En, "300"), "AED 300.00");
        assert_eq!(exact_money(Lang::En, "300.5000"), "AED 300.50");
        assert_eq!(exact_money(Lang::En, "-1250.125"), "AED −1,250.125");
        assert_eq!(rate("0.125"), "12.5%");
        assert_eq!(rate("0.11"), "11%");
        assert_eq!(rate("0.0275"), "2.75%");
        assert_eq!(rate("1.25"), "125%");
        assert_eq!(rate("-0.5"), "−50%");
        assert_eq!(rate("x"), "x");
    }

    #[test]
    fn amounts_are_grouped_and_have_two_decimals() {
        assert_eq!(amount("12500.5"), "12,500.50");
        assert_eq!(amount("1234567.891"), "1,234,567.89");
        assert_eq!(amount("0"), "0.00");
        assert_eq!(amount("-300"), "−300.00");
        assert_eq!(amount("-0.00"), "0.00");
        assert_eq!(amount("999"), "999.00");
        assert_eq!(amount("1000"), "1,000.00");
        assert_eq!(amount("abc"), "abc");
        // As the API rounds: half away from zero.
        assert_eq!(amount("37.4975"), "37.50");
        assert_eq!(amount("0.005"), "0.01");
        assert_eq!(amount("-0.005"), "−0.01");
        assert_eq!(amount("-0.004"), "0.00");
        assert_eq!(amount("999999.995"), "1,000,000.00");
    }

    #[test]
    fn money_follows_the_language() {
        assert_eq!(money(Lang::En, "2612.90"), "AED 2,612.90");
        assert_eq!(money(Lang::Ar, "2612.90"), "2,612.90 د.إ");
    }

    #[test]
    fn days_and_months_read_well() {
        assert_eq!(day(Lang::En, "2026-12-14"), "14 Dec 2026");
        assert_eq!(day(Lang::Ar, "2026-12-14"), "14 ديسمبر 2026");
        assert_eq!(period(Lang::En, "2026-12"), "December 2026");
        assert_eq!(period(Lang::Ar, "2026-02"), "فبراير 2026");
        assert_eq!(period(Lang::En, "2026-13"), "2026-13");
    }

    #[test]
    fn timestamps_are_shown_in_uae_time() {
        assert_eq!(moment(Lang::En, "2026-12-14T05:30:00Z"), "14 Dec 2026, 09:30");
        assert_eq!(moment(Lang::En, "2026-12-31T21:15:00.123Z"), "1 Jan 2027, 01:15");
        assert_eq!(moment(Lang::En, "2028-02-28T22:00:00Z"), "29 Feb 2028, 02:00");
    }

    #[test]
    fn percentages_round_to_one_decimal() {
        assert_eq!(percent("0.1234"), "12.3%");
        assert_eq!(percent("0.85"), "85.0%");
        assert_eq!(percent("1"), "100.0%");
        assert_eq!(percent("-0.0951"), "−9.5%");
        assert_eq!(percent("0.00004"), "0.0%");
        assert_eq!(percent("0.12950"), "13.0%");
        assert_eq!(percent("0.9996"), "100.0%");
        assert_eq!(percent("n/a"), "n/a");
    }

    #[test]
    fn counts_have_separators() {
        assert_eq!(count(1234567), "1,234,567");
        assert_eq!(count(12), "12");
    }

    #[test]
    fn amounts_add_up_exactly() {
        assert_eq!(sum(["0.10", "0.20"]), "0.30");
        assert_eq!(sum(["1250.5", "-250.25", "3"]), "1003.25");
        assert_eq!(sum(["-0.50"]), "-0.50");
        assert_eq!(sum(std::iter::empty::<&str>()), "0.00");
    }

    #[test]
    fn signs_stay_with_their_number_in_arabic() {
        assert_eq!(signs_stay("مقارنة (+210%)."), "مقارنة (\u{2066}+210%\u{2069}).");
        assert_eq!(signs_stay("ينقص \u{2212}1,200.50 هنا"), "ينقص \u{2066}\u{2212}1,200.50\u{2069} هنا");
        assert_eq!(signs_stay("50% من 37.50"), "\u{2066}50%\u{2069} من 37.50");
        assert_eq!(signs_stay("2026-12-23 و UAE-2026.06"), "2026-12-23 و UAE-2026.06");
        assert_eq!(signs_stay("لا أرقام"), "لا أرقام");
    }

    #[test]
    fn words_in_a_formula_do_not_turn_its_numbers() {
        assert_eq!(formula("186.6164 يوم × 400"), "186.6164 \u{2067}يوم\u{2069} × 400");
        assert_eq!(formula("شهر كامل"), "\u{2067}شهر كامل\u{2069}");
        assert_eq!(formula("30 × 2818 ÷ 365"), "30 × 2818 ÷ 365");
    }
}
