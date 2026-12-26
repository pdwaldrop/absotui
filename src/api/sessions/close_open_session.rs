use crate::api::sessions::sync_open_session::{check, sync_body, SendError, SEND_TIMEOUT};
use crate::utils::http_client::api_client;
use reqwest::header::AUTHORIZATION;
use serde_json::json;

/// Closes an open listening session, with a last position and listening time if there's something left to sync.
/// <https://api.audiobookshelf.org/#close-an-open-session>
pub async fn close_session(token: &str, session_id: &str, last_sync: Option<(u32, u32)>, server_address: &str) -> Result<(), SendError> {
    let body = last_sync.map_or_else(|| json!({}), |(position, time_listened)| sync_body(position, time_listened));
    check(api_client()
        .post(format!("{server_address}/api/session/{session_id}/close"))
        .header(AUTHORIZATION, format!("Bearer {token}"))
        .timeout(SEND_TIMEOUT)
        .json(&body)
        .send()
        .await).await
}
