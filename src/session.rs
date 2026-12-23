//! Who is signed in. The access token lives in memory only (never in storage); the refresh token is an httpOnly
//! cookie of the API, so a reload signs the person in again without their password.

use crate::api::{self, ApiError};
use leptos::prelude::*;

#[derive(Clone, Copy)]
pub struct Session {
    pub me: RwSignal<Option<api::Me>>,
    /// False until the first try to restore the session from the refresh cookie has finished.
    pub ready: RwSignal<bool>,
    /// True while the demo database is being rebuilt by the API.
    pub rebuilding: RwSignal<bool>,
    /// The API could not be asked at the start whether the session is still good.
    pub unreachable: RwSignal<bool>,
    /// The person signed out themselves (here or in another tab): the next one does not start on their last page.
    left: RwSignal<bool>,
}

/// A hint, not a secret: which account signed in on this browser (its id). A fresh visit without it does not ask the
/// API for a refresh (and get a 401), and other tabs notice when somebody signs out or somebody else signs in.
pub const HINT: &str = "ratib.signed-in";

/// Forgets the hint, after a sign-out or when the API no longer knows the session.
fn forget() {
    crate::dom::storage_remove(HINT);
}

/// What another tab did to the session, from the new value of the hint and the account of this tab.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Elsewhere {
    Nothing,
    SignedOut,
    OtherPerson,
}

pub fn elsewhere(mine: Option<&str>, hint: Option<&str>) -> Elsewhere {
    match (mine, hint) {
        (None, _) => Elsewhere::Nothing,
        (Some(_), None) => Elsewhere::SignedOut,
        (Some(mine), Some(hint)) if mine == hint => Elsewhere::Nothing,
        _ => Elsewhere::OtherPerson,
    }
}

impl Session {
    pub fn new() -> Self {
        Self {
            me: RwSignal::new(None),
            ready: RwSignal::new(false),
            rebuilding: RwSignal::new(false),
            unreachable: RwSignal::new(false),
            left: RwSignal::new(false),
        }
    }

    pub fn signed_in(self, s: api::SignedIn) {
        crate::dom::storage_set(HINT, &s.me.id);
        api::set_token(Some(s.access_token));
        self.left.set(false);
        self.unreachable.set(false);
        self.me.set(Some(s.me));
    }

    /// The person of a renewed token. When it is somebody else than before (they signed in in another tab), the app
    /// opens again for them: nothing on the page is theirs. Returns whether it is the same person.
    pub fn renewed(self, me: api::Me) -> bool {
        if self.me.with_untracked(|old| old.as_ref().is_some_and(|old| old.id != me.id)) {
            crate::dom::open(&crate::i18n::href("/"));
            return false;
        }
        crate::dom::storage_set(HINT, &me.id);
        self.me.set(Some(me));
        true
    }

    /// Asks the API for a new access token with the refresh cookie, at the start (only when someone signed in on this
    /// browser before) and again when the API could not be reached.
    pub async fn restore(self) {
        if crate::dom::storage_get(HINT).is_some() {
            let outcome = api::refresh().await;
            if outcome == api::Refreshed::Refused {
                forget();
            }
            self.unreachable.set(outcome == api::Refreshed::Unreachable);
        }
        self.ready.set(true);
    }

    /// Ends the session at the API. Without an answer the session still lives (its cookie cannot be removed from
    /// here), so the person stays signed in and is told.
    pub async fn sign_out(self) -> Result<(), ApiError> {
        api::settled().await;
        api::post_auth_logout().await?;
        self.gone();
        Ok(())
    }

    /// The person signed out, here or in another tab.
    pub fn gone(self) {
        self.left.set(true);
        self.ended();
    }

    /// The session is over: the API refused it, or the person signed out.
    pub fn ended(self) {
        forget();
        api::set_token(None);
        self.me.set(None);
    }

    /// Where to go on after the next sign-in, from the address of now: nowhere special after a sign-out.
    pub fn login_href(self, path: &str, search: &str) -> String {
        let login = crate::i18n::href("/login");
        let here = crate::i18n::unlocalize(path);
        if self.left.get_untracked() || (here == "/" && search.is_empty()) {
            return login;
        }
        let search = search.trim_start_matches('?');
        let here = if search.is_empty() { here } else { format!("{here}?{search}") };
        format!("{login}?next={}", api::encode(&here))
    }

