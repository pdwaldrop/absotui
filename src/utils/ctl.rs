use clap::{Arg, ArgMatches, Command};
use serde_json::{json, Value};
use crate::player::control::{configured_player, default_username, execute, now_playing, NowPlaying, PlaybackCommand};
use crate::player::integrated::player_info::{format_time, strip_control_chars};

pub fn command() -> Command {
    Command::new("ctl")
        .about("Control playback in a running Absotui (for keybinds, scripts and status bars)")
        .subcommand_required(true)
        .subcommand(Command::new("play-pause").about("Pause or resume"))
        .subcommand(Command::new("play").about("Resume"))
        .subcommand(Command::new("pause").about("Pause"))
        .subcommand(Command::new("stop").about("Stop playback (Absotui keeps running)"))
        .subcommand(Command::new("next-chapter").about("Jump to the next chapter"))
        .subcommand(Command::new("prev-chapter").visible_alias("previous-chapter").about("Jump to the previous chapter, or the start of the first"))
        .subcommand(
            Command::new("seek")
                .about("Jump by a number of seconds: seek 30 or seek -10")
                .arg(Arg::new("seconds").required(true).allow_negative_numbers(true).value_parser(clap::value_parser!(i32))),
        )
        .subcommand(Command::new("volume-up").about("Raise the volume"))
        .subcommand(Command::new("volume-down").about("Lower the volume"))
        .subcommand(Command::new("speed-up").about("Play faster"))
        .subcommand(Command::new("speed-down").about("Play slower"))
        .subcommand(
            Command::new("status")
                .about("Print what is playing")
                .arg(
                    Arg::new("format")
                        .long("format")
                        .value_parser(["text", "json", "waybar"])
                        .default_value("text"),
                ),
        )
}

pub fn run(matches: &ArgMatches) -> ! {
    // Checked first: without a config there is no database to read either.
    let Some(player) = configured_player() else {
        eprintln!("Couldn't read Absotui's config.toml. Run absotui first.");
        std::process::exit(1);
    };
    let Some(username) = default_username() else {
        eprintln!("Absotui isn't signed in yet. Run absotui first.");
        std::process::exit(1);
    };

    // After a crash the database still says something is playing; with no Absotui running, nothing is.
    let now = if crate::utils::instance_lock::any_running() { now_playing(&username) } else { None };

    let (name, sub) = matches.subcommand().expect("subcommand_required");
    if name == "status" {
        let format = sub.get_one::<String>("format").map_or("text", String::as_str);
        println!("{}", status(now.as_ref(), format));
        std::process::exit(0);
    }

    let command = match name {
        "play-pause" => PlaybackCommand::TogglePause,
        "play" => PlaybackCommand::Play,
        "pause" => PlaybackCommand::Pause,
        "stop" => PlaybackCommand::Stop,
        "next-chapter" => PlaybackCommand::NextChapter,
        "prev-chapter" => PlaybackCommand::PreviousChapter,
        "seek" => PlaybackCommand::Seek(*sub.get_one::<i32>("seconds").expect("required")),
        "volume-up" => PlaybackCommand::VolumeUp,
        "volume-down" => PlaybackCommand::VolumeDown,
        "speed-up" => PlaybackCommand::SpeedUp,
        "speed-down" => PlaybackCommand::SpeedDown,
        _ => unreachable!("every subcommand is matched"),
    };

    if now.is_none() {
        eprintln!("Nothing is playing.");
        std::process::exit(1);
    }
    if let Err(e) = execute(command, &player, &username) {
        eprintln!("Couldn't reach the player: {e}");
        std::process::exit(1);
    }
    std::process::exit(0);
}

fn heading(now: &NowPlaying) -> String {
    let by = now.show.as_deref().unwrap_or(&now.author);
    if by.is_empty() { now.title.clone() } else { format!("{} - {by}", now.title) }
}

// The part shown as progress: the chapter when there is one, like the player bar.
fn progress(now: &NowPlaying) -> (u32, u32) {
    now.chapter.as_ref().map_or((now.position, now.duration), |c| (c.position, c.duration))
}

fn status(now: Option<&NowPlaying>, format: &str) -> String {
    match format {
        "json" => json_status(now).to_string(),
        "waybar" => waybar_status(now).to_string(),
        _ => text_status(now),
    }
}

fn text_status(now: Option<&NowPlaying>) -> String {
    let Some(now) = now else { return "Nothing is playing.".to_string() };
    let (position, duration) = progress(now);
    let mut line = format!("{} [{} / {}]", heading(now), format_time(position), format_time(duration));
    if let Some(chapter) = &now.chapter {
        line.push_str(&format!(" {}", chapter.title));
    }
    if now.is_paused {
        line.push_str(" (paused)");
    }
    strip_control_chars(&line)
}

