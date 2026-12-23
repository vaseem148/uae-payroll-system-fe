//! Sign-in: one button per demo role, or an email and a password.

use crate::api::{self, ApiError};
use crate::app::{LanguageSwitch, ThemeToggle};
use crate::i18n;
use crate::session::{self, use_session};
use crate::t;
use crate::ui::ribbon::{Part, PayRibbon, Swatch};
use crate::ui::{FormError, Icon, Mark, Shown, Spinner, at_least};
use leptos::prelude::*;
use leptos_router::NavigateOptions;
use leptos_router::hooks::{use_navigate, use_query_map};

struct DemoRole {
    role: api::Role,
    testid: &'static str,
    icon: &'static str,
    title: &'static str,
    body: &'static str,
}

fn demo_roles() -> [DemoRole; 4] {
    [
        DemoRole {
            role: api::Role::Hr,
            testid: "demo-hr",
            icon: "people",
            title: t!("HR", "الموارد البشرية"),
            body: t!("Prepares the month: inputs, calculation, warnings", "تُعد الشهر: المدخلات والاحتساب والتنبيهات"),
        },
        DemoRole {
            role: api::Role::Finance,
            testid: "demo-finance",
            icon: "bank",
            title: t!("Finance approver", "المعتمد المالي"),
            body: t!("Approves, sends the WPS files, pays, locks", "يعتمد ويرسل ملفات حماية الأجور ويدفع ويقفل"),
        },
        DemoRole {
            role: api::Role::Employee,
            testid: "demo-employee",
            icon: "user",
            title: t!("Employee", "موظف"),
            body: t!("Own payslips, leave and letters, on the phone", "قسائم الراتب والإجازات والخطابات على الهاتف"),
        },
        DemoRole {
            role: api::Role::Auditor,
            testid: "demo-auditor",
            icon: "eye",
            title: t!("Auditor", "مدقق"),
            body: t!(
                "Reads everything, changes nothing, checks the log",
                "يطلع على كل شيء ولا يغير شيئًا ويتحقق من السجل"
            ),
        },
    ]
}

