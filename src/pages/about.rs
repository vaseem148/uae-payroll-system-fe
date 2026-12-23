//! What Ratib is, the rules it follows with their sources, and what it is not (legal advice).

use super::{Loaded, show};
use crate::api;
use crate::app::BareFrame;
use crate::i18n;
use crate::session::use_session;
use crate::t;
use crate::ui::explain::verification;
use crate::ui::ribbon::{Legend, Part, PayRibbon};
use crate::ui::{Icon, day};
use leptos::prelude::*;

#[component]
pub fn About() -> impl IntoView {
    crate::ui::dom_title(t!("About", "عن راتب"));
    let session = use_session();
    let rules = Loaded::new(api::get_rules);
    let back = move || if session.me.with(Option::is_some) { i18n::href("/") } else { i18n::href("/login") };

    let example = || {
        [
            (Part::Basic, "4600.00"),
            (Part::Housing, "1600.00"),
            (Part::Transport, "500.00"),
            (Part::Overtime, "210.95"),
            (Part::Off, "1340.00"),
        ]
        .map(|(p, v)| (p, v.to_owned()))
        .to_vec()
    };

    view! {
        <BareFrame tools=Box::new(move || view! {
            <a href=back class="window" data-testid="about-back">
                <Icon name="back" class="flip h-4 w-4"/>
                {t!("Back", "رجوع")}
            </a>
        }.into_any())>
            <main id="main" class="desk">
                <section class="sheet sheet-out pad">
                    <p class="over mb-1">{t!("About", "عن التطبيق")}</p>
                    <h1>{t!("A payroll that shows its work", "نظام رواتب يُظهر طريقة عمله")}</h1>
                    <p class="muted mt-3 max-w-4xl">
                        {t!("Ratib runs a UAE payroll month in clear steps: HR calculates and explains the changes, a finance approver who did not prepare the month approves it, the WPS salary files go to the bank, the month is marked paid and then locked. Every amount on a payslip carries its explanation: the formula with the numbers filled in, what went in, and the rule with its source.", "يدير راتب شهر الرواتب في الإمارات بخطوات واضحة: تحتسب الموارد البشرية الرواتب وتشرح التغييرات، ويعتمدها معتمد مالي لم يُعد الشهر، وتذهب ملفات رواتب نظام حماية الأجور إلى البنك، ثم يُسجل الشهر مدفوعًا ويُقفل. ويحمل كل مبلغ في القسيمة شرحه: المعادلة بأرقامها، وما دخل فيها، والقاعدة ومصدرها.")}
                    </p>
                    <div class="mt-6 grid gap-x-10 gap-y-3 border-t border-line pt-5 lg:grid-cols-[minmax(0,1fr)_minmax(0,1.4fr)]">
                        <div>
                            <h2>{t!("How to read a salary", "كيف تقرأ الراتب")}</h2>
                            <p class="muted small mt-1">
                                {t!("Every salary is one bar of its parts, always in the same order. The hatched piece at the end was taken off.", "كل راتب شريط واحد من أجزائه، بالترتيب نفسه دائمًا. والجزء المخطط في النهاية هو ما خُصم.")}
                            </p>
                        </div>
                        <div class="grid gap-3">
                            <PayRibbon parts=example() height=20/>
                            <Legend parts=example()/>
                        </div>
                    </div>
                </section>

                <section class="sheet grid sm:grid-cols-3">
                    {[
                        ("alert", t!("Not legal advice", "ليست استشارة قانونية"), t!("The rules below are how this app reads UAE law and common practice. Check them with the sources and a professional before paying real people.", "القواعد أدناه هي فهم هذا التطبيق لقانون الإمارات والممارسات الشائعة. راجعها مع المصادر ومع مختص قبل دفع رواتب أشخاص حقيقيين.")),
                        ("building", t!("Fictional data", "بيانات من الخيال"), t!("The company, its people, banks and numbers in the demo are made up. Any likeness to real ones is chance.", "الشركة وموظفوها والبنوك والأرقام في العرض التجريبي من الخيال، وأي تشابه مع الواقع محض صدفة.")),
                        ("shield", t!("Nobody approves their own work", "لا أحد يعتمد عمله بنفسه"), t!("Whoever prepared a month or changed its inputs cannot approve it, every read of a salary is logged, and the log is a hash chain anyone with access can verify.", "من أعد الشهر أو غيّر مدخلاته لا يمكنه اعتماده، وكل اطلاع على راتب مسجل، والسجل سلسلة مترابطة يمكن لكل من لديه صلاحية التحقق منها.")),
                    ]
                        .into_iter()
                        .enumerate()
                        .map(|(i, (icon, title, body))| view! {
                            <div class=if i == 0 { "box" } else { "box border-line-2 border-dotted max-sm:border-t-2 sm:border-s-2" }>
                                <Icon name=icon class="h-5 w-5 text-brand"/>
                                <h2 class="mt-3 !text-base">{title}</h2>
                                <p class="muted small mt-1">{body}</p>
                            </div>
                        })
                        .collect_view()}
                </section>

                <section class="sheet pad">
                    <h2>{t!("The rules and their sources", "القواعد ومصادرها")}</h2>
                    <p class="muted small mt-1">{t!("Each rule set is in force from a day; a payroll month uses the set in force on its first day.", "لكل مجموعة قواعد يوم تبدأ فيه؛ ويستخدم شهر الرواتب المجموعة السارية في أول يوم منه.")}</p>
                    {show(rules, 6, move |sets: Vec<api::RuleSetView>| {
                        sets.into_iter().map(|set| view! { <RuleSet set=set/> }).collect_view()
                    })}
                    <p class="muted small mt-8">
                        {t!("Built with Rust: an axum API on PostgreSQL, and this web app in Leptos compiled to WebAssembly.", "مبني بلغة Rust: واجهة برمجية axum مع PostgreSQL، وهذا التطبيق بإطار Leptos مترجمًا إلى WebAssembly.")}
                    </p>
                </section>
            </main>
        </BareFrame>
    }
}