    /// Whether the signed-in person has a role (tracked).
    pub fn is(self, role: api::Role) -> bool {
        self.me.with(|m| m.as_ref().is_some_and(|m| m.roles.contains(&role)))
    }

    /// HR, finance and auditors see the whole company.
    pub fn staff(self) -> bool {
        self.me.with(|m| m.as_ref().is_some_and(|m| roles_are_staff(&m.roles)))
    }

    pub fn employee_id(self) -> Option<String> {
        self.me.with(|m| m.as_ref().and_then(|m| m.employee.as_ref().map(|e| e.id.clone())))
    }

    /// Managers decide their team's leave from the portal.
    pub fn manages(self) -> bool {
        self.me.with(|m| m.as_ref().and_then(|m| m.employee.as_ref()).is_some_and(|e| e.team_size > 0))
    }
}

pub fn roles_are_staff(roles: &[api::Role]) -> bool {
    roles.iter().any(|r| matches!(r, api::Role::Hr | api::Role::Finance | api::Role::Auditor))
}

/// Where a person lands after signing in: the company dashboard for staff, the portal for everybody else.
pub fn home_of(roles: &[api::Role]) -> &'static str {
    if roles_are_staff(roles) { "/" } else { "/me" }
}

/// A place in the app and the roles that may open it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Area {
    Dashboard,
    Runs,
    Employees,
    Leave,
    Eos,
    Reports,
    Imports,
    Audit,
    Portal,
}

impl Area {
    pub const ALL: [Self; 9] = [
        Self::Dashboard,
        Self::Runs,
        Self::Employees,
        Self::Leave,
        Self::Eos,
        Self::Reports,
        Self::Imports,
        Self::Audit,
        Self::Portal,
    ];

    pub fn path(self) -> &'static str {
        match self {
            Self::Dashboard => "/",
            Self::Runs => "/runs",
            Self::Employees => "/employees",
            Self::Leave => "/leave",
            Self::Eos => "/eos",
            Self::Reports => "/reports",
            Self::Imports => "/imports",
            Self::Audit => "/audit",
            Self::Portal => "/me",
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            Self::Dashboard => "home",
            Self::Runs => "runs",
            Self::Employees => "people",
            Self::Leave => "calendar",
            Self::Eos => "hourglass",
            Self::Reports => "chart",
            Self::Imports => "upload",
            Self::Audit => "shield",
            Self::Portal => "user",
        }
    }

    /// The same rules as the API: showing a link the role cannot use would only lead to an error.
    pub fn allowed(self, roles: &[api::Role], has_employee: bool, team_size: i64) -> bool {
        use api::Role::*;
        let any = |list: &[api::Role]| roles.iter().any(|r| list.contains(r));
        match self {
            Self::Dashboard | Self::Runs | Self::Employees | Self::Eos | Self::Reports | Self::Audit => {
                any(&[Hr, Finance, Auditor])
            }
            Self::Leave => any(&[Hr, Finance, Auditor]) || team_size > 0,
            Self::Imports => any(&[Hr, Auditor]),
            Self::Portal => has_employee,
        }
    }
}

impl Area {
    /// The area an address of the app belongs to, without the language prefix.
    pub fn of_path(path: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|a| match a.path() {
            "/" => path == "/",
            root => path == root || path.strip_prefix(root).is_some_and(|rest| rest.starts_with('/')),
        })
    }
}

/// Where a person lands after signing in: on the page they came from (`next`), when it is a page of this app that
/// their role may open, and at home otherwise. `next` comes from the address, so anybody can have written it: other
/// sites (`//host`, `/\host`) and the sign-in page itself are never followed.
pub fn landing(next: Option<&str>, me: &api::Me) -> String {
    let home = home_of(&me.roles).to_owned();
    let Some(next) = next.filter(|n| n.starts_with('/') && !n.chars().any(|c| c == '\\' || c.is_control())) else {
        return home;
    };
    let (path, rest) = next.find(['?', '#']).map_or((next, ""), |at| next.split_at(at));
    let path = crate::i18n::unlocalize(path);
    let team = me.employee.as_ref().map_or(0, |e| e.team_size);
    let open = path.starts_with("/payslips/")
        || Area::of_path(&path).is_some_and(|a| a.allowed(&me.roles, me.employee.is_some(), team));
    if open && !path.contains("//") { format!("{path}{rest}") } else { home }
}

