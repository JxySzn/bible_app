//! Account orchestration: session restore, browser sign-in, and sync.
//!
//! The heavy protocol work lives in `bible_api::auth` (PKCE, token
//! exchange/rotation, ID-token verification, loopback callback);
//! persistence lives in `bible_store::user_data`. This module owns the
//! Dioxus-side state machine and the push/pull merge sequencing:
//!
//! pull notes -> merge -> push pending notes -> push pending highlights ->
//! pull current-chapter highlights (highlights have no server timestamp, so
//! pulled rows never overwrite dirty local rows).
//!
//! Everything here is a no-op in fixture frames: callers gate on the
//! `fixture` signal, and on wasm every path degrades to the signed-out
//! state so screenshot builds stay hermetic.

use std::sync::OnceLock;
use std::time::Duration;

use dioxus::prelude::*;

use bible_api::auth;
use bible_store::{user_data, UserStore};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountStatus {
    SignedOut,
    SigningIn,
    SignedIn,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AccountState {
    pub status: AccountStatus,
    pub user_name: Option<String>,
    pub user_email: Option<String>,
    pub busy: bool,
    pub error: Option<String>,
    pub last_synced_at: Option<i64>,
    pub has_app_key: bool,
    /// Bumped whenever highlights change remotely/locally so the reader
    /// re-applies colors without a navigation.
    pub sync_tick: u64,
}

impl AccountState {
    pub fn signed_out(has_app_key: bool) -> Self {
        Self {
            status: AccountStatus::SignedOut,
            user_name: None,
            user_email: None,
            busy: false,
            error: None,
            last_synced_at: None,
            has_app_key,
            sync_tick: 0,
        }
    }
}

/// Shared store handle (one SQLite connection for the process).
pub fn user_store() -> Option<&'static UserStore> {
    static STORE: OnceLock<Option<UserStore>> = OnceLock::new();
    STORE.get_or_init(UserStore::open_default).as_ref()
}

fn set_state(mut state: Signal<AccountState>, f: impl FnOnce(&mut AccountState)) {
    let mut v = state.write();
    f(&mut v);
}

/// `HH:MM` in UTC from a unix timestamp (no chrono dependency).
pub fn fmt_hhmm_utc(unix: i64) -> String {
    let secs = unix.rem_euclid(86400);
    format!("{:02}:{:02}", secs / 3600, (secs % 3600) / 60)
}

fn signed_in_from(state: &mut AccountState, session: &auth::Session) {
    state.status = AccountStatus::SignedIn;
    state.user_name = session.user.name.clone();
    state.user_email = session.user.email.clone();
    state.error = None;
}

/// Refresh the session token if needed, persisting a rotated pair
/// immediately (refresh tokens are single-use). Returns a usable token.
async fn fresh_token(
    client: &bible_api::BibleClient,
    session: &mut auth::Session,
) -> Result<String, bible_api::ApiError> {
    if session.needs_refresh() {
        let Some(rt) = session.refresh_token.clone() else {
            return Ok(session.access_token.clone());
        };
        let tokens = client.refresh_tokens(&rt).await?;
        session.apply_refresh(&tokens);
        auth::save_session(session)?;
    }
    Ok(session.access_token.clone())
}

type Scope = Option<(u32, String)>; // (bible_id, chapter passage e.g. "JHN.3")