/// One rule set: each rule a row with its value, its source and how far the source was checked.
#[component]
fn RuleSet(set: api::RuleSetView) -> impl IntoView {
    view! {
        <details class="mt-6" data-testid="rule-set" open=set.in_force>
            <summary class="flex min-h-11 flex-wrap items-center gap-x-3 gap-y-1 border-b-2 border-brand pb-2">
                <Icon name="next" class="flip unfolds h-4 w-4 shrink-0 text-brand"/>
                <h3 class="text-base font-bold">{i18n::text(&set.name)}</h3>
                {set.in_force.then(|| view! { <span class="chip chip-ok">{t!("In force", "سارية")}</span> })}
                <span class="muted small">{format!("{} {}", t!("From", "من"), day(&set.effective_from))}</span>
                <span class="code ms-auto" dir="ltr">{set.id.clone()}</span>
            </summary>
            <ul class="rows">
                {set.rules
                    .iter()
                    .map(|r| {
                        let (tone, label) = verification(r.source.status);
                        let source = match i18n::lang() {
                            i18n::Lang::En => r.source.en.clone(),
                            i18n::Lang::Ar => r.source.ar.clone(),
                        };
                        view! {
                            <li class="grid gap-x-8 gap-y-1 md:grid-cols-[minmax(0,1fr)_minmax(0,1.6fr)_12rem]">
                                <div class="flex justify-between gap-4 md:block">
                                    <p class="font-semibold">{i18n::text(&r.label)}</p>
                                    <p class="num d min-w-0 !whitespace-normal font-semibold text-brand max-md:max-w-[45%] max-md:shrink-0 max-md:text-end md:w-fit" data-testid="rule-value">{crate::ui::explain::rule_value(r)}</p>
                                </div>
                                <div class="min-w-0">
                                    <p class="muted small">{source}</p>
                                    <p class="code break-all !text-xs" dir="ltr">{r.path.clone()}</p>
                                </div>
                                <div class="flex items-start gap-3 md:flex-col md:items-end md:gap-1">
                                    <span class=tone>{label}</span>
                                    {r.source.url.clone().map(|u| view! {
                                        <a class="link small" href=u target="_blank" rel="noopener noreferrer">{t!("Read the source", "اقرأ المصدر")}</a>
                                    })}
                                </div>
                            </li>
                        }
                    })
                    .collect_view()}
            </ul>
        </details>
    }
}
