//! YouVersion user sign-in: OAuth 2.0 authorization-code flow with PKCE
//! (public client, no client secret), plus secure local session storage.
//!
//! Ground truth (docs verified 2026-12-16, cross-checked against the
//! official `youversion/platform-sdk-react` source):
//! - `client_id` is the app's App Key (same value as `X-YVP-App-Key`).
//! - Scopes are OIDC/data scopes (`openid profile email read_notes
//!   write_notes`); `highlights` is a separate, user-togglable
//!   *permission* sent as `requested_permissions=highlights` — never a scope.
//! - Since the 2026-07-20 breaking change the first browser callback is
//!   state-only; identity comes from the verified ID token after exchange.
//!   The two-hop flow is: authorize -> redirect_uri?state=... ->
//!   GET /auth/callback?state=... -> redirect_uri?code=...&state=... ->
//!   POST /auth/token.
//! - Refresh tokens ROTATE and are single-use: the new pair must be
//!   persisted immediately or the session is dead.
//! - Bookmarks are explicitly unsupported by the Platform API and must not
//!   be requested; there are no plans/progress endpoints either.
//!
//! Desktop only in practice: the loopback callback server and session file
//! need a local OS. On wasm every entry point degrades to
//! [`ApiError::UnsupportedPlatform`] so the screenshot harness stays hermetic.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::ApiError;

pub const API_HOST_BASE: &str = "https://api.youversion.com";
pub const AUTHORIZE_URL: &str = "https://api.youversion.com/auth/authorize";
pub const TOKEN_URL: &str = "https://api.youversion.com/auth/token";
pub const CALLBACK_REPLAY_URL: &str = "https://api.youversion.com/auth/callback";
pub const JWKS_URL: &str = "https://api.youversion.com/.well-known/jwks.json";
pub const ID_TOKEN_ISSUER: &str = "https://api.youversion.com/auth/token";

/// Loopback redirect the desktop app listens on. The exact string must be
/// registered as a Callback URI in the app's Platform Portal settings, or
/// `/auth/authorize` rejects the request before any sign-in session exists.
pub const LOOPBACK_REDIRECT_URI: &str = "http://localhost:8765/callback";

/// Every scope this app needs for full sync: profile claims plus notes.
/// Highlights access rides on `requested_permissions`, not a scope.
pub const SIGN_IN_SCOPES: [&str; 5] = ["openid", "profile", "email", "read_notes", "write_notes"];
pub const HIGHLIGHTS_PERMISSION: &str = "highlights";

/// Refresh when the access token has under this much life left.
pub const REFRESH_SKEW_SECS: i64 = 120;

pub fn now_unix() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Random bytes from the OS. Desktop only; wasm has no `/dev/urandom`.
#[cfg(not(target_arch = "wasm32"))]
fn random_bytes(len: usize) -> Result<Vec<u8>, ApiError> {
    use std::io::Read;
    let mut buf = vec![0u8; len];
    let mut f = std::fs::File::open("/dev/urandom")
        .map_err(|e| ApiError::Network(format!("cannot open /dev/urandom: {e}")))?;
    f.read_exact(&mut buf)
        .map_err(|e| ApiError::Network(format!("cannot read randomness: {e}")))?;
    Ok(buf)
}

#[cfg(target_arch = "wasm32")]
fn random_bytes(_len: usize) -> Result<Vec<u8>, ApiError> {
    Err(ApiError::UnsupportedPlatform)
}

fn b64url_random(len: usize) -> Result<String, ApiError> {
    Ok(URL_SAFE_NO_PAD.encode(random_bytes(len)?))
}

/// PKCE (RFC 7636) S256 challenge for a verifier string.
pub fn pkce_challenge(verifier: &str) -> String {
    let digest = Sha256::digest(verifier.as_bytes());
    URL_SAFE_NO_PAD.encode(digest)
}

/// A UUIDv4 minted from OS randomness. No `uuid` dependency needed for the
/// idempotency keys the highlights/notes create endpoints require.
#[cfg(not(target_arch = "wasm32"))]
pub fn new_uuid() -> Result<String, ApiError> {
    let mut b = random_bytes(16)?;
    b[6] = (b[6] & 0x0f) | 0x40; // version 4
    b[8] = (b[8] & 0x3f) | 0x80; // variant 10xx
    Ok(format!(
        "{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7], b[8], b[9], b[10], b[11], b[12], b[13],
        b[14], b[15]
    ))
}

