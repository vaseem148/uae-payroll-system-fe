//! The app: contexts, the routes (every page twice, once under `/ar`), the frame: the lining of the envelope with the
//! bar and the months, and below it the page.

use crate::api;
use crate::dom;
use crate::i18n::{self, Lang};
use crate::pages;
use crate::session::{Area, Elsewhere, HINT, Session, elsewhere, use_session};
use crate::t;
use crate::ui::coupons::{Coupons, Months};
use crate::ui::palette::{Palette, PaletteHost, area_name};
use crate::ui::{Empty, Icon, Mark, ToastHost, Toasts, initials, over_page, tab_icon, use_toasts};
use leptos::prelude::*;
use leptos_router::NavigateOptions;
use leptos_router::components::{Outlet, ParentRoute, Route, Router, Routes};
use leptos_router::hooks::{use_location, use_navigate};
use leptos_router::path;

#[derive(Clone, Copy)]
pub struct Theme(pub RwSignal<&'static str>);

impl Theme {
    pub fn toggle(self) {
        let next = if self.0.get_untracked() == "dark" { "light" } else { "dark" };
        self.0.set(next);
        // Stored only when chosen, so that until then the system setting decides.
        dom::storage_set("ratib.theme", next);
    }
}

fn initial_theme() -> &'static str {
    match dom::storage_get("ratib.theme").as_deref() {
        Some("dark") => "dark",
        Some("light") => "light",
        _ => {
            if dom::prefers_dark() {
                "dark"
            } else {
                "light"
            }
        }
    }
}

/// Every route twice: under `/ar` (Arabic, right to left) and at the root (English). The language root of each
/// half sets the language before anything inside it is made.
macro_rules! routes_twice {
    ($($r:tt)*) => {
        view! {
            <Routes fallback=|| view! { <pages::NotFound/> }>
                <ParentRoute path=path!("/ar") view=|| view! { <LangRoot lang=Lang::Ar/> }>
                    $($r)*
                </ParentRoute>
                <ParentRoute path=path!("") view=|| view! { <LangRoot lang=Lang::En/> }>
                    $($r)*
                </ParentRoute>
            </Routes>
        }
    };
}

#[component]
pub fn App() -> impl IntoView {
    let session = Session::new();
    provide_context(session);
    provide_context(Toasts::new());
    let palette = Palette { open: RwSignal::new(false) };
    provide_context(palette);
    let theme = Theme(RwSignal::new(initial_theme()));
    provide_context(theme);
    Effect::new(move |_| dom::set_theme(theme.0.get()));

    api::set_hooks(api::Hooks {
        signed_out: Some(Box::new(move || session.ended())),
        rebuilding: Some(Box::new(move |on| session.rebuilding.set(on))),
        refreshed: Some(Box::new(move |me| session.renewed(me))),
    });
    leptos::task::spawn_local(session.restore());

    // Other tabs share the cookie: a sign-out or another person there counts here too.
    let tabs = window_event_listener(leptos::ev::storage, move |e| {
        if e.key().is_some_and(|k| k != HINT) {
            return;
        }
        let hint = dom::storage_get(HINT);
        match session.me.with_untracked(|m| elsewhere(m.as_ref().map(|m| m.id.as_str()), hint.as_deref())) {
            Elsewhere::Nothing => {}
            Elsewhere::SignedOut => session.gone(),
            Elsewhere::OtherPerson => dom::open(&i18n::href("/")),
        }
    });
    on_cleanup(move || tabs.remove());
    // Back online: whoever waits for the session gets it without a click.
    let online = window_event_listener(leptos::ev::online, move |_| {
        if session.unreachable.get_untracked() {
            leptos::task::spawn_local(session.restore());
        }
    });
    on_cleanup(move || online.remove());

    let scrolled = window_event_listener(leptos::ev::scroll, |_| dom::note_scroll());
    on_cleanup(move || scrolled.remove());
    let back = window_event_listener(leptos::ev::popstate, |_| dom::scroll_back());
    on_cleanup(move || back.remove());

    let keys = window_event_listener(leptos::ev::keydown, move |e| {
        if (e.ctrl_key() || e.meta_key()) && e.key().eq_ignore_ascii_case("k") {
            e.prevent_default();
            if session.me.with_untracked(Option::is_some) {
                palette.open.update(|o| *o = !*o);
            }
        }
    });
    on_cleanup(move || keys.remove());

    view! {
        <Router>
            {routes_twice! {
                <Route path=path!("login") view=pages::login::Login/>
                <Route path=path!("about") view=pages::about::About/>
                <ParentRoute path=path!("") view=AppShell>
                    <Route path=path!("") view=pages::dashboard::Home/>
                    <Route path=path!("runs") view=pages::runs::Runs/>
                    <Route path=path!("runs/:id") view=pages::run::RunPage/>
                    <Route path=path!("payslips/:id") view=pages::payslip::PayslipPage/>
                    <Route path=path!("employees") view=pages::employees::Employees/>
                    <Route path=path!("employees/:id") view=pages::employee::EmployeePage/>
                    <Route path=path!("leave") view=pages::leave::LeavePage/>
                    <Route path=path!("eos") view=pages::eos::EosPage/>
                    <Route path=path!("reports") view=pages::reports::Reports/>
                    <Route path=path!("imports") view=pages::imports::Imports/>
                    <Route path=path!("audit") view=pages::audit::Audit/>
                    <Route path=path!("me") view=pages::portal::Portal/>
                </ParentRoute>
            }}
            <Rebuilding/>
            <ToastHost/>
        </Router>
    }
}