pub fn use_session() -> Session {
    expect_context::<Session>()
}

#[cfg(test)]
mod tests {
    use super::*;
    use api::Role::*;

    #[test]
    fn staff_land_on_the_dashboard_and_employees_on_the_portal() {
        assert_eq!(home_of(&[Hr]), "/");
        assert_eq!(home_of(&[Employee, Finance]), "/");
        assert_eq!(home_of(&[Employee]), "/me");
        assert_eq!(home_of(&[]), "/me");
    }

    fn person(roles: &[api::Role], team: Option<i64>) -> api::Me {
        let text = || api::Text { en: "Fictional".into(), ar: String::new() };
        api::Me {
            email: "somebody@example.ae".into(),
            employee: team.map(|team_size| api::MeEmployee {
                branch: text(),
                department: text(),
                employee_no: "QEF1".into(),
                id: "e1".into(),
                job_title: text(),
                join_date: "2024-01-01".into(),
                manager: None,
                name: text(),
                team_size,
            }),
            id: "u1".into(),
            name: text(),
            roles: roles.to_vec(),
        }
    }

    #[test]
    fn signing_in_leads_back_to_the_same_place() {
        let hr = person(&[Hr, Employee], Some(0));
        assert_eq!(landing(None, &hr), "/");
        assert_eq!(landing(Some("/runs/7"), &hr), "/runs/7");
        assert_eq!(landing(Some("/reports?tab=cost"), &hr), "/reports?tab=cost");
        assert_eq!(landing(Some("/ar/runs"), &hr), "/runs", "the language comes from the switch only");
        assert_eq!(landing(Some("/payslips/9"), &hr), "/payslips/9");
    }

    #[test]
    fn signing_in_never_leads_out_of_the_app_or_to_a_page_of_another_role() {
        let hr = person(&[Hr], None);
        for next in [
            "//example.org",
            "/\\example.org",
            "/\t/example.org",
            "https://example.org",
            "javascript:alert(1)",
            "",
            "/login",
            "/login?next=/runs",
            "/ar//example.org",
            "/runs//example.org",
            "/no-such-page",
            "/runsaway",
            "/me",
        ] {
            assert_eq!(landing(Some(next), &hr), "/", "{next}");
        }
        let employee = person(&[Employee], Some(0));
        assert_eq!(landing(Some("/runs/7"), &employee), "/me");
        assert_eq!(landing(Some("/leave"), &employee), "/me");
        assert_eq!(landing(Some("/me?tab=leave"), &employee), "/me?tab=leave");
        assert_eq!(landing(Some("/leave"), &person(&[Employee], Some(4))), "/leave");
    }

    #[test]
    fn other_tabs_follow_a_sign_out_and_another_person() {
        assert_eq!(elsewhere(Some("a"), Some("a")), Elsewhere::Nothing);
        assert_eq!(elsewhere(Some("a"), None), Elsewhere::SignedOut);
        assert_eq!(elsewhere(Some("a"), Some("b")), Elsewhere::OtherPerson);
        assert_eq!(elsewhere(None, Some("b")), Elsewhere::Nothing);
        assert_eq!(elsewhere(None, None), Elsewhere::Nothing);
    }

    #[test]
    fn links_follow_the_roles_of_the_api() {
        assert!(Area::Runs.allowed(&[Auditor], false, 0));
        assert!(!Area::Runs.allowed(&[Employee], true, 0));
        assert!(Area::Imports.allowed(&[Hr], true, 0));
        assert!(!Area::Imports.allowed(&[Finance], false, 0));
        assert!(!Area::Leave.allowed(&[Employee], true, 0));
        assert!(Area::Leave.allowed(&[Employee], true, 3));
        assert!(Area::Portal.allowed(&[Employee], true, 0));
        assert!(!Area::Portal.allowed(&[Auditor], false, 0));
        assert!(Area::ALL.iter().all(|a| a.path().starts_with('/')));
    }
}