#[cfg(target_arch = "wasm32")]
pub fn new_uuid() -> Result<String, ApiError> {
    Err(ApiError::UnsupportedPlatform)
}

// ---------------------------------------------------------------------------
// PKCE flow
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct PkceFlow {
    pub verifier: String,
    pub challenge: String,
    pub state: String,
    pub nonce: String,
}

impl PkceFlow {
    pub fn generate() -> Result<Self, ApiError> {
        // 32 random bytes = 43-char verifier, matching the official SDKs.
        let verifier = b64url_random(32)?;
        let challenge = pkce_challenge(&verifier);
        Ok(Self {
            challenge,
            verifier,
            state: b64url_random(24)?,
            nonce: b64url_random(24)?,
        })
    }

    /// Auth Call 1 URL. `requested_permissions=highlights` is comma-joined
    /// (the SDK wire format); it is a permission, not an OAuth scope.
    pub fn authorize_url(&self, app_key: &str, redirect_uri: &str) -> String {
        let mut url = url::Url::parse(AUTHORIZE_URL).expect("static authorize URL");
        url.query_pairs_mut()
            .append_pair("response_type", "code")
            .append_pair("client_id", app_key)
            .append_pair("redirect_uri", redirect_uri)
            .append_pair("scope", &SIGN_IN_SCOPES.join(" "))
            .append_pair("nonce", &self.nonce)
            .append_pair("state", &self.state)
            .append_pair("code_challenge", &self.challenge)
            .append_pair("code_challenge_method", "S256")
            .append_pair("requested_permissions", HIGHLIGHTS_PERMISSION);
        url.to_string()
    }
}

// ---------------------------------------------------------------------------
// Tokens & identity
// ---------------------------------------------------------------------------