/// One full sync pass. Best-effort per item: the first error is remembered
/// and reported in state, remaining items still attempt.
async fn sync_all_inner(
    state: Signal<AccountState>,
    scope: Scope,
) -> Result<(), bible_api::ApiError> {
    let Some(client) = bible_api::shared_client() else {
        return Err(bible_api::ApiError::MissingKey);
    };
    let Some(mut session) = auth::load_session() else {
        set_state(state, |s| s.status = AccountStatus::SignedOut);
        return Err(bible_api::ApiError::Unauthorized(
            "not signed in".into(),
        ));
    };
    let token = fresh_token(&client, &mut session).await?;
    set_state(state, |s| signed_in_from(s, &session));
    let Some(store) = user_store() else {
        return Ok(());
    };

    let mut first_error: Option<String> = None;
    let mut note_err = |e: bible_api::ApiError| {
        if first_error.is_none() {
            first_error = Some(e.to_string());
        }
    };

    // Pull notes (all pages) and merge.
    match client.list_all_notes(&token, None, None).await {
        Ok(notes) => {
            for n in &notes {
                let created = n
                    .created_dt
                    .as_deref()
                    .and_then(user_data::parse_rfc3339_to_unix)
                    .unwrap_or(0);
                let updated = n
                    .updated_dt
                    .as_deref()
                    .and_then(user_data::parse_rfc3339_to_unix)
                    .unwrap_or(created);
                store.apply_remote_note(
                    &n.id,
                    n.title.as_deref(),
                    &n.content,
                    n.color.as_deref(),
                    n.passage.as_ref().map(|p| p.bible_id),
                    n.passage.as_ref().map(|p| p.passage_id.as_str()),
                    n.language_tag.as_deref(),
                    &n.tags,
                    &n.status,
                    created,
                    updated,
                );
            }
        }
        Err(e) => note_err(e),
    }

    // Push pending notes.
    for note in store.pending_notes() {
        let result = push_one_note(&client, &token, &note).await;
        match result {
            Ok(()) => {}
            Err(e) => {
                let stop = matches!(e, bible_api::ApiError::Unauthorized(_));
                note_err(e);
                if stop {
                    break;
                }
            }
        }
    }

    // Push pending highlights.
    for h in store.pending_highlights() {
        let result = match &h.color {
            Some(color) => client
                .upsert_highlight(&token, h.bible_id, &h.passage_id, color)
                .await
                .map(|_| ()),
            None => client
                .delete_highlight(&token, h.bible_id, &h.passage_id)
                .await,
        };
        match result {
            Ok(()) => store.mark_highlight_synced(h.bible_id, &h.passage_id),
            Err(e) => {
                let stop = matches!(e, bible_api::ApiError::Unauthorized(_));
                note_err(e);
                if stop {
                    break;
                }
            }
        }
    }

    // Pull current chapter highlights (no server timestamp exists; remote
    // rows are applied with epoch 0 so dirty local rows always win).
    if let Some((bible_id, chapter_passage)) = scope {
        match client.list_highlights(&token, bible_id, &chapter_passage).await {
            Ok(rows) => {
                for h in &rows {
                    store.apply_remote_highlight(
                        h.bible_id,
                        &h.passage_id,
                        &h.color.to_ascii_lowercase(),
                        0,
                    );
                }
            }
            Err(e) => note_err(e),
        }
    }

    set_state(state, |s| {
        s.busy = false;
        s.last_synced_at = Some(user_data::now_unix());
        s.sync_tick = s.sync_tick.wrapping_add(1);
        if let Some(e) = &first_error {
            s.error = Some(e.clone());
        }
    });
    Ok(())
}

async fn push_one_note(
    client: &bible_api::BibleClient,
    token: &str,
    note: &user_data::LocalNote,
) -> Result<(), bible_api::ApiError> {
    let Some(store) = user_store() else { return Ok(()) };
    if note.deleted {
        if let Some(sid) = &note.server_id {
            client.delete_note(token, sid).await?;
            store.purge_note(&note.local_id);
        }
        return Ok(());
    }
    match &note.server_id {
        None => {
            let create = bible_api::NoteCreate {
                request_id: note.request_id.clone(),
                content: note.content.clone(),
                status: note.status.clone(),
                title: note.title.clone(),
                color: note.color.clone(),
                passage: match (note.bible_id, &note.passage_id) {
                    (Some(b), Some(p)) => Some(bible_api::NotePassage {
                        bible_id: b,
                        passage_id: p.clone(),
                    }),
                    _ => None,
                },
                language_tag: note.language_tag.clone(),
                tags: note.tags.clone(),
            };
            let created = client.create_note(token, &create).await?;
            let updated = created
                .updated_dt
                .as_deref()
                .and_then(user_data::parse_rfc3339_to_unix)
                .unwrap_or_else(user_data::now_unix);
            store.mark_note_synced(&note.local_id, &created.id, updated);
        }
        Some(sid) => {
            let patch = bible_api::NotePatch {
                title: Some(note.title.clone()),
                content: Some(note.content.clone()),
                status: Some(note.status.clone()),
                color: Some(note.color.clone()),
                passage: Some(match (note.bible_id, &note.passage_id) {
                    (Some(b), Some(p)) => Some(bible_api::NotePassage {
                        bible_id: b,
                        passage_id: p.clone(),
                    }),
                    _ => None,
                }),
                language_tag: Some(note.language_tag.clone()),
                tags: Some(Some(note.tags.clone())),
                ..Default::default()
            };
            let updated_note = client.update_note(token, sid, &patch).await?;
            let updated = updated_note
                .updated_dt
                .as_deref()
                .and_then(user_data::parse_rfc3339_to_unix)
                .unwrap_or_else(user_data::now_unix);
            store.mark_note_synced(&note.local_id, sid, updated);
        }
    }
    Ok(())
}

