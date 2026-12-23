//! The months as coupons on one perforated strip, above the dashboard, the list of runs, a run and a payslip: the
//! sealed months are violet with a lock, the month of the page is white and joined to its sheet, an open one is yellow
//! and the coming one an outline. On an employee's payslip the coupons are their own payslips.

use super::{Icon, status_label};
use crate::api;
use crate::format as fmt;
use crate::i18n::{self, lang};
use crate::pages::next_period;
use crate::session::{Session, use_session};
use crate::t;
use leptos::prelude::*;
use leptos_router::hooks::use_location;

/// How many months the strip shows, without the coming one.
const SHOWN: usize = 11;

/// One month as the strip knows it.
#[derive(Clone, Debug, PartialEq)]
struct Month {
    /// The run or the payslip.
    id: String,
    period: String,
    locked: bool,
    /// The second line on a small coupon, and on the coupon of the page.
    short: String,
    long: String,
    /// The run as the API sent it; none on a person's own payslips.
    run: Option<api::RunSummary>,
}

/// The months of the strip, shared by the frame and the pages: a page tells it what it has just loaded, so the strip
/// follows every step of a run without a request of its own.
#[derive(Clone, Copy)]
pub struct Months {
    list: RwSignal<Option<Vec<Month>>>,
    /// The month of the page, where the address does not say it (a payslip opened by staff).
    here: RwSignal<Option<String>>,
    session: Session,
}

impl Months {
    pub fn new(session: Session) -> Self {
        Self { list: RwSignal::new(None), here: RwSignal::new(None), session }
    }

    /// Loads the months again; the old ones stay until the new ones are here. Without an answer the strip stays empty:
    /// it is a way around, not a page, and the page below says what is wrong.
    pub fn load(self) {
        let staff = self.session.staff();
        leptos::task::spawn_local(async move {
            let found = if staff {
                api::get_runs().await.map(|l| l.iter().map(of_run).collect::<Vec<_>>())
            } else {
                api::get_me_payslips().await.map(|l| l.iter().map(of_payslip).collect())
            };
            if let Ok(mut list) = found {
                list.sort_by(|a, b| a.period.cmp(&b.period));
                self.list.try_set(Some(list));
            }
        });
    }

    /// A page has loaded this run: its coupon says the same.
    pub fn heard(self, run: &api::RunSummary) {
        self.here.set(Some(run.period.clone()));
        let known = self.list.try_update(|l| {
            let slot = l.as_mut().and_then(|l| l.iter_mut().find(|m| m.id == run.id));
            slot.map(|m| *m = of_run(run)).is_some()
        });
        if known == Some(false) {
            self.load();
        }
    }

    /// The month before this one, once the strip is loaded.
    pub fn before(self, period: &str) -> Option<api::RunSummary> {
        self.list.with(|l| l.as_ref()?.iter().rfind(|m| m.period.as_str() < period)?.run.clone())
    }

    /// The page shows something of this month.
    pub fn on(self, period: &str) {
        self.here.set(Some(period.to_owned()));
    }
}

fn of_run(r: &api::RunSummary) -> Month {
    let locked = r.status == api::Status::Locked;
    let net = short_amount(r.net.parse().unwrap_or(0.0));
    let look_at = r.errors + r.unacknowledged;
    let status = status_label(r.status);
    Month {
        id: r.id.clone(),
        period: r.period.clone(),
        locked,
        short: if locked { net.clone() } else { status.to_owned() },
        long: if locked {
            format!("{status} · {net}")
        } else if look_at > 0 {
            format!("{status} · {look_at} {}", t!("to look at", "للمراجعة"))
        } else {
            status.to_owned()
        },
        run: Some(r.clone()),
    }
}

fn of_payslip(p: &api::MyPayslip) -> Month {
    Month {
        id: p.id.clone(),
        period: p.period.clone(),
        locked: true,
        short: fmt::amount(&p.net),
        long: match &p.paid_on {
            Some(day) => format!("{} {}", t!("Paid on", "دُفعت في"), fmt::day(lang(), day)),
            None => status_label(p.status).to_owned(),
        },
        run: None,
    }
}

/// A company's month in short, always with two decimals so that the months compare: "1.38M".
fn short_amount(v: f64) -> String {
    if v.abs() >= 999_500.0 {
        format!("{:.2}{}", v / 1_000_000.0, t!("M", " مليون"))
    } else {
        crate::pages::dashboard::compact(v)
    }
}

/// Which months are shown: the newest, or for an older month the ones around it.
fn window(count: usize, current: Option<usize>) -> std::ops::Range<usize> {
    let start = count.saturating_sub(SHOWN);
    let start = match current {
        Some(i) if i < start => i.saturating_sub(SHOWN / 2),
        _ => start,
    };
    start..(start + SHOWN).min(count)
}

/// How far a coupon is from the month of the page; the narrower the screen, the fewer far ones are shown.
fn far(at: usize, current: usize) -> u8 {
    match at.abs_diff(current) {
        0 | 1 => 1,
        2..=4 => 2,
        5..=8 => 3,
        _ => 4,
    }
}

/// The month the dashboard is about: this one, or the newest there is (as the API picks it).
fn of_today(list: &[Month], today: &str) -> Option<usize> {
    list.iter().position(|m| today.starts_with(&m.period)).or(list.len().checked_sub(1))
}