fn expires_in_de<'de, D>(d: D) -> Result<u64, D::Error>
where
    D: serde::Deserializer<'de>,
{
    // The documented payload shows expires_in as a quoted string; tolerate
    // both string and number forms across API/SDK revisions.
    let v = serde_json::Value::deserialize(d)?;
    match &v {
        serde_json::Value::Number(n) => n.as_u64().ok_or_else(|| {
            serde::de::Error::custom("expires_in is not a non-negative integer")
        }),
        serde_json::Value::String(s) => s.trim().parse::<u64>().map_err(serde::de::Error::custom),
        _ => Err(serde::de::Error::custom("expires_in must be a string or number")),
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct TokenSet {
    pub access_token: String,
    pub token_type: Option<String>,
    #[serde(default, deserialize_with = "expires_in_de")]
    pub expires_in: u64,
    #[serde(default)]
    pub refresh_token: Option<String>,
    #[serde(default)]
    pub id_token: Option<String>,
    #[serde(default)]
    pub scope: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UserInfo {
    pub id: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub email: Option<String>,
    #[serde(default)]
    pub profile_picture: Option<String>,
}

/// The persisted sign-in session. Tokens live ONLY in this file (mode 0600)
/// under the user config dir — never in the repo, never logged.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Session {
    pub access_token: String,
    pub refresh_token: Option<String>,
    pub expires_at_unix: i64,
    pub scope: String,
    #[serde(default)]
    pub granted_permissions: Vec<String>,
    pub user: UserInfo,
}

impl Session {
    pub fn from_tokens(tokens: &TokenSet, granted_permissions: Vec<String>, user: UserInfo) -> Self {
        Self {
            access_token: tokens.access_token.clone(),
            refresh_token: tokens.refresh_token.clone(),
            expires_at_unix: now_unix() + tokens.expires_in as i64,
            scope: tokens.scope.clone(),
            granted_permissions,
            user,
        }
    }

    pub fn needs_refresh(&self) -> bool {
        self.expires_at_unix - REFRESH_SKEW_SECS <= now_unix()
    }

    pub fn is_expired(&self) -> bool {
        self.expires_at_unix <= now_unix()
    }

    /// Fold a refreshed token pair into the session. The caller MUST persist
    /// the session immediately: refresh tokens are single-use rotating.
    pub fn apply_refresh(&mut self, tokens: &TokenSet) {
        self.access_token = tokens.access_token.clone();
        if tokens.refresh_token.is_some() {
            self.refresh_token = tokens.refresh_token.clone();
        }
        self.expires_at_unix = now_unix() + tokens.expires_in as i64;
        if !tokens.scope.is_empty() {
            self.scope = tokens.scope.clone();
        }
    }
}

// ---------------------------------------------------------------------------
// Session storage (config dir, same resolution as the App Key file)
// ---------------------------------------------------------------------------

#[cfg(not(target_arch = "wasm32"))]
pub fn session_file() -> Option<std::path::PathBuf> {
    session_file_in(
        std::env::var("XDG_CONFIG_HOME").ok().as_deref(),
        std::env::var("HOME").ok().as_deref(),
    )
}

#[cfg(not(target_arch = "wasm32"))]
fn session_file_in(
    xdg_config_home: Option<&str>,
    home: Option<&str>,
) -> Option<std::path::PathBuf> {
    if let Some(xdg) = xdg_config_home.filter(|v| !v.trim().is_empty()) {
        return Some(std::path::PathBuf::from(xdg).join("bible-app").join("session.json"));
    }
    let home = home.filter(|v| !v.trim().is_empty())?;
    Some(
        std::path::PathBuf::from(home)
            .join(".config")
            .join("bible-app")
            .join("session.json"),
    )
}

#[cfg(target_arch = "wasm32")]
pub fn session_file() -> Option<std::path::PathBuf> {
    None
}

#[cfg(not(target_arch = "wasm32"))]
pub fn load_session() -> Option<Session> {
    let path = session_file()?;
    let text = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&text).ok()
}

#[cfg(target_arch = "wasm32")]
pub fn load_session() -> Option<Session> {
    None
}

/// Atomic write-then-rename with owner-only permissions, mirroring the
/// appearance persistence in the app crate. A crash mid-write must never
/// truncate the only copy of a rotating refresh token.
#[cfg(not(target_arch = "wasm32"))]
pub fn save_session(session: &Session) -> Result<(), ApiError> {
    let path = session_file()
        .ok_or_else(|| ApiError::Network("no config directory for session storage".into()))?;
    save_session_to(&path, session)
}

#[cfg(not(target_arch = "wasm32"))]
fn save_session_to(path: &std::path::Path, session: &Session) -> Result<(), ApiError> {
    use std::io::Write;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| ApiError::Network(format!("cannot create session dir: {e}")))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(parent, std::fs::Permissions::from_mode(0o700));
        }
    }
    let json = serde_json::to_string(session)
        .map_err(|e| ApiError::Parse(format!("cannot encode session: {e}")))?;
    let tmp = path.with_extension("json.tmp");
    {
        let mut opts = std::fs::OpenOptions::new();
        opts.write(true).create(true).truncate(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        let mut f = opts
            .open(&tmp)
            .map_err(|e| ApiError::Network(format!("cannot write session: {e}")))?;
        f.write_all(json.as_bytes())
            .map_err(|e| ApiError::Network(format!("cannot write session: {e}")))?;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600));
    }
    std::fs::rename(&tmp, path)
        .map_err(|e| ApiError::Network(format!("cannot store session: {e}")))?;
    Ok(())
}

#[cfg(target_arch = "wasm32")]
pub fn save_session(_session: &Session) -> Result<(), ApiError> {
    Err(ApiError::UnsupportedPlatform)
}

#[cfg(not(target_arch = "wasm32"))]
pub fn clear_session() {
    if let Some(path) = session_file() {
        let _ = std::fs::remove_file(path);
    }
}

#[cfg(target_arch = "wasm32")]
pub fn clear_session() {}

// ---------------------------------------------------------------------------
// ID-token verification (RS256 against the published JWKS)
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
struct IdClaims {
    sub: String,
    #[serde(default)]
    yvp_id: Option<String>,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    email: Option<String>,
    #[serde(default)]
    profile_picture: Option<String>,
    #[serde(default)]
    nonce: Option<String>,
}

