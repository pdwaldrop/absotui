use crate::player::backend::Player;
use crate::db::crud::{get_listening_session, get_is_loop_break, save_progress, update_is_vlc_launched_first_time, SavedProgress};
use crate::api::sessions::close_open_session::close_session;
use log::info;
use crate::logic::sync_session::wait_prev_session_finished::owns_playback;
use crate::utils::exit_app::clean_exit;
use crate::utils::instance_lock;
use std::time::Duration;

/// The session a previous run left open by exiting mid-playback (crash, kill, closed terminal).
pub struct LeftoverSession {
    id_session: String,
}

/// Turns that session's position into saved progress, which `App::new` sends to the server. Only for that
/// case: after a normal stop the row stays behind already synced.
pub fn save_session_left_playing(username: &str) -> Option<LeftoverSession> {
    let session = get_listening_session().ok()??;
    let position = f64::from(session.current_time);
    if session.is_finished || session.synced_position != Some(position) {
        let _ = save_progress(username, &SavedProgress {
            id_item: session.id_item,
            id_episode: session.id_pod,
            position: session.current_time,
            duration: session.duration.parse().unwrap_or(0.0),
            is_finished: session.is_finished,
            changed_at: session.changed_at,
            synced_position: session.synced_position,
            only_if_ahead: session.only_if_ahead,
        });
        info!("[startup] The previous run exited mid-playback at {position}s");
    }
    Some(LeftoverSession { id_session: session.id_session })
}

/// Stops the orphaned player and closes the session on the server.
pub async fn close_session_left_playing(leftover: LeftoverSession, token: Option<String>, server_address: String, player: &Player) {
    let _ = player.quit_gracefully();
    if let Some(token) = token {
        let _ = close_session(&token, &leftover.id_session, None, &server_address).await;
    }
}

// Handles the `Q`/`Esc` quit key, and always exits. Playback this process owns is closed
// and synced by its own task, so this only stops the player and waits (capped at ~20s)
// for that task to finish. Another running Absotui's player and session are left alone.
pub async fn quit_app(username: String, player: Player) {
    if owns_playback() {
        let _ = player.quit();
        for attempt in 0..100 {
            if get_is_loop_break(username.as_str()) == "1" {
                break;
            }
            // A task still starting up may launch its player after the quit above.
            if attempt % 5 == 4 {
                let _ = player.quit_gracefully();
            }
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
    }

    if !instance_lock::others_running_at_exit() {
        let _ = player.quit_gracefully();
        let _ = update_is_vlc_launched_first_time("1", username.as_str());
    }
    info!("App successfully quit");
    clean_exit();
}
