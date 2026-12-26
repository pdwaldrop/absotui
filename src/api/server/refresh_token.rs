use crate::utils::http_client::api_client;
use crate::utils::encrypt_token::encrypt_token;
use crate::db::crud::update_user_tokens;
use color_eyre::eyre::{Result, Report};
use serde::Deserialize;
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use log::{info, warn, error};
use std::collections::HashMap;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
struct RefreshUserInfo {
    access_token: Option<String>,
    refresh_token: Option<String>,
}

#[derive(Deserialize, Debug)]
struct RefreshResponse {
    user: RefreshUserInfo,
}

// Audiobookshelf's access token defaults to a 1 hour lifetime (server-side
// `TokenManager.js`, `AccessTokenExpiry`). Refreshing this far ahead of the real
// expiry means a task that only checks once per loop tick (every ~1s during
// playback, ~200ms in the main render loop) never has a realistic chance of still
// being caught holding an expired token.
const REFRESH_MARGIN_SECS: i64 = 10 * 60;

// Server time minus this computer's time, in seconds, measured from the server's own
// `Date` header (see `sync_clock_with_server`). Token expiry is the server's clock, so
// every "is it expired / about to expire" check has to be made on the server's time - on
// a computer whose clock is off, a token the server already rejects looks valid locally
// and never gets refreshed.
static CLOCK_OFFSET_SECS: AtomicI64 = AtomicI64::new(0);

// After a refresh fails for a reason that doesn't kill the token (server down, 5xx),
// don't ask again for this long - the loop ticks several times a second and would
// otherwise hammer a server that is already struggling. Keyed by server address.
const TRANSIENT_RETRY_AFTER: Duration = Duration::from_secs(15);
static TRANSIENT_FAILURES: LazyLock<Mutex<HashMap<String, Instant>>> = LazyLock::new(Default::default);

fn transient_failures() -> std::sync::MutexGuard<'static, HashMap<String, Instant>> {
    TRANSIENT_FAILURES.lock().unwrap_or_else(|e| e.into_inner())
}

// Below this a difference is just noise; above it the error screen says so.
const CLOCK_SKEW_NOTE_SECS: i64 = 120;

fn server_now() -> i64 {
    jiff::Timestamp::now().as_second() + CLOCK_OFFSET_SECS.load(Ordering::Relaxed)
}

pub fn server_now_ms() -> i64 {
    jiff::Timestamp::now().as_millisecond() + CLOCK_OFFSET_SECS.load(Ordering::Relaxed) * 1000
}

fn clock_offset_from_date_header(date_header: &str, local_now: i64) -> Option<i64> {
    jiff::fmt::rfc2822::parse(date_header).ok().map(|server_time| server_time.timestamp().as_second() - local_now)
}

/// Measures how far this computer's clock is from the server's, from the `Date` header
/// of a public request, and remembers it for every expiry check. A failure leaves the
/// previous value (0 at startup), i.e. the old behavior of trusting the local clock.
pub async fn sync_clock_with_server(server_address: &str) {
    let before = jiff::Timestamp::now().as_second();
    let Ok(response) = api_client().get(format!("{server_address}/ping")).send().await else {
        return;
    };
    let local_now = (before + jiff::Timestamp::now().as_second()) / 2;
    let Some(offset) = response
        .headers()
        .get(reqwest::header::DATE)
        .and_then(|date| date.to_str().ok())
        .and_then(|date| clock_offset_from_date_header(date, local_now))
    else {
        return;
    };
    CLOCK_OFFSET_SECS.store(offset, Ordering::Relaxed);
    if offset.abs() >= CLOCK_SKEW_NOTE_SECS {
        warn!("[sync_clock_with_server] This computer's clock differs from the server's by {offset}s");
    }
}