/// Verify an ID token: RS256 signature against the JWKS key named by `kid`,
/// exact issuer, audience = this app's App Key, expiry, and nonce match.
/// Never trust unverified claims for identity (unlike the browser SDK,
/// which only decodes — a desktop app has no excuse).
pub fn verify_id_token(
    id_token: &str,
    app_key: &str,
    expected_nonce: Option<&str>,
    jwks_json: &str,
) -> Result<UserInfo, ApiError> {
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (id_token, app_key, expected_nonce, jwks_json);
        Err(ApiError::UnsupportedPlatform)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        verify_id_token_inner(id_token, app_key, expected_nonce, jwks_json)
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn verify_id_token_inner(
    id_token: &str,
    app_key: &str,
    expected_nonce: Option<&str>,
    jwks_json: &str,
) -> Result<UserInfo, ApiError> {
    use jsonwebtoken::{decode, decode_header, Algorithm, DecodingKey, Validation};

    let header = decode_header(id_token)
        .map_err(|e| ApiError::Unauthorized(format!("unreadable ID token header: {e}")))?;
    if header.alg != Algorithm::RS256 {
        return Err(ApiError::Unauthorized("ID token is not RS256".into()));
    }
    let kid = header
        .kid
        .ok_or_else(|| ApiError::Unauthorized("ID token has no kid".into()))?;

    let jwks: serde_json::Value = serde_json::from_str(jwks_json)
        .map_err(|e| ApiError::Parse(format!("cannot parse JWKS: {e}")))?;
    let keys = jwks
        .get("keys")
        .and_then(|k| k.as_array())
        .ok_or_else(|| ApiError::Parse("JWKS has no keys array".into()))?;
    let jwk = keys
        .iter()
        .find(|k| k.get("kid").and_then(|v| v.as_str()) == Some(kid.as_str()))
        .ok_or_else(|| ApiError::Unauthorized(format!("no JWKS key for kid {kid}")))?;
    if jwk.get("kty").and_then(|v| v.as_str()) != Some("RSA") {
        return Err(ApiError::Unauthorized("ID token key is not RSA".into()));
    }
    let n = jwk
        .get("n")
        .and_then(|v| v.as_str())
        .ok_or_else(|| ApiError::Parse("JWK missing n".into()))?;
    let e = jwk
        .get("e")
        .and_then(|v| v.as_str())
        .ok_or_else(|| ApiError::Parse("JWK missing e".into()))?;
    let key = DecodingKey::from_rsa_components(n, e)
        .map_err(|err| ApiError::Unauthorized(format!("bad RSA key: {err}")))?;

    let mut validation = Validation::new(Algorithm::RS256);
    validation.set_issuer(&[ID_TOKEN_ISSUER]);
    validation.set_audience(&[app_key]);
    validation.validate_exp = true;
    validation.leeway = 60;

    let decoded = decode::<IdClaims>(id_token, &key, &validation)
        .map_err(|err| ApiError::Unauthorized(format!("ID token verification failed: {err}")))?;
    let claims = decoded.claims;
    if let Some(expected) = expected_nonce {
        if claims.nonce.as_deref() != Some(expected) {
            return Err(ApiError::Unauthorized("ID token nonce mismatch".into()));
        }
    }
    Ok(UserInfo {
        id: claims.yvp_id.unwrap_or(claims.sub),
        name: claims.name,
        email: claims.email,
        profile_picture: claims.profile_picture,
    })
}

// ---------------------------------------------------------------------------
// Loopback callback server + browser launch (desktop)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub struct CallbackHit {
    pub code: String,
    #[allow(dead_code)]
    pub state: String,
    pub granted_permissions: Vec<String>,
}

/// Open `url` in the user's default browser (Linux desktop: `xdg-open`).
#[cfg(not(target_arch = "wasm32"))]
pub fn open_browser(url: &str) -> bool {
    std::process::Command::new("xdg-open")
        .arg(url)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .is_ok()
}

#[cfg(target_arch = "wasm32")]
pub fn open_browser(_url: &str) -> bool {
    false
}

#[cfg(not(target_arch = "wasm32"))]
fn parse_query(target: &str) -> Option<url::Url> {
    url::Url::parse(&format!("http://localhost{target}")).ok()
}

