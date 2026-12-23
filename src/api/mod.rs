//! The API, through the same origin (`/api`, proxied by Trunk in development and rewritten by Vercel in production), so
//! the refresh cookie stays first-party. `generated.rs` is generated from the API's OpenAPI document by
//! `scripts/gen-api.mjs`; this file is the part written by hand: tokens, the one refresh at a time, errors, downloads.

#[allow(dead_code, clippy::all)]
mod generated;
pub use generated::*;

use futures::future::{FutureExt, LocalBoxFuture, Shared};
use gloo_net::http::{Request, RequestBuilder, Response};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::cell::RefCell;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    Get,
    Post,
    Put,
    Delete,
}

/// The API's answer to something that went wrong (RFC 9457). `code` is stable: the app translates it.
#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
pub struct Problem {
    #[serde(default)]
    pub status: u16,
    #[serde(default)]
    pub code: String,
    #[serde(default)]
    pub detail: Option<String>,
    #[serde(default)]
    pub field: Option<String>,
    #[serde(default)]
    pub problems: Vec<serde_json::Value>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ApiError {
    /// The API answered with a problem.
    Problem(Problem),
    /// No answer: the network or the server is down.
    Offline,
    /// Somebody else has signed in on this browser meanwhile (in another tab): nothing may be sent in their name.
    OtherPerson,
    /// An answer that does not fit what the app expects (a bug, or an API that is newer than the app).
    Decode(String),
}

impl ApiError {
    pub fn code(&self) -> &str {
        match self {
            Self::Problem(p) => &p.code,
            Self::Offline => "offline",
            Self::OtherPerson => "other_person",
            Self::Decode(_) => "decode",
        }
    }

    pub fn detail(&self) -> Option<&str> {
        match self {
            Self::Problem(p) => p.detail.as_deref(),
            Self::Decode(d) => Some(d),
            Self::Offline | Self::OtherPerson => None,
        }
    }

    pub fn field(&self) -> Option<&str> {
        match self {
            Self::Problem(p) => p.field.as_deref(),
            _ => None,
        }
    }

    /// Refused because the record is no longer as the page shows it (somebody else decided, approved, changed it).
    pub fn conflict(&self) -> bool {
        matches!(self, Self::Problem(p) if p.status == 409)
    }

    pub fn problems(&self) -> &[serde_json::Value] {
        match self {
            Self::Problem(p) => &p.problems,
            _ => &[],
        }
    }
}

/// How an attempt to renew the access token ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refreshed {
    /// A new access token for the same person.
    Renewed,
    /// The cookie belongs to somebody else by now: the app opens again for them.
    OtherPerson,
    /// The API does not know the session any more: signed out.
    Refused,
    /// No answer, or the server is in trouble: the session may well be alive, so nobody is signed out.
    Unreachable,
}

/// What an answer to a refresh says about the session. Only a clear "no" ends it.
fn refusal(status: u16) -> Refreshed {
    if matches!(status, 401 | 403) { Refreshed::Refused } else { Refreshed::Unreachable }
}

type Refreshing = Shared<LocalBoxFuture<'static, Refreshed>>;

thread_local! {
    static TOKEN: RefCell<Option<String>> = const { RefCell::new(None) };
    static REFRESHING: RefCell<Option<Refreshing>> = const { RefCell::new(None) };
    static HOOKS: RefCell<Hooks> = RefCell::new(Hooks::default());
}

/// What the app does when the session ends or the demo is being rebuilt. Set once by the app shell.
#[derive(Default)]
pub struct Hooks {
    pub signed_out: Option<Box<dyn Fn()>>,
    pub rebuilding: Option<Box<dyn Fn(bool)>>,
    /// A new access token arrived with its person (after a refresh). False when that is somebody else than before.
    pub refreshed: Option<Box<dyn Fn(Me) -> bool>>,
}

pub fn set_hooks(hooks: Hooks) {
    HOOKS.with(|h| *h.borrow_mut() = hooks);
}

pub fn set_token(token: Option<String>) {
    TOKEN.with(|t| *t.borrow_mut() = token);
}