fn describe_clock_skew(offset: i64) -> Option<String> {
    if offset.abs() < CLOCK_SKEW_NOTE_SECS {
        return None;
    }
    let minutes = offset.abs() / 60;
    let amount = if minutes >= 60 { format!("{} h {} min", minutes / 60, minutes % 60) } else { format!("{minutes} min") };
    let direction = if offset > 0 { "behind" } else { "ahead of" };
    Some(format!(
        "This computer's clock is about {amount} {direction} the server's, and saved logins expire by the clock - \
         a wrong clock can make a working login look dead. Fix the clock (on Linux: sudo timedatectl set-ntp true), \
         then press Retry."
    ))
}

/// Set only when this computer's clock is clearly off from the server's - the error
/// screen leads with it, since it explains an otherwise baffling "rejected" login.
pub fn clock_skew_note() -> Option<String> {
    describe_clock_skew(CLOCK_OFFSET_SECS.load(Ordering::Relaxed))
}

/// The server explicitly rejected the refresh token - the only failure meaning it's dead
/// (`RefreshOutcome::Failed`); anything else is `TransientError`. Refresh tokens rotate on every use, so
/// callers must store the returned one too.
#[derive(Debug)]
struct RefreshRejected(reqwest::StatusCode);

impl std::fmt::Display for RefreshRejected {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Token refresh failed with status {}", self.0)
    }
}

impl std::error::Error for RefreshRejected {}

fn is_token_rejection(status: reqwest::StatusCode) -> bool {
    matches!(status.as_u16(), 400 | 401 | 403)
}

pub async fn refresh_access_token(server_address: &str, refresh_token: &str) -> Result<(String, String)> {
    let client = api_client();

    let response = client
        .post(format!("{server_address}/auth/refresh"))
        .header("x-refresh-token", refresh_token)
        .header("x-return-tokens", "true")
        .send()
        .await?;

    let status = response.status();
    if is_token_rejection(status) {
        return Err(Report::new(RefreshRejected(status)));
    }
    if !status.is_success() {
        return Err(Report::new(std::io::Error::other(format!("Token refresh failed with status {status}"))));
    }

    let parsed: RefreshResponse = response.json().await?;
    let new_access_token = parsed.user.access_token
        .filter(|t| !t.is_empty())
        .ok_or_else(|| Report::new(std::io::Error::other("Refresh response had no accessToken")))?;
    let new_refresh_token = parsed.user.refresh_token.unwrap_or_default();

    Ok((new_access_token, new_refresh_token))
}

/// Reads the `exp` claim out of a JWT's payload segment, no signature verification -
/// this only ever inspects Absotui's own token to decide whether to proactively renew
/// it, never untrusted input. Returns `false` (don't refresh) for anything that isn't
/// a 3-part JWT, which is what makes this a no-op for legacy non-expiring tokens.
fn is_token_expiring_soon(token: &str) -> bool {
    expiring_soon_at(token, server_now())
}

fn expiring_soon_at(token: &str, now: i64) -> bool {
    token_exp(token).is_some_and(|exp| exp - now < REFRESH_MARGIN_SECS)
}

/// `Some(true)`/`Some(false)` for a JWT with an `exp` claim, `None` for anything else
/// (a legacy non-expiring token) - used only to explain a rejected login.
pub fn is_token_expired(token: &str) -> Option<bool> {
    token_exp(token).map(|exp| exp <= server_now())
}

fn token_exp(token: &str) -> Option<i64> {
    let payload_b64 = token.split('.').nth(1)?;
    let payload_bytes = URL_SAFE_NO_PAD.decode(payload_b64).ok()?;
    let claims = serde_json::from_slice::<serde_json::Value>(&payload_bytes).ok()?;
    claims.get("exp").and_then(serde_json::Value::as_i64)
}

#[derive(PartialEq, Eq, Debug)]
pub enum RefreshOutcome {
    /// Token wasn't close to expiring, or there's no refresh token to use.
    NotNeeded,
    /// Refreshed and persisted - `token`/`refresh_token` were updated in place.
    Refreshed,
    /// The refresh token itself is dead (expired past its ~30 day lifetime, or
    /// revoked server-side) - the caller's session cannot be kept alive.
    Failed,
    /// Couldn't complete the refresh attempt at all (network unreachable, timeout,
    /// malformed response) - the refresh token itself might still be perfectly good.
    /// Callers should just leave the existing token in place and try again next
    /// tick, not treat this the same as a confirmed-dead refresh token.
    TransientError,
}

