use crate::api::library_items::play_lib_item_or_pod::post_start_playback_session_book;
use crate::db::crud::{get_download, update_is_loop_break};
use crate::logic::playback::progress::{send_all_saved, Connection};
use crate::logic::playback::run::{offline_start, play, PlaybackItem, Start};
use crate::player::backend::Player;
use crate::utils::pop_up_message::{pop_message, PLAYBACK_START_FAILED};
use log::{error, info};

/// Starts playback of a book. Falls back to the downloaded copy, if any, when the server can't be reached.
pub async fn handle_l_book(
    token: Option<&String>,
    refresh_token: Option<&String>,
    ids_library_items: Vec<String>,
    selected: Option<usize>,
    player: Player,
    server_address: String,
    username: String,
) {
    if let (Some(id), Some(token)) = (selected.and_then(|i| ids_library_items.get(i)), token) {
        let mut connection = Connection {
            token: token.clone(),
            refresh_token: refresh_token.cloned().unwrap_or_default(),
            server_address,
            username: username.clone(),
        };
        play_book(id, player, &mut connection).await;
    }
    // Gives the playback slot back, also when there was nothing to play: every later play waits on it.
    let _ = update_is_loop_break("1", &username);
}

async fn play_book(id: &str, player: Player, connection: &mut Connection) {
    send_all_saved(&connection.token, &connection.username, &connection.server_address).await;
    let downloaded = get_download(&connection.username, id);
    let label = player.media_player_label().await;
    match (post_start_playback_session_book(&label, Some(&connection.token), id, connection.server_address.clone()).await, downloaded) {
        (Ok(info), downloaded) => {
            let position = info[0].parse::<f64>().unwrap_or(0.0);
            let item = PlaybackItem::online_book(id, &info, downloaded.as_ref());
            let start = Start { position: position.round() as u32, session_id: Some(info[3].clone()), server_position: Some(position) };
            play(&item, start, player, connection).await;
        }
        (Err(e), Some(downloaded)) => {
            info!("[handle_l_book] Couldn't start an online playback session ({e}) - playing the downloaded copy of {id}");
            let start = offline_start(&connection.username, id, "");
            play(&PlaybackItem::offline(id, "", &downloaded), start, player, connection).await;
        }
        (Err(e), None) => {
            error!("[handle_l_book] Failed to start playback session: {e}");
            pop_message(3, PLAYBACK_START_FAILED);
        }
    }
}