fn token() -> Option<String> {
    TOKEN.with(|t| t.borrow().clone())
}

fn builder(method: Method, url: &str) -> RequestBuilder {
    match method {
        Method::Get => Request::get(url),
        Method::Post => Request::post(url),
        Method::Put => Request::put(url),
        Method::Delete => Request::delete(url),
    }
}

/// `path` starts with /api. Query pairs with an empty value are left out.
fn url(path: &str, query: &[(&str, String)]) -> String {
    let pairs: Vec<String> =
        query.iter().filter(|(_, v)| !v.is_empty()).map(|(k, v)| format!("{k}={}", encode(v))).collect();
    if pairs.is_empty() { path.to_owned() } else { format!("{path}?{}", pairs.join("&")) }
}

/// Percent-encoding of a query value (RFC 3986 unreserved characters stay as they are).
pub fn encode(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for b in value.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(char::from(b));
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

async fn send_once(method: Method, url: &str, body: Option<&serde_json::Value>) -> Result<Response, ApiError> {
    let mut b = builder(method, url).header("Accept", "application/json, application/problem+json, */*");
    if let Some(t) = token() {
        b = b.header("Authorization", &format!("Bearer {t}"));
    }
    let request = match body {
        Some(json) => b.json(json).map_err(|e| ApiError::Decode(e.to_string()))?,
        None => b.build().map_err(|e| ApiError::Decode(e.to_string()))?,
    };
    request.send().await.map_err(|_| ApiError::Offline)
}

async fn problem_of(response: &Response) -> ApiError {
    let status = response.status();
    let mut p: Problem = response.json().await.unwrap_or_default();
    p.status = status;
    if p.code.is_empty() {
        p.code = format!("http_{status}");
    }
    ApiError::Problem(p)
}

/// Sends a request. A 401 is answered once with a refresh (one at a time for the whole app) and the request is sent
/// again, but never in the name of somebody else who signed in meanwhile. Only when the API refuses the session is the
/// person signed out; when it cannot be asked, the request fails and the session stays. A 503 `demo_rebuilding` tells
/// the shell to show the rebuilding notice.
pub async fn send(
    method: Method,
    path: &str,
    query: &[(&str, String)],
    body: Option<serde_json::Value>,
) -> Result<Response, ApiError> {
    let url = url(path, query);
    let public = path.starts_with("/api/auth/");
    let used = token();
    let mut response = send_once(method, &url, body.as_ref()).await?;
    if response.status() == 401 && !public {
        // Another request may have renewed the token while this one was on its way.
        let renewed = if token().is_some() && token() != used { Refreshed::Renewed } else { refresh().await };
        match renewed {
            Refreshed::Renewed => response = send_once(method, &url, body.as_ref()).await?,
            Refreshed::OtherPerson => return Err(ApiError::OtherPerson),
            Refreshed::Unreachable => return Err(ApiError::Offline),
            Refreshed::Refused => {}
        }
    }
    if response.status() == 401 && !public {
        set_token(None);
        HOOKS.with(|h| {
            if let Some(f) = &h.borrow().signed_out {
                f();
            }
        });
    }
    if response.ok() { Ok(response) } else { Err(failure(&response).await) }
}

/// The problem of an answer that is not a success; tells the shell when the demo is being rebuilt.
async fn failure(response: &Response) -> ApiError {
    let e = problem_of(response).await;
    if response.status() == 503 && e.code() == "demo_rebuilding" {
        HOOKS.with(|h| {
            if let Some(f) = &h.borrow().rebuilding {
                f(true);
            }
        });
    }
    e
}

pub async fn call<T: DeserializeOwned>(
    method: Method,
    path: &str,
    query: &[(&str, String)],
    body: Option<serde_json::Value>,
) -> Result<T, ApiError> {
    let response = send(method, path, query, body).await?;
    if response.status() == 204 {
        return serde_json::from_value(serde_json::Value::Null).map_err(|e| ApiError::Decode(e.to_string()));
    }
    response.json::<T>().await.map_err(|e| ApiError::Decode(format!("{path}: {e}")))
}

/// A body as JSON for [`call`].
pub fn body<T: Serialize>(value: &T) -> Option<serde_json::Value> {
    serde_json::to_value(value).ok()
}

/// Exchanges the refresh cookie for a new access token. Concurrent callers share one request: the API rotates the
/// cookie, and two refreshes at once would otherwise race (it forgives that for 30 seconds, but one is enough).
pub async fn refresh() -> Refreshed {
    let shared = REFRESHING.with(|r| {
        let mut slot = r.borrow_mut();
        if let Some(f) = slot.as_ref() {
            return f.clone();
        }
        let fut: LocalBoxFuture<'static, Refreshed> = async {
            let outcome = match Request::post("/api/auth/refresh").send().await {
                Ok(r) if r.ok() => match r.json::<SignedIn>().await {
                    Ok(signed) => {
                        let SignedIn { access_token, me, .. } = signed;
                        if HOOKS.with(|h| h.borrow().refreshed.as_ref().is_none_or(|f| f(me))) {
                            set_token(Some(access_token));
                            Refreshed::Renewed
                        } else {
                            set_token(None);
                            Refreshed::OtherPerson
                        }
                    }
                    Err(_) => Refreshed::Unreachable,
                },
                Ok(r) => {
                    let status = r.status();
                    let _ = failure(&r).await;
                    refusal(status)
                }
                Err(_) => Refreshed::Unreachable,
            };
            REFRESHING.with(|r| *r.borrow_mut() = None);
            outcome
        }
        .boxed_local();
        let shared = fut.shared();
        *slot = Some(shared.clone());
        shared
    });
    shared.await
}