/// The root of one language: everything below is made in it.
#[component]
fn LangRoot(lang: Lang) -> impl IntoView {
    i18n::set_lang(lang);
    dom::set_lang(lang.code(), lang.dir());
    provide_context(lang);
    view! { <Outlet/> }
}

/// While the API rebuilds the demo database: a calm notice, and a reload once it is back.
#[component]
fn Rebuilding() -> impl IntoView {
    let session = use_session();
    Effect::new(move |_| {
        if session.rebuilding.get() {
            leptos::task::spawn_local(async move {
                loop {
                    gloo_timers::future::TimeoutFuture::new(8_000).await;
                    // The health check answers during the rebuild too, and says when it is over.
                    if api::get_health().await.is_ok_and(|h| h.status == "ok") {
                        dom::reload();
                        break;
                    }
                }
            });
        }
    });
    move || {
        session.rebuilding.get().then(|| {
            view! {
                <div class="lining fixed inset-0 z-[80] grid place-items-center p-5" role="alert" data-testid="rebuilding">
                    <div class="sheet pad w-full max-w-md text-ink">
                        <Mark on_paper=true class="h-12 w-12"/>
                        <h1 class="mt-5">{t!("The demo is being reset", "يجري إعادة ضبط العرض التجريبي")}</h1>
                        <p class="muted mt-2">
                            {t!("Fresh demo data for this month is being prepared. The page comes back by itself in a minute.", "يجري إعداد بيانات تجريبية جديدة لهذا الشهر. ستعود الصفحة تلقائيًا خلال دقيقة.")}
                        </p>
                        <div class="skeleton mt-6 h-5"></div>
                    </div>
                </div>
            }
        })
    }
}