/// Renews the token when it's near expiry. Called at the top of each loop tick by the main loop and by
/// every playback task (each holds its own copy), so a token that went stale during sleep is renewed
/// before that tick's own requests.
pub async fn maybe_refresh_token(
    token: &mut String,
    refresh_token: &mut String,
    username: &str,
    server_address: &str,
) -> RefreshOutcome {
    if refresh_token.is_empty() || !is_token_expiring_soon(token) {
        return RefreshOutcome::NotNeeded;
    }
    if in_transient_backoff(server_address) {
        return RefreshOutcome::TransientError;
    }
    refresh_now(token, refresh_token, username, server_address).await
}

fn in_transient_backoff(server_address: &str) -> bool {
    transient_failures().get(server_address).is_some_and(|at| at.elapsed() < TRANSIENT_RETRY_AFTER)
}

/// Whether `maybe_refresh_token` would contact the server right now - lets the main loop check
/// cheaply and run the refresh itself in the background.
pub fn refresh_due(token: &str, refresh_token: &str, server_address: &str) -> bool {
    !refresh_token.is_empty() && is_token_expiring_soon(token) && !in_transient_backoff(server_address)
}

/// Refreshes whatever the token's own expiry says - for when the server has just rejected
/// a token that looked fine (see `App::new`'s retry after a 401).
pub async fn refresh_now(
    token: &mut String,
    refresh_token: &mut String,
    username: &str,
    server_address: &str,
) -> RefreshOutcome {
    if refresh_token.is_empty() {
        return RefreshOutcome::NotNeeded;
    }

    match refresh_access_token(server_address, refresh_token).await {
        Ok((new_access_token, new_refresh_token)) => {
            match (encrypt_token(&new_access_token), encrypt_token(&new_refresh_token)) {
                (Ok(enc_access), Ok(enc_refresh)) => {
                    let _ = update_user_tokens(username, &enc_access, &enc_refresh);
                }
                _ => error!("[refresh_now] Refreshed the token but couldn't encrypt it for storage - the DB will keep the old one until next login"),
            }
            *token = new_access_token;
            *refresh_token = new_refresh_token;
            transient_failures().remove(server_address);
            info!("[refresh_now] Access token refreshed for {username}");
            RefreshOutcome::Refreshed
        }
        Err(e) => {
            error!("[refresh_now] Refresh failed for {username}: {e}");
            if e.downcast_ref::<RefreshRejected>().is_some() {
                RefreshOutcome::Failed
            } else {
                transient_failures().insert(server_address.to_string(), Instant::now());
                RefreshOutcome::TransientError
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake_jwt_with_exp(exp: i64) -> String {
        let payload = serde_json::json!({ "exp": exp, "userId": "abc", "type": "access" });
        let payload_b64 = URL_SAFE_NO_PAD.encode(payload.to_string());
        format!("header.{payload_b64}.signature")
    }

    #[test]
    fn token_expiring_within_the_margin_is_flagged() {
        let exp = jiff::Timestamp::now().as_second() + 60; // 1 minute left
        assert!(is_token_expiring_soon(&fake_jwt_with_exp(exp)));
    }

    #[test]
    fn token_expiring_well_outside_the_margin_is_not_flagged() {
        let exp = jiff::Timestamp::now().as_second() + 3600; // 1 hour left
        assert!(!is_token_expiring_soon(&fake_jwt_with_exp(exp)));
    }

    #[test]
    fn already_expired_token_is_flagged() {
        let exp = jiff::Timestamp::now().as_second() - 60; // expired 1 minute ago
        assert!(is_token_expiring_soon(&fake_jwt_with_exp(exp)));
    }

    #[test]
    fn is_token_expired_distinguishes_expired_valid_and_non_jwt() {
        let now = jiff::Timestamp::now().as_second();
        assert_eq!(is_token_expired(&fake_jwt_with_exp(now - 60)), Some(true));
        assert_eq!(is_token_expired(&fake_jwt_with_exp(now + 3600)), Some(false));
        assert_eq!(is_token_expired("opaque-legacy-token"), None);
    }

    #[test]
    fn expiry_is_judged_on_the_servers_clock_not_a_slow_local_one() {
        let server_time = 1_800_000_000;
        // Expired 2 minutes ago by the server's clock...
        let token = fake_jwt_with_exp(server_time - 120);
        // ...but a local clock running an hour slow still sees ~58 minutes left.
        let local_time = server_time - 3600;
        assert!(!expiring_soon_at(&token, local_time));
        assert!(expiring_soon_at(&token, local_time + 3600));
    }

    #[test]
    fn clock_offset_comes_from_the_date_header() {
        let local_now = 1_800_000_000;
        let server_ahead = jiff::fmt::rfc2822::to_string(&jiff::Timestamp::from_second(local_now + 3900).unwrap().to_zoned_datetime(jiff::tz::TimeZone::UTC)).unwrap();
        assert_eq!(clock_offset_from_date_header(&server_ahead, local_now), Some(3900));
        assert_eq!(clock_offset_from_date_header("Wed, 21 Oct 2026 04:46:46 GMT", 1_792_558_006), Some(0));
        assert_eq!(clock_offset_from_date_header("not a date", local_now), None);
    }

    #[test]
    fn clock_skew_is_only_called_out_when_it_is_clearly_off() {
        assert_eq!(describe_clock_skew(0), None);
        assert_eq!(describe_clock_skew(-90), None);
        assert_eq!(describe_clock_skew(119), None);
        let behind = describe_clock_skew(3900).unwrap();
        assert!(behind.contains("1 h 5 min behind the server's"), "{behind}");
        assert!(behind.contains("timedatectl set-ntp true"), "{behind}");
        assert!(describe_clock_skew(-600).unwrap().contains("10 min ahead of the server's"));
        assert!(describe_clock_skew(300).unwrap().contains("5 min behind"));
    }

    #[test]
    fn legacy_non_jwt_token_is_never_flagged() {
        // No dots at all - a legacy Audiobookshelf `token` (pre-JWT auth) or any other
        // opaque string. This is what makes maybe_refresh_token a no-op for it.
        assert!(!is_token_expiring_soon("not-a-jwt-at-all"));
    }

    #[test]
    fn a_refresh_is_due_only_near_expiry_with_a_refresh_token_and_outside_the_backoff() {
        let now = jiff::Timestamp::now().as_second();
        let expiring = fake_jwt_with_exp(now + 60);
        let fresh = fake_jwt_with_exp(now + 3600);
        let server = "http://refresh-due.invalid";
        assert!(refresh_due(&expiring, "refresh", server));
        assert!(!refresh_due(&fresh, "refresh", server));
        assert!(!refresh_due(&expiring, "", server));
        transient_failures().insert(server.to_string(), Instant::now());
        assert!(!refresh_due(&expiring, "refresh", server));
        transient_failures().remove(server);
    }

    #[tokio::test]
    async fn maybe_refresh_token_is_a_no_op_without_a_refresh_token() {
        let mut token = fake_jwt_with_exp(jiff::Timestamp::now().as_second() - 60);
        let mut refresh_token = String::new();
        let outcome = maybe_refresh_token(&mut token, &mut refresh_token, "someone", "http://unreachable.invalid").await;
        assert_eq!(outcome, RefreshOutcome::NotNeeded);
    }

    // Regression test for a real incident: a momentary network blip while refreshing
    // was indistinguishable from the server actually rejecting the refresh token, so
    // every caller (see RefreshOutcome::Failed's callers) deleted the user's whole
    // local account over a connection hiccup that resolved itself moments later.
    #[tokio::test]
    async fn maybe_refresh_token_reports_transient_error_when_the_server_is_unreachable() {
        let mut token = fake_jwt_with_exp(jiff::Timestamp::now().as_second() - 60);
        let mut refresh_token = "some-refresh-token".to_string();
        // Port 1 is privileged/unbound - connection refused immediately, no DNS
        // dependency, deterministic and fast unlike a real timeout.
        let outcome = maybe_refresh_token(&mut token, &mut refresh_token, "someone", "http://127.0.0.1:1").await;
        assert_eq!(outcome, RefreshOutcome::TransientError);
    }

    // Closing with the request unread makes the OS reset the connection, and the client can
    // lose the reply - so a mock server reads the request first, as a real one does.
    async fn read_request(socket: &mut tokio::net::TcpStream) {
        use tokio::io::AsyncReadExt;
        let mut request = Vec::new();
        let mut chunk = [0u8; 512];
        while !request.windows(4).any(|window| window == b"\r\n\r\n") {
            match socket.read(&mut chunk).await {
                Ok(0) | Err(_) => break,
                Ok(n) => request.extend_from_slice(&chunk[..n]),
            }
        }
    }

    async fn outcome_for_status(status_line: &'static str) -> RefreshOutcome {
        use tokio::io::AsyncWriteExt;
        use tokio::net::TcpListener;

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            if let Ok((mut socket, _)) = listener.accept().await {
                read_request(&mut socket).await;
                let response = format!("HTTP/1.1 {status_line}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
                let _ = socket.write_all(response.as_bytes()).await;
            }
        });

        let server = format!("http://{addr}");
        transient_failures().remove(&server);
        let mut token = fake_jwt_with_exp(jiff::Timestamp::now().as_second() - 60);
        let mut refresh_token = "some-refresh-token".to_string();
        maybe_refresh_token(&mut token, &mut refresh_token, "someone", &server).await
    }

    #[tokio::test]
    async fn maybe_refresh_token_reports_failed_when_the_server_actually_rejects_it() {
        assert_eq!(outcome_for_status("401 Unauthorized").await, RefreshOutcome::Failed);
        assert_eq!(outcome_for_status("403 Forbidden").await, RefreshOutcome::Failed);
        assert_eq!(outcome_for_status("400 Bad Request").await, RefreshOutcome::Failed);
    }

    #[tokio::test]
    async fn a_transient_failure_is_not_retried_on_the_very_next_tick() {
        use std::sync::atomic::AtomicUsize;
        use std::sync::Arc;
        use tokio::io::AsyncWriteExt;
        use tokio::net::TcpListener;

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let hits = Arc::new(AtomicUsize::new(0));
        let counter = hits.clone();
        tokio::spawn(async move {
            while let Ok((mut socket, _)) = listener.accept().await {
                counter.fetch_add(1, Ordering::SeqCst);
                read_request(&mut socket).await;
                let _ = socket
                    .write_all(b"HTTP/1.1 503 Service Unavailable\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                    .await;
            }
        });

        let server = format!("http://{addr}");
        let mut token = fake_jwt_with_exp(jiff::Timestamp::now().as_second() - 60);
        let mut refresh_token = "some-refresh-token".to_string();
        for _ in 0..5 {
            assert_eq!(maybe_refresh_token(&mut token, &mut refresh_token, "someone", &server).await, RefreshOutcome::TransientError);
        }
        assert_eq!(hits.load(Ordering::SeqCst), 1);
    }

    // A proxy or overloaded server answering with its own error says nothing about
    // whether the refresh token is still good - deleting the saved login over a 502
    // would log the user out for a hiccup that clears itself.
    #[tokio::test]
    async fn maybe_refresh_token_treats_server_side_errors_as_transient() {
        assert_eq!(outcome_for_status("502 Bad Gateway").await, RefreshOutcome::TransientError);
        assert_eq!(outcome_for_status("503 Service Unavailable").await, RefreshOutcome::TransientError);
        assert_eq!(outcome_for_status("429 Too Many Requests").await, RefreshOutcome::TransientError);
        assert_eq!(outcome_for_status("404 Not Found").await, RefreshOutcome::TransientError);
    }
}
