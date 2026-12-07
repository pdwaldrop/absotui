use std::sync::Mutex;
use std::time::{Duration, Instant};
use ratatui::{buffer::Buffer, layout::Rect, style::Style};

// Status messages are kept here and drawn by whichever render loop is running, so background tasks never write
// to the terminal behind ratatui's back.

pub const PLAYBACK_START_FAILED: &str = "Couldn't start playback - check the server connection and try again";

const MESSAGE_LIFETIME: Duration = Duration::from_secs(5);

struct StatusMessage {
    text: String,
    lines_from_bottom: u16,
    expires_at: Option<Instant>,
}

static STATUS: Mutex<Option<StatusMessage>> = Mutex::new(None);

fn set(lines_from_bottom: u16, message: &str, expires_at: Option<Instant>) {
    if let Ok(mut status) = STATUS.lock() {
        *status = (!message.is_empty()).then(|| StatusMessage { text: message.to_string(), lines_from_bottom, expires_at });
    }
    crate::utils::wake::wake_main_loop();
}

/// Shows a message for a few seconds.
pub fn pop_message(lines_from_bottom: u16, message: &str) {
    set(lines_from_bottom, message, Some(Instant::now() + MESSAGE_LIFETIME));
}

/// Shows a message until `clear_message` (or another message) replaces it, for work still in progress.
pub fn pop_progress(lines_from_bottom: u16, message: &str) {
    set(lines_from_bottom, message, None);
}

/// Removes the message shown on that row, if any.
pub fn clear_message(lines_from_bottom: u16) {
    if let Ok(mut status) = STATUS.lock()
        && status.as_ref().is_some_and(|s| s.lines_from_bottom == lines_from_bottom) {
            *status = None;
    }
    crate::utils::wake::wake_main_loop();
}

fn current() -> Option<(u16, String)> {
    let mut status = STATUS.lock().ok()?;
    if status.as_ref().and_then(|s| s.expires_at).is_some_and(|at| Instant::now() >= at) {
        *status = None;
    }
    status.as_ref().map(|s| (s.lines_from_bottom, s.text.clone()))
}

/// Draws `text` over whole rows, starting `lines_from_bottom` rows above the bottom of `area`.
pub fn render_message_at(area: Rect, buf: &mut Buffer, lines_from_bottom: u16, text: &str) {
    if text.is_empty() {
        return;
    }
    let first_row = area.bottom().saturating_sub(lines_from_bottom).max(area.top());
    for (row, line) in (first_row..area.bottom()).zip(text.lines()) {
        let row_area = Rect { x: area.x, y: row, width: area.width, height: 1 };
        buf.set_style(row_area, Style::reset());
        for x in row_area.left()..row_area.right() {
            buf[(x, row)].set_symbol(" ");
        }
        buf.set_stringn(area.x, row, line, usize::from(area.width), Style::reset());
    }
}

/// Draws the current status message, if there is one.
pub fn render_status(area: Rect, buf: &mut Buffer) {
    if let Some((lines_from_bottom, text)) = current() {
        render_message_at(area, buf, lines_from_bottom, &text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row_text(buf: &Buffer, row: u16) -> String {
        (0..buf.area.width).map(|x| buf[(x, row)].symbol()).collect::<String>().trim_end().to_string()
    }

    #[test]
    fn messages_are_drawn_over_whole_rows_from_the_bottom() {
        let area = Rect::new(0, 0, 20, 8);
        let mut buf = Buffer::filled(area, ratatui::buffer::Cell::new("x"));
        render_message_at(area, &mut buf, 3, "Hello\nworld");
        assert_eq!(row_text(&buf, 4), "xxxxxxxxxxxxxxxxxxxx");
        assert_eq!(row_text(&buf, 5), "Hello");
        assert_eq!(row_text(&buf, 6), "world");
        assert_eq!(row_text(&buf, 7), "xxxxxxxxxxxxxxxxxxxx");
    }

    #[test]
    fn messages_never_draw_outside_the_area() {
        let area = Rect::new(0, 0, 5, 2);
        let mut buf = Buffer::empty(area);
        render_message_at(area, &mut buf, 6, "a long line\nsecond\nthird");
        assert_eq!(row_text(&buf, 0), "a lon");
        assert_eq!(row_text(&buf, 1), "secon");
    }

    #[test]
    fn status_lifecycle() {
        pop_progress(3, "Downloading...");
        assert_eq!(current(), Some((3, "Downloading...".to_string())));
        clear_message(2);
        assert!(current().is_some(), "clearing another row leaves it");
        clear_message(3);
        assert_eq!(current(), None);

        set(3, "Old", Some(Instant::now() - Duration::from_secs(1)));
        assert_eq!(current(), None, "an expired message is gone");
        pop_message(3, "");
        assert_eq!(current(), None);
    }
}
