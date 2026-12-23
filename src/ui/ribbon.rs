//! The pay ribbon: one small bar of the parts of a pay, always in the same order, so an unusual pay is seen before it
//! is read. The same numbers always stand near it as text: colour is never the only carrier.

use crate::api;
use crate::format as fmt;
use crate::t;
use leptos::prelude::*;

/// The parts of a pay in the order they are drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Part {
    Basic,
    Housing,
    /// All allowances together, where they are not known one by one.
    Allowances,
    Transport,
    Other,
    Overtime,
    /// Paid this once: a bonus, a correction, the final settlement.
    Once,
    /// Taken off: deductions, and earnings below zero (days without pay).
    Off,
}

impl Part {
    pub fn key(self) -> &'static str {
        match self {
            Self::Basic => "basic",
            Self::Housing => "housing",
            Self::Allowances => "allowances",
            Self::Transport => "transport",
            Self::Other => "other",
            Self::Overtime => "overtime",
            Self::Once => "once",
            Self::Off => "off",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Basic => t!("Basic", "الأساسي"),
            Self::Housing => t!("Housing", "السكن"),
            Self::Allowances => t!("Allowances", "البدلات"),
            Self::Transport => t!("Transport", "المواصلات"),
            Self::Other => t!("Other", "أخرى"),
            Self::Overtime => t!("Overtime", "العمل الإضافي"),
            Self::Once => t!("One-off", "لمرة واحدة"),
            Self::Off => t!("Deductions", "الخصومات"),
        }
    }

    /// The part a line of a payslip belongs to, by its code.
    pub fn of_earning(code: &str) -> Self {
        match code {
            "basic" => Self::Basic,
            "housing" => Self::Housing,
            "transport" => Self::Transport,
            "other_allowance" => Self::Other,
            "overtime" | "overtime_night" | "rest_day_work" | "public_holiday_work" => Self::Overtime,
            _ => Self::Once,
        }
    }
}

/// The amounts of a ribbon, ready to draw: in their order, equal parts added up, zero left out, and everything below
/// zero in the piece that was taken off (which is one piece and always the last).
pub fn arrange(amounts: &[(Part, String)]) -> Vec<(Part, String)> {
    let mut all: Vec<(Part, Vec<&str>)> = Vec::new();
    for (part, raw) in amounts {
        let raw = raw.trim();
        let (part, raw) = match raw.strip_prefix('-') {
            Some(taken) => (Part::Off, taken),
            None => (*part, raw),
        };
        match all.iter_mut().find(|(p, _)| *p == part) {
            Some((_, list)) => list.push(raw),
            None => all.push((part, vec![raw])),
        }
    }
    all.sort_by_key(|(p, _)| *p);
    all.into_iter()
        .map(|(p, list)| (p, fmt::sum(list)))
        .filter(|(_, v)| v.parse::<f64>().is_ok_and(|v| v > 0.0))
        .collect()
}

/// The parts of a payslip, from its lines.
pub fn of_lines(lines: &[api::Line]) -> Vec<(Part, String)> {
    lines
        .iter()
        .filter_map(|l| match l.section {
            api::Section::Earning => Some((Part::of_earning(&l.code), l.amount.clone())),
            api::Section::Deduction => Some((Part::Off, l.amount.clone())),
            api::Section::Employer => None,
        })
        .collect()
}

/// The totals of a payslip in the register: what is neither basic pay, allowance nor overtime came once, or, below
/// zero (days on half pay), was taken away.
pub fn of_totals(basic: &str, allowances: &str, overtime: &str, other: &str, deductions: &str) -> Vec<(Part, String)> {
    let mut parts = vec![
        (Part::Basic, basic.to_owned()),
        (Part::Allowances, allowances.to_owned()),
        (Part::Overtime, overtime.to_owned()),
    ];
    match other.trim().strip_prefix('-') {
        Some(less) => parts.push((Part::Off, fmt::sum([deductions, less]))),
        None => parts.extend([(Part::Once, other.to_owned()), (Part::Off, deductions.to_owned())]),
    }
    parts
}

/// A month of the company.
pub fn of_run(r: &api::RunSummary) -> Vec<(Part, String)> {
    of_totals(&r.basic, &r.allowances, &r.overtime, &r.other, &r.deductions)
}

/// One payslip of a run.
pub fn of_row(r: &api::PayslipRow) -> Vec<(Part, String)> {
    of_totals(&r.basic, &r.allowances, &r.overtime, &r.other, &r.deductions)
}

/// The parts a person can find in the list of their payslips, in their order.
pub const MINE: [Part; 6] = [Part::Basic, Part::Housing, Part::Transport, Part::Other, Part::Overtime, Part::Off];

/// A payslip in the list of its owner. What is not basic pay, housing, transport or extra hours is one part, "Other":
/// the list does not say whether it comes every month; the payslip does.
pub fn of_mine(s: &api::MyPayslip) -> Vec<(Part, String)> {
    vec![
        (Part::Basic, s.basic.clone()),
        (Part::Housing, s.housing.clone()),
        (Part::Transport, s.transport.clone()),
        (Part::Other, s.other.clone()),
        (Part::Overtime, s.overtime.clone()),
        (Part::Off, s.deductions.clone()),
    ]
}

/// The contract of a person: what every month starts from.
pub fn of_contract(r: &api::EmployeeRow) -> Vec<(Part, String)> {
    vec![
        (Part::Basic, r.basic.clone()),
        (Part::Housing, r.housing.clone()),
        (Part::Transport, r.transport.clone()),
        (Part::Other, r.other.clone()),
    ]
}

