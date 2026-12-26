use crate::api::sessions::sync_open_session::{check, SendError, SEND_TIMEOUT};
use crate::db::crud::SavedProgress;
use crate::utils::http_client::api_client;
use reqwest::header::AUTHORIZATION;
use serde_json::json;
use std::error::Error;
use log::{info, error};

// `lastUpdate` keeps the time the listening really happened, so a position sent late doesn't
// look newer than it is to other devices.
fn progress_body(saved: &SavedProgress, is_new: bool) -> serde_json::Value {
    let mut body = json!({
        "currentTime": saved.position,
        "lastUpdate": saved.changed_at,
    });
    if saved.duration > 0.0 {
        body["progress"] = json!((f64::from(saved.position) / saved.duration).min(1.0));
        if is_new {
            body["duration"] = json!(saved.duration);
        }
    }
    if saved.is_finished {
        body["isFinished"] = json!(true);
    }
    body
}

/// Creates or updates the progress of a book or episode, outside any listening session.
/// <https://api.audiobookshelf.org/#create-update-media-progress>
pub async fn send_progress(token: &str, saved: &SavedProgress, is_new: bool, server_address: &str) -> Result<(), SendError> {
    let path = if saved.id_episode.is_empty() { saved.id_item.clone() } else { format!("{}/{}", saved.id_item, saved.id_episode) };
    check(api_client()
        .patch(format!("{server_address}/api/me/progress/{path}"))
        .header(AUTHORIZATION, format!("Bearer {token}"))
        .timeout(SEND_TIMEOUT)
        .json(&progress_body(saved, is_new))
        .send()
        .await).await
}

// for a podcast (to mark as finished)
pub async fn update_media_progress2_pod(id_library_item: &str, token: Option<&String>, current_time: Option<u32>, duration: &str, is_finished: bool, ep_id: &str, server_adress: String) -> Result<(), Box<dyn Error>> {
    let client = api_client();

    let duration_f32 = duration.parse::<f32>().unwrap();
    let current_time_f32: f32 = current_time.unwrap() as f32;
    let progress = current_time_f32 / duration_f32;

    let body = json!({
        "progress" : progress,
        "isFinished" : is_finished,
        "currentTime": current_time,
    });

    let response = client
        .patch(format!(
                "{server_adress}/api/me/progress/{id_library_item}/{ep_id}"
        ))
        .header(AUTHORIZATION, format!("Bearer {}", token.unwrap()))
        .json(&body)
        .send()
        .await?;

    let status = response.status();
    if status.is_success() {
        info!("[update_media_progress2_pod] marked {ep_id} isFinished={is_finished} - status {status}");
    } else {
        let response_text = response.text().await.unwrap_or_default();
        error!("[update_media_progress2_pod] failed to mark {ep_id} isFinished={is_finished} - status {status}, body: {response_text}");
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_record_gets_its_duration_and_only_a_finished_one_says_so() {
        let mut saved = SavedProgress {
            id_item: "b".into(), id_episode: String::new(), position: 50, duration: 100.0, is_finished: false,
            changed_at: 7, synced_position: None, only_if_ahead: false,
        };
        assert_eq!(progress_body(&saved, false), json!({"currentTime": 50, "lastUpdate": 7, "progress": 0.5}));
        assert_eq!(progress_body(&saved, true)["duration"], json!(100.0));
        saved.is_finished = true;
        assert_eq!(progress_body(&saved, false)["isFinished"], json!(true));
    }
}