/// The signed-in part of the app. Without a session it sends the person to the sign-in page (and back afterwards).
#[component]
fn AppShell() -> impl IntoView {
    let session = use_session();
    let navigate = use_navigate();
    let location = use_location();
    let state = Memo::new(move |_| {
        if session.me.with(Option::is_some) {
            Shell::In
        } else if session.unreachable.get() {
            Shell::Unreachable
        } else if session.ready.get() {
            Shell::Out
        } else {
            Shell::Opening
        }
    });
    Effect::new(move |_| {
        if state.get() == Shell::Out {
            let to = session.login_href(&location.pathname.get_untracked(), &location.search.get_untracked());
            navigate(&to, NavigateOptions { replace: true, ..Default::default() });
        }
    });
    move || match state.get() {
        Shell::In => view! { <Chrome/> }.into_any(),
        Shell::Unreachable => view! { <Unreachable/> }.into_any(),
        Shell::Opening | Shell::Out => view! { <Splash/> }.into_any(),
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Shell {
    /// Nobody knows yet whether the session is still good.
    Opening,
    In,
    Out,
    /// The API could not be asked: the session may be good, so this is not the time for the sign-in page.
    Unreachable,
}

/// No connection at the start: say it, and go on as soon as the API answers.
#[component]
fn Unreachable() -> impl IntoView {
    let session = use_session();
    let busy = RwSignal::new(false);
    let retry = move |_| {
        if busy.get_untracked() {
            return;
        }
        busy.set(true);
        leptos::task::spawn_local(async move {
            session.restore().await;
            busy.set(false);
        });
    };
    view! {
        <BareFrame>
            <main class="desk" data-testid="session-unreachable">
                <div class="sheet pad">
                    <Empty
                        title=t!("Ratib cannot be reached", "تعذر الوصول إلى راتب")
                        body=t!("You are still signed in. Check your connection and try again.", "ما زلت مسجل الدخول. تحقق من الاتصال وحاول مرة أخرى.")
                        icon="refresh"
                    >
                        <button class="btn btn-primary" data-testid="session-retry" disabled=move || busy.get() on:click=retry>
                            {t!("Try again", "حاول مرة أخرى")}
                        </button>
                    </Empty>
                </div>
            </main>
        </BareFrame>
    }
}

/// While nobody knows yet whether the session is still good: the frame of the page that is about to come.
#[component]
fn Splash() -> impl IntoView {
    view! {
        <div class="app" data-frame="plain" aria-busy="true">
            <div class="lining lining-bg"></div>
            <header class="lining lining-bar">
                <div class="topbar">
                    <span class="logo"><Mark/>{t!("Ratib", "راتب")}</span>
                    <p class="text-on-lining-2">{t!("Opening Ratib…", "جارٍ فتح راتب…")}</p>
                </div>
            </header>
            // Only when it takes a while: a page that opens at once does not flicker.
            <main class="desk late" aria-hidden="true">
                <div class="sheet pad">
                    <div class="skeleton h-5 w-40"></div>
                    <div class="skeleton mt-4 h-12 w-72 max-w-full"></div>
                    <div class="skeleton mt-6 h-5"></div>
                    <div class="skeleton mt-3 h-5 w-2/3"></div>
                </div>
            </main>
        </div>
    }
}

pub fn role_label(r: api::Role) -> &'static str {
    match r {
        api::Role::Hr => t!("HR", "الموارد البشرية"),
        api::Role::Finance => t!("Finance approver", "معتمد مالي"),
        api::Role::Employee => t!("Employee", "موظف"),
        api::Role::Auditor => t!("Auditor", "مدقق"),
    }
}

/// A link in the navigation, marked as the current page when the address is inside it: in the bar, in the phone's
/// bottom bar, or as a row of the menu.
#[component]
fn NavLink(area: Area, class: &'static str) -> impl IntoView {
    // From the menu the address takes the place of the menu's own entry in the history.
    let replace = class == "menu";
    let session = use_session();
    let location = use_location();
    let href = i18n::href(area.path());
    let path = area.path();
    let current = move || {
        let here = i18n::unlocalize(&location.pathname.get());
        let on = if path == "/" { here == "/" } else { here == path || here.starts_with(&format!("{path}/")) };
        // A payslip opened from a run belongs to the run, one's own to the portal.
        let slips = if session.staff() { "/runs" } else { "/me" };
        let on = on || (path == slips && here.starts_with("/payslips/"));
        on.then_some("page")
    };
    // The phone's bar has room for one short word.
    let label = match area {
        Area::Dashboard if class.is_empty() => t!("Dashboard", "اللوحة"),
        Area::Runs if class.is_empty() => t!("Payroll", "المسيرات"),
        _ => area_name(area, session.staff()),
    };
    let icon = match class {
        "nav-link" => None,
        "menu" => Some("h-[18px] w-[18px] shrink-0"),
        _ => Some("h-5 w-5"),
    };
    view! {
        <a href=href class=class prop:replace=replace aria-current=current data-testid=format!("nav-{}", if path == "/" { "dashboard" } else { path.trim_start_matches('/') })>
            {icon.map(|c| view! { <Icon name=area.icon() class=c/> })}
            <span class="max-w-full truncate">{label}</span>
        </a>
    }
}

/// A page of the portal in the phone's bar and in the menu, for people who have nothing but the portal.
#[component]
fn PortalLink(tab: &'static str, label: &'static str, class: &'static str) -> impl IntoView {
    let location = use_location();
    let asked = pages::query("tab");
    let current = move || {
        let here = i18n::unlocalize(&location.pathname.get());
        let on = match tab {
            // An address with a tab that is not there shows the first page.
            "home" => {
                here == "/me" && !pages::portal::sections(true).iter().any(|(t, _)| *t != tab && *t == asked.get())
            }
            "payslips" => here.starts_with("/payslips/") || (here == "/me" && asked.get() == tab),
            _ => here == "/me" && asked.get() == tab,
        };
        on.then_some("page")
    };
    let icon = if class == "menu" { "h-[18px] w-[18px] shrink-0" } else { "h-5 w-5" };
    let href = if tab == "home" { "/me".to_owned() } else { format!("/me?tab={tab}") };
    view! {
        <a href=i18n::href(&href) class=class prop:replace=class == "menu" aria-current=current data-testid=format!("nav-me-{tab}")>
            <Icon name=tab_icon(tab) class=icon/>
            <span class="max-w-full truncate">{label}</span>
        </a>
    }
}

#[component]
pub fn LanguageSwitch(#[prop(optional)] class: &'static str) -> impl IntoView {
    let location = use_location();
    let target = i18n::lang().other();
    let href = move || i18n::switch_href(&location.pathname.get(), &location.search.get());
    let globe = class.is_empty();
    let class = if globe { "btn btn-ghost btn-sm" } else { class };
    view! {
        <a href=href class=class lang=target.code() hreflang=target.code() data-testid="lang-switch">
            {globe.then(|| view! { <Icon name="globe" class="h-4 w-4"/> })}
            <span>{target.name()}</span>
        </a>
    }
}

#[component]
pub fn ThemeToggle(#[prop(default = "btn btn-ghost btn-sm !px-2.5")] class: &'static str) -> impl IntoView {
    let theme = expect_context::<Theme>();
    view! {
        <button
            class=class
            data-testid="theme-toggle"
            aria-label=move || if theme.0.get() == "dark" { t!("Switch to the light theme", "التبديل إلى المظهر الفاتح") } else { t!("Switch to the dark theme", "التبديل إلى المظهر الداكن") }
            on:click=move |_| theme.toggle()
        >
            {move || {
                let name = if theme.0.get() == "dark" { "sun" } else { "moon" };
                view! { <Icon name=name class="h-[17px] w-[17px]"/> }
            }}
        </button>
    }
}

/// The frame of the signed-in part: the lining with the bar and the months, the page, the phone's bar, the menu.
#[component]
fn Chrome() -> impl IntoView {
    let session = use_session();
    let palette = expect_context::<Palette>();
    let theme = expect_context::<Theme>();
    let toasts = use_toasts();
    let menu = RwSignal::new(false);
    let location = use_location();
    provide_context(Months::new(session));
    Effect::new(move |_| {
        location.pathname.track();
        location.search.track();
        menu.set(false);
    });
    let frame = Memo::new(move |_| frame_of(&i18n::unlocalize(&location.pathname.get()), session.staff()));

    let areas = Memo::new(move |_| {
        session.me.with(|m| {
            m.as_ref()
                .map(|m| {
                    let team = m.employee.as_ref().map(|e| e.team_size).unwrap_or(0);
                    let mut areas: Vec<_> =
                        Area::ALL.into_iter().filter(|a| a.allowed(&m.roles, m.employee.is_some(), team)).collect();
                    // Who only has a portal starts there.
                    if !session.staff() {
                        areas.sort_by_key(|a| *a != Area::Portal);
                    }
                    areas
                })
                .unwrap_or_default()
        })
    });
    // The phone's bottom bar: the four most used places of the role.
    let primary = Memo::new(move |_| {
        let all = areas.get();
        let staff = session.staff();
        let order: &[Area] = if session.is(api::Role::Auditor) && !session.is(api::Role::Hr) {
            &[Area::Dashboard, Area::Audit, Area::Runs, Area::Reports]
        } else if session.is(api::Role::Finance) && !session.is(api::Role::Hr) {
            &[Area::Dashboard, Area::Runs, Area::Reports, Area::Employees]
        } else if staff {
            &[Area::Dashboard, Area::Runs, Area::Employees, Area::Leave]
        } else {
            &[]
        };
        order.iter().copied().filter(|a| all.contains(a)).collect::<Vec<_>>()
    });

    // Who only has the portal finds its pages there, within reach of the thumb.
    let sections =
        Memo::new(move |_| if session.staff() { Vec::new() } else { pages::portal::sections(session.manages()) });
    let in_bar = move || {
        let last = if session.manages() { "team" } else { "letters" };
        sections.get().into_iter().filter(move |(tab, _)| matches!(*tab, "home" | "payslips" | "leave") || *tab == last)
    };

    // The shell leads to the sign-in page as soon as nobody is signed in.
    let sign_out = Callback::new(move |()| {
        leptos::task::spawn_local(async move {
            if session.sign_out().await.is_err() {
                toasts.fail(t!(
                    "You are still signed in: the server could not be reached. Try again.",
                    "ما زلت مسجل الدخول: تعذر الوصول إلى الخادم. حاول مرة أخرى."
                ));
            }
        });
    });
    over_page(menu.into(), "menu", move || menu.set(false));

    let person = Memo::new(move |_| session.me.with(|m| m.as_ref().map(|m| i18n::text(&m.name)).unwrap_or_default()));
    let roles = move || {
        session.me.with(|m| {
            m.as_ref()
                .map(|m| m.roles.iter().map(|r| role_label(*r)).collect::<Vec<_>>().join(" · "))
                .unwrap_or_default()
        })
    };
    let copy = move || session.me.with(|m| m.as_ref().map_or("employee", |m| role_copy(&m.roles)));
    let letters = move || initials(&person.get());
    let who = move || {
        view! {
            <b aria-hidden="true">{letters}</b>
            <span>
                <span data-testid="me-name">{move || person.get()}</span>
                <small data-testid="me-roles">{roles}</small>
            </span>
        }
    };
    // The chip of somebody with a personal file leads to it.
    let has_file = Memo::new(move |_| session.employee_id().is_some());

    view! {
        <a href="#main" class="sr-only focus:not-sr-only focus:fixed focus:top-2 focus:start-2 focus:z-[90] focus:rounded-lg focus:bg-surface focus:px-3 focus:py-2">
            {t!("Skip to the content", "انتقل إلى المحتوى")}
        </a>
        <div class="app" data-frame=move || frame.get()>
            <div class="lining lining-bg"></div>
            <header class="lining lining-bar">
                <div class="topbar">
                    <Logo/>
                    <nav aria-label=t!("Main", "الرئيسية")>
                        {move || areas.get().into_iter().map(|a| view! { <NavLink area=a class="nav-link"/> }).collect_view()}
                    </nav>
                    <div class="tools">
                        <button class="window" data-testid="palette-open" aria-label=t!("Search or jump to", "ابحث أو انتقل إلى") on:click=move |_| palette.open.set(true)>
                            <Icon name="search" class="h-4 w-4"/>
                            <span class="kbd wide" dir="ltr">"Ctrl K"</span>
                        </button>
                        <LanguageSwitch class="window"/>
                        <ThemeToggle class="window sq wide"/>
                        <a class="window sq wide" href=i18n::href("/about") data-testid="nav-about" aria-label=t!("About and rules", "عن التطبيق والقواعد") title=t!("About and rules", "عن التطبيق والقواعد")>
                            <Icon name="info" class="h-[17px] w-[17px]"/>
                        </a>
                        {move || {
                            if has_file.get() {
                                view! { <a class="who wide" data-copy=copy href=i18n::href("/me") title=t!("My pay", "راتبي")>{who}</a> }.into_any()
                            } else {
                                view! { <div class="who wide" data-copy=copy>{who}</div> }.into_any()
                            }
                        }}
                        <button class="who xl:hidden" data-copy=copy aria-label=t!("Open the menu", "افتح القائمة") data-testid="menu" on:click=move |_| menu.set(true)>
                            <b aria-hidden="true">{letters}</b>
                        </button>
                        <button class="window sq" aria-label=t!("Sign out", "تسجيل الخروج") title=t!("Sign out", "تسجيل الخروج") data-testid="sign-out" on:click=move |_| sign_out.run(())>
                            <Icon name="logout" class="flip h-[17px] w-[17px]"/>
                        </button>
                    </div>
                </div>
            </header>
            {move || (frame.get() == "months").then(|| view! { <Coupons/> })}
            <main id="main" class="desk">
                <Outlet/>
            </main>
            // The bottom bar of phones and tablets.
            <nav class="bottom" aria-label=t!("Quick", "سريع")>
                {move || primary.get().into_iter().map(|a| view! { <NavLink area=a class=""/> }).collect_view()}
                {move || in_bar().map(|(tab, label)| view! { <PortalLink tab=tab label=label class=""/> }).collect_view()}
                <button data-testid="nav-more" on:click=move |_| menu.set(true)>
                    <Icon name="menu" class="h-5 w-5"/>
                    <span>{t!("More", "المزيد")}</span>
                </button>
            </nav>
        </div>
        // The menu on phones and tablets.
        {move || {
            menu.get().then(|| {
                view! {
                    <div class="scrim z-40 xl:hidden" on:click=move |_| menu.set(false)></div>
                    <aside id="menu" tabindex="-1" role="dialog" aria-modal="true" class="menu-in fixed inset-y-0 start-0 z-50 flex w-80 max-w-[86vw] flex-col overflow-y-auto bg-surface shadow-over outline-none xl:hidden" aria-label=t!("Menu", "القائمة") data-testid="menu-drawer">
                        <div class="lining flex items-center justify-between px-4 py-4">
                            <div class="who !h-11" data-copy=copy>{who}</div>
                            <button class="window sq" aria-label=t!("Close the menu", "أغلق القائمة") on:click=move |_| menu.set(false)>
                                <Icon name="x" class="h-[17px] w-[17px]"/>
                            </button>
                        </div>
                        <nav class="py-3" aria-label=t!("Main", "الرئيسية")>
                            {sections.get().into_iter().map(|(tab, label)| view! { <PortalLink tab=tab label=label class="menu"/> }).collect_view()}
                            {areas
                                .get()
                                .into_iter()
                                .filter(|a| *a != Area::Portal || session.staff())
                                .map(|a| view! { <NavLink area=a class="menu"/> })
                                .collect_view()}
                        </nav>
                        <div class="dotted-top mt-auto py-3">
                            <a href=i18n::href("/about") class="menu" prop:replace=true>
                                <Icon name="info" class="h-[18px] w-[18px] shrink-0"/>
                                <span>{t!("About and rules", "عن التطبيق والقواعد")}</span>
                            </a>
                            <button class="menu w-full" on:click=move |_| { menu.set(false); theme.toggle(); }>
                                <Icon name="moon" class="h-[18px] w-[18px] shrink-0"/>
                                {t!("Light or dark theme", "المظهر الفاتح أو الداكن")}
                            </button>
                        </div>
                    </aside>
                }
            })
        }}
        <PaletteHost toggle_theme=Callback::new(move |_| theme.toggle()) sign_out=sign_out/>
    }
}

/// Shown instead of a page the role may not open (the API would refuse it anyway).
#[component]
pub fn NotAllowed() -> impl IntoView {
    view! {
        <div class="sheet pad" data-testid="not-allowed">
            <Empty
                title=t!("This page is not for your role", "هذه الصفحة ليست لدورك")
                body=t!("Ask HR if you think you should see it.", "اسأل الموارد البشرية إذا كنت تعتقد أنه يجب أن تراها.")
                icon="lock"
            />
        </div>
    }
}

/// Whether the signed-in person may open an area.
pub fn allowed(area: Area) -> bool {
    let session = use_session();
    session.me.with_untracked(|m| {
        m.as_ref().is_some_and(|m| {
            let team = m.employee.as_ref().map(|e| e.team_size).unwrap_or(0);
            area.allowed(&m.roles, m.employee.is_some(), team)
        })
    })
}

/// The lining with the bar, for pages outside the signed-in part: the logo, the language, the theme, and a sheet below.
#[component]
pub fn BareFrame(#[prop(optional)] tools: Option<Children>, children: Children) -> impl IntoView {
    view! {
        <div class="app" data-frame="plain">
            <div class="lining lining-bg"></div>
            <header class="lining lining-bar">
                <div class="topbar">
                    <Logo/>
                    <div class="tools">
                        {tools.map(|t| t())}
                        <LanguageSwitch class="window"/>
                        <ThemeToggle class="window sq"/>
                    </div>
                </div>
            </header>
            {children()}
        </div>
    }
}

/// The mark and the name, leading home.
#[component]
fn Logo() -> impl IntoView {
    view! {
        <a href=i18n::href("/") class="logo" aria-label=t!("Ratib, home", "راتب، الرئيسية")>
            <Mark/>
            {t!("Ratib", "راتب")}
        </a>
    }
}

/// The paper of a role: the same colour on the sign-in page and on the chip of the person.
fn role_copy(roles: &[api::Role]) -> &'static str {
    let order = [
        (api::Role::Hr, "hr"),
        (api::Role::Finance, "finance"),
        (api::Role::Auditor, "auditor"),
        (api::Role::Employee, "employee"),
    ];
    order.into_iter().find(|(r, _)| roles.contains(r)).map_or("employee", |(_, name)| name)
}

/// What lies behind the top of a page: the strip of the months, the greeting of the portal, or only a little lining.
fn frame_of(path: &str, staff: bool) -> &'static str {
    match path.trim_start_matches('/').split('/').next().unwrap_or_default() {
        "" if staff => "months",
        "runs" | "payslips" => "months",
        "me" => "portal",
        _ => "plain",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_months_stand_above_the_pages_of_a_month() {
        assert_eq!(frame_of("/", true), "months");
        assert_eq!(frame_of("/", false), "plain");
        assert_eq!(frame_of("/runs/0190", true), "months");
        assert_eq!(frame_of("/payslips/0190", false), "months");
        assert_eq!(frame_of("/me", false), "portal");
        assert_eq!(frame_of("/employees", true), "plain");
    }

    #[test]
    fn a_role_has_one_paper() {
        assert_eq!(role_copy(&[api::Role::Employee, api::Role::Hr]), "hr");
        assert_eq!(role_copy(&[api::Role::Employee]), "employee");
        assert_eq!(role_copy(&[api::Role::Auditor]), "auditor");
    }
}
