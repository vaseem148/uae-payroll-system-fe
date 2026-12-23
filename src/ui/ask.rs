//! A short question before something is taken away: what it is, what follows from it, and one button that does it.
//!
//! The button works once. It stays off while the server answers, and the buttons of the page stay off after that until
//! the page shows the change ([`Asking::waiting`]): a second click never meets the row that is already gone.

use super::{FormError, Modal, Spinner, on_open, use_toasts};
use crate::api::ApiError;
use crate::t;
use futures::future::LocalBoxFuture;
use leptos::prelude::*;
use std::sync::Arc;

type Act = Arc<dyn Fn() -> LocalBoxFuture<'static, Result<(), ApiError>> + Send + Sync>;

/// A question with what "yes" does.
#[derive(Clone)]
pub struct Question {
    pub title: &'static str,
    /// What it is about: the item with its amount, the person with their last day.
    pub about: String,
    /// What follows from a yes.
    pub body: &'static str,
    /// The words of the button and of the message afterwards.
    pub yes: &'static str,
    pub done: &'static str,
    act: Act,
}

impl Question {
    pub fn new(
        title: &'static str,
        about: String,
        body: &'static str,
        (yes, done): (&'static str, &'static str),
        act: impl Fn() -> LocalBoxFuture<'static, Result<(), ApiError>> + Send + Sync + 'static,
    ) -> Self {
        Self { title, about, body, yes, done, act: Arc::new(act) }
    }
}

#[derive(Clone, Copy)]
pub struct Asking {
    question: RwSignal<Option<Question>>,
    open: RwSignal<bool>,
    done: RwSignal<bool>,
}

impl Asking {
    pub fn new() -> Self {
        Self { question: RwSignal::new(None), open: RwSignal::new(false), done: RwSignal::new(false) }
    }

    pub fn ask(self, question: Question) {
        if self.done.get_untracked() {
            return;
        }
        self.question.set(Some(question));
        self.open.set(true);
    }

    /// It is done, and the page does not show it yet. The page that is loaded again brings a new `Asking`.
    pub fn waiting(self) -> bool {
        self.done.get()
    }
}

/// The dialog of an [`Asking`]. `reload` loads the page again, which has to make the part with this dialog new.
#[component]
pub fn Ask(asking: Asking, reload: Callback<()>, testid: &'static str) -> impl IntoView {
    let toasts = use_toasts();
    let error = RwSignal::new(None::<ApiError>);
    let busy = RwSignal::new(false);
    let Asking { question, open, done } = asking;
    on_open(open, move || error.set(None));
    // Refused because the page is behind: once the reason is read, it shows how things stand now.
    Effect::new(move |was: Option<bool>| {
        let now = open.get();
        let behind = |e: &ApiError| e.conflict() || e.code() == "not_found";
        if was == Some(true)
            && !now
            && !done.get_untracked()
            && error.with_untracked(|e| e.as_ref().is_some_and(behind))
        {
            reload.run(());
        }
        now
    });
    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let Some(q) = question.get_untracked() else { return };
        if busy.get_untracked() || done.get_untracked() {
            return;
        }
        busy.set(true);
        error.set(None);
        leptos::task::spawn_local(async move {
            match (q.act)().await {
                Ok(()) => {
                    done.try_set(true);
                    open.try_set(false);
                    toasts.ok(q.done);
                    reload.try_run(());
                }
                Err(e) => {
                    error.try_set(Some(e));
                }
            }
            busy.try_set(false);
        });
    };
    let title = Signal::derive(move || question.with(|q| q.as_ref().map(|q| q.title.to_owned()).unwrap_or_default()));
    view! {
        <Modal open=open title=title testid=testid>
            <form on:submit=submit>
                {move || question.get().map(|q| view! {
                    <p class="break-words font-semibold" data-testid="ask-about">{q.about}</p>
                    <p class="mt-1.5 text-ink-2">{q.body}</p>
                })}
                <div class="mt-4 empty:hidden"><FormError error=error/></div>
                <div class="foot">
                    <button type="button" class="btn btn-ghost" on:click=move |_| open.set(false)>{t!("Cancel", "إلغاء")}</button>
                    <button type="submit" class="btn btn-danger" disabled=move || busy.get() data-testid="ask-yes">
                        {move || busy.get().then(|| view! { <Spinner/> })}
                        {move || question.with(|q| q.as_ref().map(|q| q.yes))}
                    </button>
                </div>
            </form>
        </Modal>
    }
}
