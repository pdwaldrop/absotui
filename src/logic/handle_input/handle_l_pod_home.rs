use crate::api::libraries::get_library_perso_view_pod::get_new_and_unfinished_pod;
use crate::api::utils::collect_personalized_view_pod::{collect_ids_pod_cnt_list, collect_ids_ep_pod_cnt_list, collect_published_at_pod_cnt_list};
use crate::db::crud::update_is_loop_break;
use crate::logic::handle_input::handle_l_pod::play_episode;
use crate::logic::playback::progress::Connection;
use crate::player::backend::Player;
use log::info;

/// Starts playback of a podcast episode from `AppView::Home`'s Continue Listening list.
pub async fn handle_l_pod_home(
    token: Option<&String>,
    refresh_token: Option<&String>,
    ids_library_items: &[String],
    selected: Option<usize>,
    player: Player,
    id_pod: Vec<String>,
    server_address: String,
    username: String,
    id_selected_lib: String,
    newest_first: bool,
    initial_published_at: Option<i64>,
) {
    if let (Some(token), Some(mut id), Some(mut id_pod_ep)) = (
        token,
        selected.and_then(|i| ids_library_items.get(i)).cloned(),
        selected.and_then(|i| id_pod.get(i)).cloned(),
    ) {
        let mut connection = Connection {
            token: token.clone(),
            refresh_token: refresh_token.cloned().unwrap_or_default(),
            server_address,
            username: username.clone(),
        };
        // The playing episode's own published_at, so autoplay finds what's next to it in the live queue.
        let mut current_published_at = initial_published_at;

        while play_episode(&id, &id_pod_ep, &player, &mut connection).await {
            let next = next_autoplay_episode(&connection.token, &connection.server_address, &id_selected_lib, newest_first, current_published_at, &id_pod_ep).await;
            let Some((next_id, next_id_pod, next_published_at)) = next else { break };
            info!("[handle_l_pod_home] Autoplay is on, advancing to next episode");
            id = next_id;
            id_pod_ep = next_id_pod;
            current_published_at = Some(next_published_at);
        }
    }
    // Gives the playback slot back, also when there was nothing to play: every later play waits on it.
    let _ = update_is_loop_break("1", &username);
}

/// Fetches the live New & Unfinished queue and returns the episode after the finished one in the list's
/// sort order (by `current_published_at`; the front if unknown), or None at the end. The finished episode
/// is excluded, since its isFinished may not have reached the server yet.
async fn next_autoplay_episode(token: &str, server_address: &str, id_selected_lib: &str, newest_first: bool, current_published_at: Option<i64>, current_id_pod: &str) -> Option<(String, String, i64)> {
    let roots = get_new_and_unfinished_pod(token, server_address.to_string(), &id_selected_lib.to_string()).await.ok()?;
    let ids = collect_ids_pod_cnt_list(&roots).await;
    let ids_ep = collect_ids_ep_pod_cnt_list(&roots).await;
    let published_at = collect_published_at_pod_cnt_list(&roots).await;

    let mut order: Vec<usize> = (0..published_at.len()).collect();
    if newest_first {
        order.sort_by_key(|&i| std::cmp::Reverse(published_at[i]));
    } else {
        order.sort_by_key(|&i| published_at[i]);
    }
    order.retain(|&i| ids_ep.get(i).map(String::as_str) != Some(current_id_pod));

    let chosen = match current_published_at {
        Some(cur) => order.iter().copied().find(|&i| {
            if newest_first { published_at[i] <= cur } else { published_at[i] >= cur }
        }),
        None => order.first().copied(),
    }?;

    Some((ids.get(chosen)?.clone(), ids_ep.get(chosen)?.clone(), published_at[chosen]))
}