#[component]
pub fn Login() -> impl IntoView {
    crate::ui::dom_title(t!("Sign in", "تسجيل الدخول"));
    // Two halves side by side, or the lining above the form: the language and the theme stand at the top end of both.
    let wide = at_least(901);
    let session = use_session();
    let navigate = use_navigate();
    let query = use_query_map();
    let email = RwSignal::new(String::new());
    let password = RwSignal::new(String::new());
    let busy = RwSignal::new(None::<&'static str>);
    let error = RwSignal::new(None::<ApiError>);

    // Signed in, by the form or from the cookie of an earlier visit: on to the page they came from, or home. This is
    // the only way out, so it also works when the page was made again (another language) while the sign-in ran.
    let done = Memo::new(move |_| {
        session.me.with(|m| m.as_ref().map(|m| session::landing(query.with_untracked(|q| q.get("next")).as_deref(), m)))
    });
    Effect::new(move |_| {
        if let Some(to) = done.get() {
            navigate(&i18n::href(&to), NavigateOptions { replace: true, ..Default::default() });
        }
    });

    let finish = move |result: Result<api::SignedIn, ApiError>| {
        busy.set(None);
        match result {
            Ok(signed) => session.signed_in(signed),
            Err(e) => error.set(Some(e)),
        }
    };
    let demo = move |role: api::Role, testid: &'static str| {
        if busy.get_untracked().is_some() {
            return;
        }
        busy.set(Some(testid));
        error.set(None);
        leptos::task::spawn_local(async move {
            api::settled().await;
            finish(api::post_auth_demo(&api::Demo { role }).await);
        });
    };
    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        if busy.get_untracked().is_some() {
            return;
        }
        busy.set(Some("form"));
        error.set(None);
        let request = api::Login { email: email.get_untracked().trim().to_owned(), password: password.get_untracked() };
        leptos::task::spawn_local(async move {
            api::settled().await;
            finish(api::post_auth_login(&request).await);
        });
    };

    view! {
        <div class="sign-in" data-testid="login">
            // The lining of an envelope: what Ratib is, and a payslip that comes out and explains itself.
            <section class="sign-left lining">
                <div class="flex items-center justify-between">
                    <p class="logo !text-2xl max-md:!text-[1.1875rem]"><Mark class="h-[34px] w-[34px]"/>{t!("Ratib", "راتب")}</p>
                    {move || (!wide.get()).then(|| view! {
                        <div class="flex gap-1.5">
                            <LanguageSwitch class="window"/>
                            <ThemeToggle class="window sq"/>
                        </div>
                    })}
                </div>
                <h1>{t!("Payroll in clear steps. Every number explains itself.", "الرواتب بخطوات واضحة. وكل رقم يشرح نفسه.")}</h1>
                <p class="lead">
                    {t!("From draft to approved to paid and locked, with WPS salary files, a second pair of eyes on every month, and a portal where employees see their own pay.", "من المسودة إلى الاعتماد ثم الدفع والإقفال، مع ملفات رواتب نظام حماية الأجور، ومراجعة شخص ثانٍ لكل شهر، وبوابة يرى فيها الموظفون رواتبهم.")}
                </p>
                <Envelope/>
            </section>

            <section class="sign-right">
                {move || wide.get().then(|| view! {
                    <div class="flex justify-end gap-2">
                        <LanguageSwitch/>
                        <ThemeToggle/>
                    </div>
                })}
                <div class="sheet sheet-out sign-box">
                    <h2 class="!text-2xl">{t!("Sign in", "تسجيل الدخول")}</h2>
                    <p class="muted mt-0.5">{t!("Try it with one click as one of the four roles.", "جرّبه بنقرة واحدة بأحد الأدوار الأربعة.")}</p>
                    <div class="roles">
                        {demo_roles()
                            .into_iter()
                            .map(|d| {
                                let role = d.role;
                                let testid = d.testid;
                                view! {
                                    <button
                                        class="role"
                                        data-copy=role.as_str()
                                        data-testid=testid
                                        disabled=move || busy.get().is_some()
                                        on:click=move |_| demo(role, testid)
                                    >
                                        <b>
                                            {d.title}
                                            {move || if busy.get() == Some(testid) {
                                                view! { <Spinner/> }.into_any()
                                            } else {
                                                view! { <Icon name=d.icon class="h-[18px] w-[18px] shrink-0"/> }.into_any()
                                            }}
                                        </b>
                                        <span>{d.body}</span>
                                    </button>
                                }
                            })
                            .collect_view()}
                    </div>
                    <p class="or">{t!("or with your email", "أو ببريدك الإلكتروني")}</p>
                    <form class="space-y-3" on:submit=submit>
                        <label class="block">
                            <span class="label">{t!("Email", "البريد الإلكتروني")}</span>
                            <input
                                class="field"
                                type="email"
                                name="email"
                                autocomplete="username"
                                dir="ltr"
                                required
                                data-testid="email"
                                prop:value=move || email.get()
                                on:input=move |ev| email.set(event_target_value(&ev))
                            />
                        </label>
                        <label class="block">
                            <span class="label">{t!("Password", "كلمة المرور")}</span>
                            <input
                                class="field"
                                type="password"
                                name="password"
                                autocomplete="current-password"
                                dir="ltr"
                                required
                                data-testid="password"
                                prop:value=move || password.get()
                                on:input=move |ev| password.set(event_target_value(&ev))
                            />
                        </label>
                        <FormError error=error/>
                        <button class="btn btn-primary !mt-4 w-full" type="submit" data-testid="sign-in" disabled=move || busy.get().is_some()>
                            {move || if busy.get() == Some("form") { t!("Signing in…", "جارٍ تسجيل الدخول…") } else { t!("Sign in", "تسجيل الدخول") }}
                        </button>
                    </form>
                </div>
                <p class="small mt-[18px] text-center">
                    <a class="reach muted underline underline-offset-[3px] hover:text-ink" href=i18n::href("/about")>{t!("How Ratib works, and the rules it follows", "كيف يعمل راتب والقواعد التي يتبعها")}</a>
                </p>
                // On a phone the envelope is not there, so its note stands here.
                <p class="muted small mt-3 text-center min-[901px]:hidden">
                    {t!("A demo with a fictional company and fictional people. Not legal advice.", "عرض تجريبي لشركة وأشخاص من الخيال. ليس استشارة قانونية.")}
                </p>
            </section>
        </div>
    }
}