fn json_status(now: Option<&NowPlaying>) -> Value {
    let Some(now) = now else { return json!({ "playing": false }) };
    json!({
        "playing": true,
        "paused": now.is_paused,
        "title": now.title,
        "author": now.author,
        "podcast": now.show,
        "chapter": now.chapter.as_ref().map(|c| json!({ "title": c.title, "position": c.position, "duration": c.duration })),
        "position": now.position,
        "duration": now.duration,
        "speed": format!("{:.1}", now.speed).parse::<f64>().unwrap_or(1.0),
        "volume": now.volume,
    })
}

// Waybar reads `text` and `tooltip` as Pango markup.
fn escape_markup(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

// An empty `text` makes Waybar hide the module.
fn waybar_status(now: Option<&NowPlaying>) -> Value {
    let Some(now) = now else { return json!({ "text": "", "tooltip": "", "class": "stopped", "alt": "stopped" }) };
    let (position, duration) = progress(now);
    let state = if now.is_paused { "paused" } else { "playing" };
    let mut tooltip = vec![now.title.clone()];
    tooltip.extend(now.show.iter().cloned());
    if !now.author.is_empty() && now.show.is_none() {
        tooltip.push(now.author.clone());
    }
    if let Some(chapter) = &now.chapter {
        tooltip.push(chapter.title.clone());
    }
    tooltip.push(format!("{} / {} at {:.1}x", format_time(position), format_time(duration), now.speed));
    let percentage = if duration > 0 { (u64::from(position) * 100 / u64::from(duration)).min(100) } else { 0 };
    json!({
        "text": escape_markup(&heading(now)),
        "tooltip": escape_markup(&tooltip.join("\n")),
        "class": state,
        "alt": state,
        "percentage": percentage,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::control::ChapterProgress;

    fn book() -> NowPlaying {
        NowPlaying {
            title: "Moby Dick".into(),
            author: "Herman Melville".into(),
            show: None,
            is_paused: false,
            position: 4000,
            duration: 80000,
            chapter: Some(ChapterProgress { title: "Loomings".into(), position: 65, duration: 600 }),
            has_next_chapter: true,
            has_previous_chapter: true,
            speed: 1.2,
            volume: 100,
            id_item: "li_1".into(),
            id_episode: String::new(),
        }
    }

    #[test]
    fn text_status_follows_the_player_bar() {
        assert_eq!(text_status(Some(&book())), "Moby Dick - Herman Melville [1:05 / 10:00] Loomings");
        let paused = NowPlaying { is_paused: true, chapter: None, ..book() };
        assert_eq!(text_status(Some(&paused)), "Moby Dick - Herman Melville [1:06:40 / 22:13:20] (paused)");
        assert_eq!(text_status(None), "Nothing is playing.");
        let hostile = NowPlaying { title: "Bad\x1b]0;x\x07 Title".into(), chapter: None, ..book() };
        assert!(!text_status(Some(&hostile)).chars().any(char::is_control));
    }

    #[test]
    fn waybar_status_hides_when_idle_and_escapes_markup() {
        assert_eq!(waybar_status(None)["text"], "");
        let episode = NowPlaying { title: "Q&A <live>".into(), show: Some("Tom & Jerry".into()), chapter: None, ..book() };
        let out = waybar_status(Some(&episode));
        assert_eq!(out["text"], "Q&amp;A &lt;live&gt; - Tom &amp; Jerry");
        assert_eq!(out["class"], "playing");
        assert_eq!(out["percentage"], 5);
        assert!(out["tooltip"].as_str().unwrap().ends_with("1:06:40 / 22:13:20 at 1.2x"));
    }

    #[test]
    fn json_status_reports_nothing_playing() {
        assert_eq!(json_status(None), json!({ "playing": false }));
        let out = json_status(Some(&book()));
        assert_eq!(out["chapter"]["title"], "Loomings");
        assert_eq!(out["speed"], 1.2);
    }

    #[test]
    fn seek_accepts_negative_and_signed_amounts() {
        for (arg, expected) in [("-10", -10), ("+30", 30), ("15", 15)] {
            let matches = command().try_get_matches_from(["ctl", "seek", arg]).unwrap();
            let (_, sub) = matches.subcommand().unwrap();
            assert_eq!(*sub.get_one::<i32>("seconds").unwrap(), expected);
        }
    }
}