#[component]
pub fn Coupons() -> impl IntoView {
    let months = expect_context::<Months>();
    let session = use_session();
    let location = use_location();
    let path = Memo::new(move |_| i18n::unlocalize(&location.pathname.get()));
    months.load();
    move || {
        let Some(list) = months.list.get() else { return waiting(path.get() != "/runs").into_any() };
        if list.is_empty() {
            return view! { <div class="coupons" aria-hidden="true"></div> }.into_any();
        }
        let path = path.get();
        let staff = session.staff();
        let base = if staff { "/runs" } else { "/payslips" };
        let by_period = |p: &str| list.iter().position(|m| m.period == p);
        let current = match path.strip_prefix('/').unwrap_or_default().split_once('/') {
            Some(("runs", id)) => list.iter().position(|m| m.id == id),
            Some(("payslips", id)) if !staff => list.iter().position(|m| m.id == id),
            Some(("payslips", _)) => months.here.get().and_then(|p| by_period(&p)),
            _ if path == "/" => of_today(&list, &fmt::uae_today()),
            _ => None,
        };
        let shown = window(list.len(), current);
        let middle = current.unwrap_or(list.len() - 1);
        let first = shown.start;
        let newest = shown.end == list.len();
        let coming = next_period(&list[list.len() - 1].period);
        let coming_far = far(list.len(), middle);
        view! {
            <nav class="coupons on-lining" aria-label=t!("Months", "الأشهر")>
                {list[shown]
                    .iter()
                    .enumerate()
                    .map(|(i, m)| {
                        let at = first + i;
                        let now = current == Some(at);
                        view! {
                            <a
                                href=i18n::href(&format!("{base}/{}", m.id))
                                class=if now { "coupon now" } else { "coupon" }
                                data-far=far(at, middle)
                                data-state=if m.locked { "locked" } else { "open" }
                                aria-current=now.then_some("page")
                                data-testid="coupon"
                            >
                                <b>
                                    {if now { fmt::period(lang(), &m.period) } else { short_month(&m.period).to_owned() }}
                                    {(!now).then(|| corner(&m.period, i == 0, m.locked))}
                                </b>
                                <span class="num">{if now { m.long.clone() } else { m.short.clone() }}</span>
                            </a>
                        }
                    })
                    .collect_view()}
                {newest.then(|| {
                    let inside = view! {
                        <b>{short_month(&coming).to_owned()}{corner(&coming, false, false)}</b>
                        <span>{t!("Coming", "قادم")}</span>
                    };
                    if session.is(api::Role::Hr) {
                        view! { <a href=i18n::href("/runs") class="coupon" data-far=coming_far data-state="coming">{inside}</a> }.into_any()
                    } else {
                        view! { <div class="coupon" data-far=coming_far data-state="coming">{inside}</div> }.into_any()
                    }
                })}
            </nav>
        }
        .into_any()
    }
}

/// Empty coupons of the same size while the months are on their way, so that nothing moves when they come.
fn waiting(with_page: bool) -> impl IntoView {
    view! {
        <div class="coupons" aria-hidden="true">
            {(0..=SHOWN)
                .map(|i| {
                    let now = with_page && i == SHOWN - 1;
                    let state = if i == SHOWN { "coming" } else { "locked" };
                    view! { <div class=if now { "coupon now" } else { "coupon" } data-far=far(i, SHOWN - 1) data-state=state></div> }
                })
                .collect_view()}
        </div>
    }
}

fn short_month(period: &str) -> &'static str {
    fmt::month_short(lang(), period.get(5..7).and_then(|m| m.parse().ok()).unwrap_or(1))
}

/// The corner of a coupon: the year on the first one and on every January, else the lock of a sealed month.
fn corner(period: &str, first: bool, locked: bool) -> AnyView {
    if first || period.ends_with("-01") {
        let year = period.get(..4).unwrap_or_default().to_owned();
        view! { <span class="num">{year}</span> }.into_any()
    } else if locked {
        view! { <Icon name="lock" class="h-[13px] w-[13px] shrink-0"/> }.into_any()
    } else {
        ().into_any()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn months(periods: &[&str]) -> Vec<Month> {
        periods
            .iter()
            .map(|p| Month {
                id: format!("run-{p}"),
                period: (*p).to_owned(),
                locked: true,
                short: String::new(),
                long: String::new(),
                run: None,
            })
            .collect()
    }

    #[test]
    fn the_strip_shows_the_newest_months() {
        assert_eq!(window(15, None), 4..15);
        assert_eq!(window(15, Some(14)), 4..15);
        assert_eq!(window(15, Some(4)), 4..15);
        assert_eq!(window(3, Some(2)), 0..3);
        assert_eq!(window(0, None), 0..0);
    }

    #[test]
    fn an_older_month_has_its_neighbours_around_it() {
        assert_eq!(window(40, Some(20)), 15..26);
        assert_eq!(window(40, Some(1)), 0..11);
        for n in 1..40 {
            for current in 0..n {
                let shown = window(n, Some(current));
                assert!(shown.contains(&current) && shown.len() == n.min(SHOWN), "{current} of {n}: {shown:?}");
            }
        }
    }

    #[test]
    fn far_coupons_leave_first() {
        assert_eq!([0, 1, 2, 4, 5, 8, 9].map(|d| far(20 - d, 20)), [1, 1, 2, 2, 3, 3, 4]);
        assert_eq!(far(21, 20), 1, "the coming month stays on a phone");
    }

    #[test]
    fn the_dashboard_is_about_this_month_or_the_newest() {
        let list = months(&["2026-10", "2026-11", "2026-12"]);
        assert_eq!(of_today(&list, "2026-11-30"), Some(1));
        assert_eq!(of_today(&list, "2027-01-02"), Some(2));
        assert_eq!(of_today(&[], "2027-01-02"), None);
    }
}