/// The example on the sign-in page, as the API explains such a payslip: 8 hours on National Day with a basic wage of
/// 9,000.00 and 4,500.00 in allowances.
const HOLIDAY_PAY: &str = "600.00";
const HOLIDAY_HOUR: &str = "56.25 + 37.5 × 50%";

/// An open pay envelope: a payslip with one line, the lilac copy that says how it was worked out, and in the window of
/// the envelope the note that this is a demo. Decoration for the eye, so it is not read out; the note is.
#[component]
fn Envelope() -> impl IntoView {
    let parts = [
        (Part::Basic, "9000.00"),
        (Part::Housing, "3600.00"),
        (Part::Transport, "900.00"),
        (Part::Overtime, HOLIDAY_PAY),
    ];
    view! {
        <div class="sign-env">
            <div class="papers" aria-hidden="true">
                <div class="paper white">
                    <p class="over">{t!("Payslip", "قسيمة الراتب")}</p>
                    <p class="mt-2.5 font-semibold">{t!("Work on a public holiday, 8 hours", "عمل في عطلة رسمية، 8 ساعات")}</p>
                    <p class="amount num mt-3" style="--as:3.1rem">
                        <span class="explainable">{Shown(&crate::format::money(i18n::lang(), HOLIDAY_PAY))}</span>
                    </p>
                    <div class="mt-6"><PayRibbon parts=parts.map(|(p, v)| (p, v.to_owned())).to_vec() height=20/></div>
                    {parts
                        .into_iter()
                        .take(3)
                        .map(|(p, v)| view! {
                            <p class="flex items-center gap-2 border-b border-line py-[9px]">
                                <Swatch part=p/>
                                {p.label()}
                                <span class="num ms-auto font-semibold">{crate::format::amount(v)}</span>
                            </p>
                        })
                        .collect_view()}
                </div>
                <div class="paper lilac">
                    <p class="font-bold text-brand">{t!("How this was worked out", "كيف تم احتساب هذا")}</p>
                    <p class="num mt-[11px] w-fit max-w-full rounded-[9px] bg-surface px-3 py-[9px] font-[650] max-xl:text-[0.8125rem]" dir="ltr">{format!("8 h × ({HOLIDAY_HOUR}) = {HOLIDAY_PAY}")}</p>
                    <p class="num small mt-2" dir="ltr">"56.25 = 13,500.00 ÷ 30 ÷ 8"</p>
                    <p class="num small" dir="ltr">"37.5 = 9,000.00 ÷ 30 ÷ 8"</p>
                    <p class="muted mt-[9px] border-t border-why-line pt-[9px] text-xs">
                        {t!("Rule: hours on a public holiday are paid at the normal wage, basic and allowances, plus 50% of the basic wage (Federal Decree-Law No. 33 of 2021, Art. 28(2), as Ratib reads it).", "القاعدة: تُدفع ساعات العمل في العطلة الرسمية بالأجر المعتاد، الأساسي مع البدلات، مضافًا إليه 50% من الأجر الأساسي (المرسوم بقانون اتحادي رقم 33 لسنة 2021، المادة 28(2)، كما يفهمها راتب).")}
                    </p>
                </div>
            </div>
            <div class="pocket">
                <p class="address">
                    {t!("A demo with a fictional company and fictional people. Not legal advice.", "عرض تجريبي لشركة وأشخاص من الخيال. ليس استشارة قانونية.")}
                </p>
            </div>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Art. 28(2): the wage of a normal day, which has the allowances in it, plus half of the basic wage. In fils.
    #[test]
    fn the_example_on_the_sign_in_page_is_worked_out_by_the_law() {
        let hour = |month: i64| month / 30 / 8;
        let (whole, basic) = (hour(1_350_000), hour(900_000));
        assert_eq!((whole, basic), (5_625, 3_750));
        assert_eq!(HOLIDAY_HOUR, "56.25 + 37.5 × 50%");
        assert_eq!(8 * (whole + basic / 2), 60_000);
        assert_eq!(HOLIDAY_PAY, "600.00");
    }
}