/// Waits for a refresh that is on its way, so that signing in or out never races with it for the cookie.
pub async fn settled() {
    if let Some(running) = REFRESHING.with(|r| r.borrow().clone()) {
        running.await;
    }
}

/// A file from the API (a PDF, a CSV, a salary file), saved by the browser under the name the API gives it.
pub async fn download(path: &str, query: &[(&str, String)], fallback_name: &str) -> Result<(), ApiError> {
    let response = send(Method::Get, path, query, None).await?;
    let name = response
        .headers()
        .get("content-disposition")
        .and_then(|v| v.split("filename=\"").nth(1).map(|s| s.trim_end_matches('"').to_owned()))
        .unwrap_or_else(|| fallback_name.to_owned());
    let kind = response.headers().get("content-type").unwrap_or_else(|| "application/octet-stream".into());
    let bytes = response.binary().await.map_err(|e| ApiError::Decode(e.to_string()))?;
    crate::dom::save_bytes(&bytes, &kind, &name).map_err(ApiError::Decode)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_query_values_are_left_out() {
        assert_eq!(url("/api/leave", &[]), "/api/leave");
        assert_eq!(url("/api/leave", &[("status", String::new())]), "/api/leave");
        assert_eq!(
            url("/api/leave", &[("from", "2026-12-01".into()), ("status", "pending".into())]),
            "/api/leave?from=2026-12-01&status=pending"
        );
    }

    #[test]
    fn query_values_are_encoded() {
        assert_eq!(encode("a b&c=d"), "a%20b%26c%3Dd");
        assert_eq!(encode("راتب"), "%D8%B1%D8%A7%D8%AA%D8%A8");
        assert_eq!(encode("2026-12"), "2026-12");
    }

    #[test]
    fn problems_keep_their_code() {
        let e = ApiError::Problem(Problem { status: 409, code: "maker_checker".into(), ..Problem::default() });
        assert_eq!(e.code(), "maker_checker");
        assert!(e.problems().is_empty());
        assert_eq!(ApiError::Offline.code(), "offline");
    }

    /// A proxy without its server (502), a rebuild (503) or too many requests (429) say nothing about the session.
    #[test]
    fn only_a_refusal_ends_the_session() {
        assert_eq!(refusal(401), Refreshed::Refused);
        assert_eq!(refusal(403), Refreshed::Refused);
        for status in [400, 404, 408, 429, 500, 502, 503, 504] {
            assert_eq!(refusal(status), Refreshed::Unreachable, "{status}");
        }
    }
}