/// Listen on the loopback redirect URI until the two-hop YouVersion
/// callback completes. First hit is state-only: capture
/// `granted_permissions`, then 302 the browser to `/auth/callback?state=…`
/// (a top-level navigation, as the guide requires). Second hit carries
/// `code`. Favicon/other paths are 404'd and ignored.
#[cfg(not(target_arch = "wasm32"))]
pub async fn wait_for_sign_in(
    redirect_uri: &str,
    expected_state: &str,
    timeout: Duration,
) -> Result<CallbackHit, ApiError> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    let url = url::Url::parse(redirect_uri)
        .map_err(|e| ApiError::Validation(format!("bad redirect_uri: {e}")))?;
    // Bind IPv4 loopback explicitly: "localhost" may resolve to ::1 first,
    // while browsers/clients commonly dial 127.0.0.1. The redirect_uri
    // string itself stays "localhost" (it must match the Portal entry).
    let host = match url.host_str().unwrap_or("localhost") {
        "localhost" => "127.0.0.1".to_owned(),
        other => other.to_owned(),
    };
    let port = url.port().unwrap_or(8765);
    let path = url.path().to_owned();
    let listener = tokio::net::TcpListener::bind((host.as_str(), port))
        .await
        .map_err(|e| ApiError::Network(format!("cannot listen on {host}:{port}: {e}")))?;

    let deadline = tokio::time::Instant::now() + timeout;
    let mut granted_permissions: Vec<String> = Vec::new();

    loop {
        let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
        if remaining.is_zero() {
            return Err(ApiError::Network(
                "sign-in timed out waiting for the browser callback".into(),
            ));
        }
        let (mut socket, _) = tokio::time::timeout(remaining, listener.accept())
            .await
            .map_err(|_| ApiError::Network("sign-in timed out waiting for the browser".into()))?
            .map_err(|e| ApiError::Network(format!("accept failed: {e}")))?;

        let mut buf = vec![0u8; 16384];
        let n = socket.read(&mut buf).await.unwrap_or(0);
        let request = String::from_utf8_lossy(&buf[..n]).into_owned();
        let target = request
            .split_whitespace()
            .nth(1)
            .unwrap_or("")
            .to_owned();
        let Some(parsed) = parse_query(&target) else {
            let _ = socket.write_all(b"HTTP/1.1 400 Bad Request\r\nContent-Length: 0\r\n\r\n").await;
            continue;
        };
        if parsed.path() != path {
            let _ = socket.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n").await;
            continue;
        }
        let get = |k: &str| {
            parsed
                .query_pairs()
                .find(|(key, _)| key == k)
                .map(|(_, v)| v.into_owned())
        };

        if let Some(error) = get("error") {
            let desc = get("error_description").unwrap_or_default();
            let body = format!(
                "<html><body><h1>Sign-in failed</h1><p>{error} {desc}</p><p>You can close this tab and try again in the Bible app.</p></body></html>"
            );
            respond_html(&mut socket, 200, &body).await;
            return Err(ApiError::Validation(format!(
                "authorization failed: {error} {desc}"
            )));
        }
        let Some(state) = get("state") else {
            let _ = socket.write_all(b"HTTP/1.1 400 Bad Request\r\nContent-Length: 0\r\n\r\n").await;
            continue;
        };
        if state != expected_state {
            let _ = socket.write_all(b"HTTP/1.1 400 Bad Request\r\nContent-Length: 0\r\n\r\n").await;
            return Err(ApiError::Unauthorized(
                "sign-in state mismatch (possible CSRF); aborting".into(),
            ));
        }
        if let Some(gp) = get("granted_permissions") {
            granted_permissions = gp
                .split(',')
                .map(|s| s.trim().to_owned())
                .filter(|s| !s.is_empty())
                .collect();
        }
        if let Some(code) = get("code") {
            let body = "<html><body><h1>Signed in</h1><p>You can close this tab and return to the Bible app.</p></body></html>";
            respond_html(&mut socket, 200, body).await;
            return Ok(CallbackHit {
                code,
                state,
                granted_permissions,
            });
        }
        // State-only first callback: replay state alone to /auth/callback.
        let location = format!("{CALLBACK_REPLAY_URL}?state={}", crate::percent_encode(&state));
        let resp = format!(
            "HTTP/1.1 302 Found\r\nLocation: {location}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
        );
        let _ = socket.write_all(resp.as_bytes()).await;
    }
}

#[cfg(not(target_arch = "wasm32"))]
async fn respond_html(socket: &mut tokio::net::TcpStream, status: u16, body: &str) {
    use tokio::io::AsyncWriteExt;
    let resp = format!(
        "HTTP/1.1 {status} OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        body.len(),
        body
    );
    let _ = socket.write_all(resp.as_bytes()).await;
}