fn run_sync(state: Signal<AccountState>, scope: Scope) {
    set_state(state, |s| {
        s.busy = true;
        s.error = None;
    });
    spawn(async move {
        if let Err(e) = sync_all_inner(state, scope).await {
            set_state(state, |s| {
                s.busy = false;
                if s.error.is_none() {
                    s.error = Some(e.to_string());
                }
            });
        }
    });
}

/// Restore a saved session at startup (refreshing + syncing if present).
/// Never touches the network when signed out.
pub fn restore(state: Signal<AccountState>, scope: Scope) {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let Some(mut session) = auth::load_session() else {
            return;
        };
        set_state(state, |s| signed_in_from(s, &session));
        spawn(async move {
            let Some(client) = bible_api::shared_client() else {
                return;
            };
            match fresh_token(&client, &mut session).await {
                Ok(_) => run_sync(state, scope),
                Err(e) => {
                    // Rotated-then-failed or revoked: the stored session is
                    // unusable; clear it rather than retrying forever.
                    auth::clear_session();
                    set_state(state, |s| {
                        s.status = AccountStatus::SignedOut;
                        s.user_name = None;
                        s.user_email = None;
                        s.error = Some(format!("session expired: {e}"));
                    });
                }
            }
        });
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (state, scope);
    }
}

/// Start the browser sign-in flow. The loopback listener starts before the
/// browser opens; it times out after five minutes.
pub fn sign_in(state: Signal<AccountState>, scope: Scope) {
    #[cfg(not(target_arch = "wasm32"))]
    {
        if state.read().busy || state.read().status == AccountStatus::SigningIn {
            return;
        }
        let Some(client) = bible_api::shared_client() else {
            set_state(state, |s| {
                s.error = Some(
                    "No YouVersion App Key configured. Register an app at \
                     platform.youversion.com, add callback \
                     http://localhost:8765/callback, and put the App Key in \
                     ~/.config/bible-app/youversion-app-key."
                        .into(),
                );
            });
            return;
        };
        let flow = match auth::PkceFlow::generate() {
            Ok(f) => f,
            Err(e) => {
                set_state(state, |s| s.error = Some(e.to_string()));
                return;
            }
        };
        let url = flow.authorize_url(client.app_key(), auth::LOOPBACK_REDIRECT_URI);
        let expected_state = flow.state.clone();
        set_state(state, |s| {
            s.status = AccountStatus::SigningIn;
            s.busy = true;
            s.error = None;
        });
        spawn(async move {
            let wait = tokio::spawn({
                let expected_state = expected_state.clone();
                async move {
                    auth::wait_for_sign_in(
                        auth::LOOPBACK_REDIRECT_URI,
                        &expected_state,
                        Duration::from_secs(300),
                    )
                    .await
                }
            });
            if !auth::open_browser(&url) {
                wait.abort();
                set_state(state, |s| {
                    s.status = AccountStatus::SignedOut;
                    s.busy = false;
                    s.error = Some("could not open your browser for sign-in".into());
                });
                return;
            }
            let hit = match wait.await {
                Ok(Ok(hit)) => hit,
                Ok(Err(e)) => {
                    set_state(state, |s| {
                        s.status = AccountStatus::SignedOut;
                        s.busy = false;
                        s.error = Some(e.to_string());
                    });
                    return;
                }
                Err(_) => {
                    set_state(state, |s| {
                        s.status = AccountStatus::SignedOut;
                        s.busy = false;
                        s.error = Some("sign-in was cancelled".into());
                    });
                    return;
                }
            };
            let exchange = client
                .exchange_code(&hit.code, &flow.verifier, auth::LOOPBACK_REDIRECT_URI)
                .await;
            let tokens = match exchange.and_then(|t| {
                let Some(id_token) = t.id_token.clone() else {
                    return Err(bible_api::ApiError::Parse(
                        "token response carried no ID token".into(),
                    ));
                };
                Ok((t, id_token))
            }) {
                Ok(pair) => pair,
                Err(e) => {
                    set_state(state, |s| {
                        s.status = AccountStatus::SignedOut;
                        s.busy = false;
                        s.error = Some(e.to_string());
                    });
                    return;
                }
            };
            let (tokens, id_token) = tokens;
            match client
                .verify_id_token(&id_token, Some(&flow.nonce))
                .await
            {
                Ok(user) => {
                    let session =
                        auth::Session::from_tokens(&tokens, hit.granted_permissions, user);
                    if let Err(e) = auth::save_session(&session) {
                        set_state(state, |s| {
                            s.status = AccountStatus::SignedOut;
                            s.busy = false;
                            s.error = Some(format!("could not save session: {e}"));
                        });
                        return;
                    }
                    set_state(state, |s| signed_in_from(s, &session));
                    run_sync(state, scope);
                }
                Err(e) => {
                    set_state(state, |s| {
                        s.status = AccountStatus::SignedOut;
                        s.busy = false;
                        s.error = Some(format!("could not verify sign-in: {e}"));
                    });
                }
            }
        });
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (state, scope);
    }
}

