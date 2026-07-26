//! Who is acting, and in which session.
//!
//! Provenance, traces, read-sets and gate evidence all need the same answer
//! to "who is this?". Reading the environment at each of those call sites
//! made the answer un-overridable for an embedder that drives several agents
//! from one process. Identity is resolved once, here, and can be set
//! explicitly — per process or per thread — with the environment as the
//! fallback for plain CLI use.

use std::cell::RefCell;
use std::sync::{OnceLock, RwLock};

/// The actor behind a change.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Identity {
    /// Human or agent name recorded as the change author.
    pub author: String,
    /// Session this actor is working in; `None` means "not in a session",
    /// which is recorded as `-`.
    pub session: Option<String>,
}

impl Identity {
    /// An identity with an explicit author and session.
    pub fn new(author: impl Into<String>, session: impl Into<String>) -> Identity {
        Identity { author: author.into(), session: Some(session.into()) }
    }

    /// An identity with no session attached.
    pub fn author_only(author: impl Into<String>) -> Identity {
        Identity { author: author.into(), session: None }
    }

    /// Resolve from the environment: `LAT_AUTHOR`, else the OS user.
    pub fn from_env() -> Identity {
        let author = std::env::var("LAT_AUTHOR")
            .or_else(|_| std::env::var("USERNAME"))
            .or_else(|_| std::env::var("USER"))
            .unwrap_or_else(|_| "unknown".into());
        let session = std::env::var("LAT_SESSION").ok().filter(|s| !s.is_empty());
        Identity { author, session }
    }

    /// The session as recorded in logs, traces and read-sets.
    pub fn session_label(&self) -> String {
        self.session.clone().unwrap_or_else(|| "-".into())
    }

    /// The session stamped into provenance: sessionless actors get a fresh
    /// id per change so unrelated work is never attributed to one session.
    pub fn provenance_session(&self) -> String {
        self.session
            .clone()
            .unwrap_or_else(|| format!("session-{}", uuid::Uuid::new_v4()))
    }
}

fn process_default() -> &'static RwLock<Option<Identity>> {
    static CURRENT: OnceLock<RwLock<Option<Identity>>> = OnceLock::new();
    CURRENT.get_or_init(|| RwLock::new(None))
}

thread_local! {
    static OVERRIDE: RefCell<Vec<Identity>> = const { RefCell::new(Vec::new()) };
}

/// Set the identity every later call on this process resolves to.
pub fn set_process_default(identity: Identity) {
    *process_default().write().expect("identity lock poisoned") = Some(identity);
}

/// The identity in force: thread scope, else process default, else the
/// environment.
pub fn current() -> Identity {
    if let Some(id) = OVERRIDE.with(|stack| stack.borrow().last().cloned()) {
        return id;
    }
    if let Some(id) = process_default().read().expect("identity lock poisoned").clone() {
        return id;
    }
    Identity::from_env()
}

/// Run `body` with `identity` in force on this thread only.
pub fn scope<T>(identity: Identity, body: impl FnOnce() -> T) -> T {
    struct Pop;
    impl Drop for Pop {
        fn drop(&mut self) {
            OVERRIDE.with(|stack| {
                stack.borrow_mut().pop();
            });
        }
    }
    OVERRIDE.with(|stack| stack.borrow_mut().push(identity));
    let _pop = Pop;
    body()
}
