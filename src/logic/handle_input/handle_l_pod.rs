use crate::api::library_items::play_lib_item_or_pod::post_start_playback_session_pod;
use crate::db::crud::{get_download, get_is_podcast_autoplay, update_is_loop_break};
use crate::logic::playback::progress::{send_all_saved, Connection};
use crate::logic::playback::run::{offline_start, play, Ended, PlaybackItem, Start};
use crate::player::backend::Player;
use crate::utils::pop_up_message::{pop_message, PLAYBACK_START_FAILED};
use log::{error, info};

/// Starts playback of a podcast episode from `AppView::PodcastEpisode`. `ids_library_items` are the
/// show's episodes, `id_pod` the show.
pub async fn handle_l_pod(
    token: Option<&String>,
    refresh_token: Option<&String>,
    ids_library_items: &[String],
    selected: Option<usize>,
    player: Player,
    id_pod: &str,
    server_address: String,
    username: String,
) {
    if let (Some(token), Some(first)) = (token, selected) {
        let mut connection = Connection {
            token: token.clone(),
            refresh_token: refresh_token.cloned().unwrap_or_default(),
            server_address,
            username: username.clone(),
        };
        // Podcast Autoplay goes on to the next episode in the list within this same task.
        for id_episode in ids_library_items.iter().skip(first) {
            if !play_episode(id_pod, id_episode, &player, &mut connection).await {
                break;
            }
            info!("[handle_l_pod] Autoplay is on, advancing to next episode");
        }
    }
    // Gives the playback slot back, also when there was nothing to play: every later play waits on it.
    let _ = update_is_loop_break("1", &username);
}

/// Plays one episode; `true` if Podcast Autoplay should go on to another.
pub async fn play_episode(id_podcast: &str, id_episode: &str, player: &Player, connection: &mut Connection) -> bool {
    send_all_saved(&connection.token, &connection.username, &connection.server_address).await;
    let downloaded = get_download(&connection.username, id_episode);
    let label = player.media_player_label().await;
    let ended = match (post_start_playback_session_pod(&label, Some(&connection.token), id_podcast, id_episode, connection.server_address.clone()).await, downloaded) {
        (Ok(info), downloaded) => {
            let position = info[0].parse::<f64>().unwrap_or(0.0);
            let item = PlaybackItem::online_episode(id_podcast, id_episode, &info, downloaded.as_ref());
            let start = Start { position: position.round() as u32, session_id: Some(info[3].clone()), server_position: Some(position) };
            play(&item, start, player.clone(), connection).await
        }
        (Err(e), Some(downloaded)) => {
            info!("[play_episode] Couldn't start an online playback session ({e}) - playing the downloaded copy of {id_episode}");
            let start = offline_start(&connection.username, id_podcast, id_episode);
            play(&PlaybackItem::offline(id_podcast, id_episode, &downloaded), start, player.clone(), connection).await;
            // Picking a next episode needs the server.
            return false;
        }
        (Err(e), None) => {
            error!("[play_episode] Failed to start playback session: {e}");
            pop_message(3, PLAYBACK_START_FAILED);
            return false;
        }
    };
    if ended == Ended::Stopped || get_is_podcast_autoplay(&connection.username) != "1" {
        return false;
    }
    // The finished player still holds the control port.
    let _ = player.quit();
    true
}
