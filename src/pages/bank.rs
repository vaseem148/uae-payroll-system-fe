//! A new bank account for one person: from their page, or from a run when the bank has refused a salary.

use super::eos::EmployeePicker;
use crate::api::{self, ApiError};
use crate::t;
use crate::ui::{FormError, Modal, Spinner, on_open, use_toasts};
use leptos::prelude::*;

/// What was typed, as the API takes it: without the spaces that people write into an IBAN.
fn typed_bank(bank_name: &str, iban: &str, routing_code: &str) -> api::NewBank {
    let compact = |s: &str| s.chars().filter(|c| !c.is_whitespace()).collect::<String>();
    api::NewBank {
        bank_name: bank_name.trim().to_owned(),
        iban: compact(iban).to_uppercase(),
        routing_code: compact(routing_code),
    }
}

/// `who` is the person (id and name). With `choose` they are picked here: the bank's answer names people whom the page
/// does not know. `saved` loads the page again.
#[component]
pub fn BankDialog(
    open: RwSignal<bool>,
    who: RwSignal<Option<(String, String)>>,
    #[prop(optional)] choose: bool,
    saved: Callback<()>,
) -> impl IntoView {
    let toasts = use_toasts();
    let bank_name = RwSignal::new(String::new());
    let iban = RwSignal::new(String::new());
    let routing = RwSignal::new(String::new());
    let error = RwSignal::new(None::<ApiError>);
    let busy = RwSignal::new(false);
    on_open(open, move || {
        if choose {
            who.set(None);
        }
        bank_name.set(String::new());
        iban.set(String::new());
        routing.set(String::new());
        error.set(None);
    });
    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let Some((id, name)) = who.get_untracked() else { return };
        let request = typed_bank(&bank_name.get_untracked(), &iban.get_untracked(), &routing.get_untracked());
        if busy.get_untracked() {
            return;
        }
        busy.set(true);
        error.set(None);
        leptos::task::spawn_local(async move {
            match api::put_employees_bank(&id, &request).await {
                Ok(()) => {
                    open.try_set(false);
                    toasts.ok(format!("{}: {name}", t!("New bank account saved", "حُفظ الحساب البنكي الجديد")));
                    saved.try_run(());
                }
                Err(e) => {
                    error.try_set(Some(e));
                }
            }
            busy.try_set(false);
        });
    };
    let field = move |label: &'static str, value: RwSignal<String>, testid: &'static str, ltr: bool| {
        let (class, dir) = if ltr { ("field code", "ltr") } else { ("field", "auto") };
        view! {
            <label class="block">
                <span class="label">{label}</span>
                <input class=class dir=dir required autocomplete="off" data-testid=testid prop:value=move || value.get() on:input=move |ev| value.set(event_target_value(&ev))/>
            </label>
        }
    };
    view! {
        <Modal open=open title=t!("New bank account", "حساب بنكي جديد") testid="bank-account-dialog">
            <form class="space-y-4" on:submit=submit>
                {if choose {
                    view! { <EmployeePicker picked=who testid="bank-person"/> }.into_any()
                } else {
                    view! { <p class="font-semibold">{move || who.get().map(|(_, name)| name)}</p> }.into_any()
                }}
                {field(t!("Bank name", "اسم البنك"), bank_name, "bank-name", false)}
                {field(t!("IBAN (AE and 21 digits)", "رقم الآيبان (AE و21 رقمًا)"), iban, "bank-iban", true)}
                {field(t!("Routing code (9 digits)", "رمز التوجيه (9 أرقام)"), routing, "bank-routing", true)}
                <p class="note small">{t!("It replaces the account on file. Salary files made from now on use it, also the ones that pay a refused salary again; files that exist already stay as they are.", "يحل محل الحساب المسجل. تستخدمه ملفات الرواتب التي تُنشأ من الآن، ومنها ملفات إعادة دفع راتب مرفوض؛ وتبقى الملفات الموجودة كما هي.")}</p>
                <FormError error=error/>
                <div class="foot">
                    <button type="button" class="btn btn-ghost" on:click=move |_| open.set(false)>{t!("Cancel", "إلغاء")}</button>
                    <button type="submit" class="btn btn-primary" disabled=move || busy.get() || who.with(Option::is_none) data-testid="bank-account-submit">
                        {move || busy.get().then(|| view! { <Spinner/> })}
                        {t!("Save the account", "احفظ الحساب")}
                    </button>
                </div>
            </form>
        </Modal>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_account_is_sent_without_the_spaces_people_type() {
        let b = typed_bank(" Emirates Palm Bank ", "ae07 0331 2345 6789 0123 456", " 033 120 101 ");
        assert_eq!(b.bank_name, "Emirates Palm Bank");
        assert_eq!(b.iban, "AE070331234567890123456");
        assert_eq!(b.routing_code, "033120101");
    }
}