pub fn sign_out(state: Signal<AccountState>) {
    #[cfg(not(target_arch = "wasm32"))]
    auth::clear_session();
    set_state(state, |s| {
        let has_key = s.has_app_key;
        *s = AccountState::signed_out(has_key);
    });
}

pub fn sync_now(state: Signal<AccountState>, scope: Scope) {
    if state.read().status != AccountStatus::SignedIn || state.read().busy {
        return;
    }
    run_sync(state, scope);
}

/// Push one highlight change if signed in (the local store row is already
/// updated by the caller).
pub fn push_highlight(
    state: Signal<AccountState>,
    bible_id: u32,
    passage_id: String,
    color: Option<String>,
) {
    #[cfg(not(target_arch = "wasm32"))]
    {
        if bible_id == 0 || state.read().status != AccountStatus::SignedIn {
            return;
        }
        spawn(async move {
            let Some(client) = bible_api::shared_client() else { return };
            let Some(mut session) = auth::load_session() else { return };
            let token = match fresh_token(&client, &mut session).await {
                Ok(t) => t,
                Err(e) => {
                    set_state(state, |s| s.error = Some(e.to_string()));
                    return;
                }
            };
            let result = match &color {
                Some(c) => client
                    .upsert_highlight(&token, bible_id, &passage_id, c)
                    .await
                    .map(|_| ()),
                None => client.delete_highlight(&token, bible_id, &passage_id).await,
            };
            match result {
                Ok(()) => {
                    if let Some(store) = user_store() {
                        store.mark_highlight_synced(bible_id, &passage_id);
                    }
                }
                Err(e) => set_state(state, |s| s.error = Some(e.to_string())),
            }
        });
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (state, bible_id, passage_id, color);
    }
}

/// Push one note create/update/delete if signed in.
pub fn push_note(state: Signal<AccountState>, local_id: String) {
    #[cfg(not(target_arch = "wasm32"))]
    {
        if state.read().status != AccountStatus::SignedIn {
            return;
        }
        spawn(async move {
            let Some(client) = bible_api::shared_client() else { return };
            let Some(mut session) = auth::load_session() else { return };
            let token = match fresh_token(&client, &mut session).await {
                Ok(t) => t,
                Err(e) => {
                    set_state(state, |s| s.error = Some(e.to_string()));
                    return;
                }
            };
            let Some(store) = user_store() else { return };
            let Some(note) = store
                .pending_notes()
                .into_iter()
                .find(|n| n.local_id == local_id)
            else {
                return;
            };
            if let Err(e) = push_one_note(&client, &token, &note).await {
                set_state(state, |s| s.error = Some(e.to_string()));
            }
        });
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (state, local_id);
    }
}

/// Pull one chapter's highlights into the local store (signed in only).
/// Completion bumps `sync_tick` so the reader re-applies colors.
pub fn pull_chapter_highlights(
    state: Signal<AccountState>,
    bible_id: u32,
    chapter_passage: String,
) {
    #[cfg(not(target_arch = "wasm32"))]
    {
        if state.read().status != AccountStatus::SignedIn {
            return;
        }
        spawn(async move {
            let Some(client) = bible_api::shared_client() else { return };
            let Some(mut session) = auth::load_session() else { return };
            let token = match fresh_token(&client, &mut session).await {
                Ok(t) => t,
                Err(e) => {
                    set_state(state, |s| s.error = Some(e.to_string()));
                    return;
                }
            };
            match client
                .list_highlights(&token, bible_id, &chapter_passage)
                .await
            {
                Ok(rows) => {
                    if let Some(store) = user_store() {
                        for h in &rows {
                            store.apply_remote_highlight(
                                h.bible_id,
                                &h.passage_id,
                                &h.color.to_ascii_lowercase(),
                                0,
                            );
                        }
                    }
                    set_state(state, |s| {
                        s.sync_tick = s.sync_tick.wrapping_add(1);
                        s.last_synced_at = Some(user_data::now_unix());
                    });
                }
                Err(e) => set_state(state, |s| s.error = Some(e.to_string())),
            }
        });
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (state, bible_id, chapter_passage);
    }
}