/// How long a bar is beside the longest of its list, in percent. Never so short that its parts cannot be told apart.
pub fn share(amount: &str, longest: f64) -> f64 {
    let amount = amount.trim().parse::<f64>().unwrap_or(0.0);
    if longest > 0.0 { (amount / longest * 100.0).clamp(9.0, 100.0) } else { 100.0 }
}

/// The names of the parts in one line, for the head of a list whose rows have the bars.
#[component]
pub fn Key(parts: Vec<Part>) -> impl IntoView {
    view! {
        <p class="key" aria-hidden="true">
            {parts
                .into_iter()
                .map(|p| {
                    // In a bar this piece also holds the days without pay, which a payslip counts below the earnings.
                    let label = if p == Part::Off { t!("Taken off", "مخصوم") } else { p.label() };
                    view! { <span><Swatch part=p/>{label}</span> }
                })
                .collect_view()}
        </p>
    }
}

/// The bar. It fills its column; `height` in pixels.
#[component]
pub fn PayRibbon(parts: Vec<(Part, String)>, height: u32, #[prop(optional)] unfold: bool) -> impl IntoView {
    let parts = arrange(&parts);
    let comma = t!(", ", "، ");
    let label = parts.iter().map(|(p, v)| format!("{} {}", p.label(), fmt::amount(v))).collect::<Vec<_>>().join(comma);
    view! {
        <span
            class=if unfold { "ribbon unfold" } else { "ribbon" }
            style=format!("--rh:{height}px")
            role="img"
            aria-label=label
            data-testid="ribbon"
        >
            {parts
                .into_iter()
                .map(|(p, v)| view! { <i data-part=p.key() style=format!("flex-grow:{v}")></i> })
                .collect_view()}
        </span>
    }
}

/// The same parts in words and numbers, under a ribbon.
#[component]
pub fn Legend(parts: Vec<(Part, String)>) -> impl IntoView {
    view! {
        <dl class="legend">
            {arrange(&parts)
                .into_iter()
                .map(|(p, v)| {
                    let shown = fmt::amount(&v);
                    let shown = if p == Part::Off { format!("−{shown}") } else { shown };
                    view! {
                        <div>
                            <dt><Swatch part=p/>{p.label()}</dt>
                            <dd><span class="num d">{shown}</span></dd>
                        </div>
                    }
                })
                .collect_view()}
        </dl>
    }
}

/// The colour of one part, beside its name.
#[component]
pub fn Swatch(part: Part) -> impl IntoView {
    view! { <span class="swatch" data-part=part.key()></span> }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw(list: &[(Part, &str)]) -> Vec<(Part, String)> {
        list.iter().map(|(p, v)| (*p, (*v).to_owned())).collect()
    }

    #[test]
    fn a_negative_rest_of_the_register_was_taken_away() {
        let off = |other| arrange(&of_totals("5400.00", "2400.00", "0.00", other, "100.00"));
        assert_eq!(
            off("-1509.68"),
            raw(&[(Part::Basic, "5400.00"), (Part::Allowances, "2400.00"), (Part::Off, "1609.68")])
        );
        assert_eq!(off("250.00").last(), Some(&(Part::Off, "100.00".to_owned())));
    }

    #[test]
    fn the_parts_have_one_order() {
        let shown = arrange(&raw(&[
            (Part::Off, "1340.00"),
            (Part::Once, "5000.00"),
            (Part::Overtime, "210.95"),
            (Part::Transport, "500.00"),
            (Part::Housing, "1600.00"),
            (Part::Basic, "4600.00"),
        ]));
        let order: Vec<_> = shown.iter().map(|(p, _)| *p).collect();
        assert_eq!(order, [Part::Basic, Part::Housing, Part::Transport, Part::Overtime, Part::Once, Part::Off]);
    }

    #[test]
    fn a_small_salary_beside_a_large_one_can_still_be_read() {
        assert_eq!(share("43850.00", 43_850.0), 100.0);
        assert_eq!(share("21925.00", 43_850.0), 50.0);
        assert_eq!(share("1900.00", 43_850.0), 9.0);
        assert_eq!(share("1900.00", 0.0), 100.0);
    }

    #[test]
    fn a_part_of_zero_is_left_out() {
        assert_eq!(arrange(&raw(&[(Part::Basic, "2800.00"), (Part::Housing, "0.00"), (Part::Off, "0")])).len(), 1);
        assert!(arrange(&[]).is_empty());
    }

    #[test]
    fn what_is_below_zero_was_taken_off() {
        // Sick leave at half pay comes as an earning below zero; it joins the deductions.
        let shown = arrange(&raw(&[(Part::Basic, "5400.00"), (Part::Once, "-1509.68"), (Part::Off, "100.00")]));
        assert_eq!(shown, raw(&[(Part::Basic, "5400.00"), (Part::Off, "1609.68")]));
    }

    #[test]
    fn equal_parts_are_added_exactly() {
        let shown = arrange(&raw(&[(Part::Once, "0.10"), (Part::Once, "0.20")]));
        assert_eq!(shown, raw(&[(Part::Once, "0.30")]));
    }

    #[test]
    fn lines_find_their_part_by_code() {
        assert_eq!(Part::of_earning("housing"), Part::Housing);
        assert_eq!(Part::of_earning("overtime_night"), Part::Overtime);
        assert_eq!(Part::of_earning("other_allowance"), Part::Other);
        assert_eq!(Part::of_earning("leave_encashment"), Part::Once);
    }
}
