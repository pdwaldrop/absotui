use crate::utils::http_client::api_client;
use reqwest::header::AUTHORIZATION;
use reqwest::{Response, StatusCode};
use serde_json::json;
use std::fmt;
use std::time::Duration;

// Short: playback goes on meanwhile, and what couldn't be sent is sent again.
pub const SEND_TIMEOUT: Duration = Duration::from_secs(8);

#[derive(Debug)]
pub enum SendError {
    /// The server doesn't know the session (any more), or the item.
    NotFound,
    Other(String),
}

impl fmt::Display for SendError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::NotFound => f.write_str("not found on the server"),
            Self::Other(e) => f.write_str(e),
        }
    }
}

pub async fn check(response: reqwest::Result<Response>) -> Result<(), SendError> {
    let response = response.map_err(|e| SendError::Other(e.to_string()))?;
    let status = response.status();
    // Read out so the connection can be reused.
    let _ = response.bytes().await;
    match status {
        StatusCode::NOT_FOUND => Err(SendError::NotFound),
        status if status.is_success() => Ok(()),
        status => Err(SendError::Other(format!("HTTP {status}"))),
    }
}

// Numbers, not strings: the server stores whatever type it receives, and a string
// `currentTime` came back from progress lookups as a string the app then couldn't parse.
pub fn sync_body(position: u32, time_listened: u32) -> serde_json::Value {
    json!({
        "currentTime": position,
        "timeListened": time_listened,
    })
}

/// Sends the position of an open listening session.
/// <https://api.audiobookshelf.org/#sync-an-open-session>
pub async fn sync_session(token: &str, session_id: &str, position: u32, time_listened: u32, server_address: &str) -> Result<(), SendError> {
    check(api_client()
        .post(format!("{server_address}/api/session/{session_id}/sync"))
        .header(AUTHORIZATION, format!("Bearer {token}"))
        .timeout(SEND_TIMEOUT)
        .json(&sync_body(position, time_listened))
        .send()
        .await).await
}

#[cfg(test)]
mod tests {
    use super::sync_body;

    #[test]
    fn sync_body_sends_numbers_not_strings() {
        let body = sync_body(623, 10);
        assert_eq!(body["currentTime"], serde_json::json!(623));
        assert!(body["currentTime"].is_u64());
        assert!(body["timeListened"].is_u64());
    }
}