#[cfg(target_arch = "wasm32")]
pub async fn wait_for_sign_in(
    _redirect_uri: &str,
    _expected_state: &str,
    _timeout: Duration,
) -> Result<CallbackHit, ApiError> {
    Err(ApiError::UnsupportedPlatform)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pkce_rfc7636_vector() {
        // RFC 7636 Appendix B, also the guide's worked example.
        assert_eq!(
            pkce_challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
    }

    #[test]
    fn authorize_url_separates_scopes_and_permissions() {
        let flow = PkceFlow {
            verifier: "v".into(),
            challenge: "c".into(),
            state: "s".into(),
            nonce: "n".into(),
        };
        let url = flow.authorize_url("APPKEY", LOOPBACK_REDIRECT_URI);
        let parsed = url::Url::parse(&url).unwrap();
        let get = |k: &str| {
            parsed
                .query_pairs()
                .find(|(key, _)| key == k)
                .map(|(_, v)| v.into_owned())
        };
        assert_eq!(get("response_type").as_deref(), Some("code"));
        assert_eq!(get("client_id").as_deref(), Some("APPKEY"));
        assert_eq!(get("redirect_uri").as_deref(), Some(LOOPBACK_REDIRECT_URI));
        let scope = get("scope").unwrap();
        for s in SIGN_IN_SCOPES {
            assert!(scope.split(' ').any(|x| x == s), "scope missing {s}: {scope}");
        }
        // highlights must NEVER be an OAuth scope.
        assert!(!scope.split(' ').any(|x| x == "highlights"));
        assert_eq!(get("requested_permissions").as_deref(), Some("highlights"));
        assert_eq!(get("code_challenge_method").as_deref(), Some("S256"));
    }

    #[test]
    fn token_set_expires_in_shapes() {
        let a: TokenSet = serde_json::from_str(
            r#"{"access_token":"a","expires_in":"3599","refresh_token":"r","scope":"openid"}"#,
        )
        .unwrap();
        assert_eq!(a.expires_in, 3599);
        let b: TokenSet =
            serde_json::from_str(r#"{"access_token":"a","expires_in":3599}"#).unwrap();
        assert_eq!(b.expires_in, 3599);
    }

    #[test]
    fn session_file_resolution() {
        assert_eq!(
            session_file_in(Some("/xdg"), Some("/home/u")),
            Some(std::path::PathBuf::from("/xdg/bible-app/session.json"))
        );
        assert_eq!(
            session_file_in(None, Some("/home/u")),
            Some(std::path::PathBuf::from("/home/u/.config/bible-app/session.json"))
        );
        assert_eq!(session_file_in(None, None), None);
    }


    // RSA fixture generated with openssl (throwaway key, committed only as
    // public parts + one signature). aud="test-app-key", nonce="test-nonce",
    // exp=2100-01-01 so the fixture never rots.
    const FIXTURE_TOKEN: &str = "eyJhbGciOiJSUzI1NiIsImtpZCI6InRlc3Qta2V5LTEiLCJ0eXAiOiJKV1QifQ.eyJzdWIiOiIxMTExMTExMS0yMjIyLTMzMzMtNDQ0NC01NTU1NTU1NTU1NTUiLCJ5dnBfaWQiOiIxMTExMTExMS0yMjIyLTMzMzMtNDQ0NC01NTU1NTU1NTU1NTUiLCJuYW1lIjoiVGVzdCBVc2VyIiwiZW1haWwiOiJ0QGV4YW1wbGUuY29tIiwibm9uY2UiOiJ0ZXN0LW5vbmNlIiwiaXNzIjoiaHR0cHM6Ly9hcGkueW91dmVyc2lvbi5jb20vYXV0aC90b2tlbiIsImF1ZCI6InRlc3QtYXBwLWtleSIsImV4cCI6NDEwMjQ0NDgwMCwiaWF0IjoxNzAwMDAwMDAwfQ.FGlXO-3-bPqpvAvQIeR5aKWFUF_1uB_42WPH09m7ENci0yhZz8f5qkK2Bt2knuc13J6ps781kDln5eH0kQQRk31NAnaoRw3j2EjEYgnUq9Aib51_pMqyYS4AlKpWRbGqnuVJBKTybMhpRw7Sv8a674Y7vVaYWIKJcK_sPH988XzOeG4enWUzVLxmGyP88zJ6LEYHBTB_OlibuK_WyLZB2vyXPoO1OVbyHpVV7HtsOSZscM4Dxbl54ZfFlzXsL0NhzIQDIlqbNHkaN-qVahl7srd29hHhSxu98Cn9AqLGU9msogOFg7pBTv1AAnvAuGxuK0PfeoBAO4Dk9DRFxYddfQ";
    const FIXTURE_JWKS: &str = r#"{"keys": [{"kty": "RSA", "use": "sig", "kid": "test-key-1", "alg": "RS256", "n": "lE5o7KmV7yZESgFdWbqwCuylapEz0iKfnTf3am7QysOiM83PDMgRRJwQsHuz5nyvhM5kXKEAvhRDmLI4z0mN6SwLGRJxstlp_ye2gr0fe4M3hlbCc-oNjqHGXtFR9EWXUg3mEsGVCUF6yXJLWQXgyYBtTm9cMRsilui7HJNKORQ1iADvck9JuI3m89LpFOHWCeCGf4cAFbNnIu6A_r1-5AEnb5ow59yhjosUlKV2tYtv1WnP-HWo0ytGrSYY4huvfb4W3GIxTWWgN35znIwzVbDWg1-NAWn3ZaiDcIJqum7I0zHvGxdi6gcmbKzkDaeYiT4jd0sfAg8mk5A4lDZvDw", "e": "AQAB"}]}"#;

    #[test]
    fn id_token_verifies() {
        let info = verify_id_token(FIXTURE_TOKEN, "test-app-key", Some("test-nonce"), FIXTURE_JWKS)
            .expect("valid RS256 ID token verifies");
        assert_eq!(info.id, "11111111-2222-3333-4444-555555555555");
        assert_eq!(info.name.as_deref(), Some("Test User"));
        assert_eq!(info.email.as_deref(), Some("t@example.com"));
    }

    #[test]
    fn id_token_rejects_wrong_audience_and_nonce() {
        assert!(verify_id_token(FIXTURE_TOKEN, "other-app", None, FIXTURE_JWKS).is_err());
        assert!(verify_id_token(FIXTURE_TOKEN, "test-app-key", Some("wrong"), FIXTURE_JWKS).is_err());
        assert!(verify_id_token(FIXTURE_TOKEN, "test-app-key", None, "{}").is_err());
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn loopback_two_hop_callback() {
        use std::io::{Read, Write};
        let uri = "http://localhost:18765/callback";
        let server = tokio::spawn(wait_for_sign_in(
            uri,
            "STATE123",
            std::time::Duration::from_secs(15),
        ));
        // Give the listener a moment to bind.
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;

        let hit1 = std::thread::spawn(|| {
            let mut s = std::net::TcpStream::connect("127.0.0.1:18765").unwrap();
            s.write_all(b"GET /callback?state=STATE123&granted_permissions=highlights HTTP/1.1\r\nHost: localhost\r\n\r\n").unwrap();
            let mut buf = String::new();
            s.read_to_string(&mut buf).unwrap();
            buf
        })
        .join()
        .unwrap();
        assert!(hit1.starts_with("HTTP/1.1 302"), "{hit1}");
        assert!(hit1.contains("/auth/callback?state=STATE123"), "{hit1}");

        let response2 = std::thread::spawn(|| {
            let mut s = std::net::TcpStream::connect("127.0.0.1:18765").unwrap();
            s.write_all(b"GET /callback?code=CODE42&state=STATE123 HTTP/1.1\r\nHost: localhost\r\n\r\n").unwrap();
            let mut buf = String::new();
            s.read_to_string(&mut buf).unwrap();
            buf
        })
        .join()
        .unwrap();
        assert!(response2.starts_with("HTTP/1.1 200"), "{response2}");

        let hit = server.await.unwrap().expect("callback completes");
        assert_eq!(hit.code, "CODE42");
        assert_eq!(hit.granted_permissions, vec!["highlights".to_owned()]);
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn session_round_trip_and_permissions() {
        let dir = std::env::temp_dir().join(format!("bible-app-session-test-{}", std::process::id()));
        let path = dir.join("bible-app").join("session.json");
        let session = Session {
            access_token: "tok".into(),
            refresh_token: Some("ref".into()),
            expires_at_unix: 4102444800,
            scope: "openid".into(),
            granted_permissions: vec!["highlights".into()],
            user: UserInfo {
                id: "u1".into(),
                name: Some("Test User".into()),
                email: Some("t@example.com".into()),
                profile_picture: None,
            },
        };
        save_session_to(&path, &session).unwrap();
        let loaded: Session = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(loaded, session);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&path).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600, "session file must be owner-only");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
