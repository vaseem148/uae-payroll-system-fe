//! Asking for leave: the fields that the portal and HR share, and the dialog in which HR enters leave for somebody
//! else (most site staff have no account).

use super::eos::EmployeePicker;
use super::{days_between, leave_kind};
use crate::api::{self, ApiError};
use crate::plural::{Counted, counted_i};
use crate::t;
use crate::ui::{FormError, Modal, Spinner, on_open, use_toasts};
use leptos::prelude::*;

/// What is typed into a request.
#[derive(Clone, Copy)]
pub struct Draft {
    kind: RwSignal<api::LeaveKind>,
    start: RwSignal<String>,
    end: RwSignal<String>,
    reason: RwSignal<String>,
}

impl Draft {
    pub fn new() -> Self {
        Self {
            kind: RwSignal::new(api::LeaveKind::Annual),
            start: RwSignal::new(String::new()),
            end: RwSignal::new(String::new()),
            reason: RwSignal::new(String::new()),
        }
    }

    /// Empty again. The kind stays: who enters two leaves in a row often enters two of a kind, and it is in sight.
    pub fn clear(self) {
        self.start.set(String::new());
        self.end.set(String::new());
        self.reason.set(String::new());
    }

    pub fn request(self) -> api::NewRequest {
        api::NewRequest {
            end_date: self.end.get_untracked(),
            kind: self.kind.get_untracked(),
            reason: Some(self.reason.get_untracked().trim().to_owned()).filter(|s| !s.is_empty()),
            start_date: self.start.get_untracked(),
        }
    }
}

/// Which days of a leave are counted: all of them, or only working days (leave that the law gives in working days).
pub fn counting(kind: api::LeaveKind) -> &'static str {
    match kind {
        api::LeaveKind::Parental | api::LeaveKind::Study => t!(
            "Only working days count: rest days and public holidays do not.",
            "تُحتسب أيام العمل فقط: لا تُحتسب أيام الراحة والعطل الرسمية."
        ),
        _ => t!(
            "Every calendar day counts, also rest days and public holidays inside the leave.",
            "يُحتسب كل يوم في التقويم، ومنها أيام الراحة والعطل الرسمية الواقعة ضمن الإجازة."
        ),
    }
}

#[component]
pub fn LeaveFields(draft: Draft, note: &'static str) -> impl IntoView {
    let Draft { kind, start, end, reason } = draft;
    let span = move || days_between(&start.get(), &end.get()).filter(|d| *d > 0);
    view! {
        <label class="block">
            <span class="label">{t!("Kind", "النوع")}</span>
            <select class="field" data-testid="leave-kind" on:change=move |ev| {
                let v = event_target_value(&ev);
                if let Some(k) = api::LeaveKind::ALL.into_iter().find(|k| k.as_str() == v) {
                    kind.set(k);
                }
            }>
                {api::LeaveKind::ALL.into_iter().map(|k| view! { <option value=k.as_str() selected=k == kind.get_untracked()>{leave_kind(k)}</option> }).collect_view()}
            </select>
        </label>
        <div class="grid grid-cols-2 gap-3">
            <label class="block">
                <span class="label">{t!("First day", "أول يوم")}</span>
                <input class="field" type="date" required data-testid="leave-start" prop:value=move || start.get() on:input=move |ev| {
                    let v = event_target_value(&ev);
                    if end.get_untracked().is_empty() || end.get_untracked() < v {
                        end.set(v.clone());
                    }
                    start.set(v);
                }/>
            </label>
            <label class="block">
                <span class="label">{t!("Last day", "آخر يوم")}</span>
                <input class="field" type="date" required data-testid="leave-end" prop:value=move || end.get() on:input=move |ev| end.set(event_target_value(&ev))/>
            </label>
        </div>
        {move || span().map(|d| view! {
            <p class="note small" data-testid="leave-days">{format!("{} {} {}", counted_i(d, Counted::Day), t!("on the calendar.", "في التقويم."), counting(kind.get()))}</p>
        })}
        <label class="block">
            <span class="label">{note}</span>
            <textarea class="field min-h-20" maxlength="300" data-testid="leave-reason" prop:value=move || reason.get() on:input=move |ev| reason.set(event_target_value(&ev))></textarea>
        </label>
    }
}

/// HR enters leave for `who` (id and name), or for the person picked here when `choose` is set. It waits for a decision
/// like any other request.
#[component]
pub fn EnterLeave(
    open: RwSignal<bool>,
    who: RwSignal<Option<(String, String)>>,
    #[prop(optional)] choose: bool,
    saved: Callback<()>,
) -> impl IntoView {
    let toasts = use_toasts();
    let draft = Draft::new();
    let error = RwSignal::new(None::<ApiError>);
    let busy = RwSignal::new(false);
    on_open(open, move || {
        if choose {
            who.set(None);
        }
        draft.clear();
        error.set(None);
    });
    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let Some((id, _)) = who.get_untracked() else { return };
        let request = draft.request();
        if busy.get_untracked() {
            return;
        }
        busy.set(true);
        error.set(None);
        leptos::task::spawn_local(async move {
            match api::post_employees_leave(&id, &request).await {
                Ok(_) => {
                    open.try_set(false);
                    toasts.ok(t!("Leave entered. It waits for a decision.", "أُدخلت الإجازة، وهي بانتظار القرار."));
                    saved.try_run(());
                }
                Err(e) => {
                    error.try_set(Some(e));
                }
            }
            busy.try_set(false);
        });
    };
    view! {
        <Modal open=open title=t!("Enter leave", "أدخل إجازة") testid="enter-leave-dialog">
            <form class="space-y-4" on:submit=submit>
                {if choose {
                    view! { <EmployeePicker picked=who testid="leave-person"/> }.into_any()
                } else {
                    view! { <p class="font-semibold">{move || who.get().map(|(_, name)| name)}</p> }.into_any()
                }}
                <LeaveFields draft=draft note=t!("Note (optional)", "ملاحظة (اختيارية)")/>
                <FormError error=error/>
                <div class="foot">
                    <button type="button" class="btn btn-ghost" on:click=move |_| open.set(false)>{t!("Cancel", "إلغاء")}</button>
                    <button type="submit" class="btn btn-primary" disabled=move || busy.get() || who.with(Option::is_none) data-testid="enter-leave-submit">
                        {move || busy.get().then(|| view! { <Spinner/> })}
                        {t!("Enter the leave", "أدخل الإجازة")}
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
    fn only_leave_given_in_working_days_skips_days_off() {
        for kind in api::LeaveKind::ALL {
            let working = matches!(kind, api::LeaveKind::Parental | api::LeaveKind::Study);
            assert_eq!(counting(kind).starts_with("Only working days"), working, "{kind:?}");
        }
    }
}
