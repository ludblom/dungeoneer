use std::time::{Duration, Instant};

/// How long a message stays at the bottom of the screen.
pub const MESSAGE_DURATION: Duration = Duration::from_secs(3);

/// A status message that disappears after `MESSAGE_DURATION`.
#[derive(Default)]
pub struct TimedMessage {
    text: Option<String>,
    shown_at: Option<Instant>,
}

impl TimedMessage {
    pub fn show(&mut self, text: impl Into<String>) {
        self.text = Some(text.into());
        self.shown_at = Some(Instant::now());
    }

    pub fn clear(&mut self) {
        self.text = None;
        self.shown_at = None;
    }

    pub fn text(&self) -> Option<&str> {
        self.text.as_deref()
    }

    /// How long until the message should disappear, if one is shown.
    pub fn time_left(&self) -> Option<Duration> {
        self.shown_at
            .map(|shown| MESSAGE_DURATION.saturating_sub(shown.elapsed()))
    }

    pub fn clear_expired(&mut self) {
        if self.time_left() == Some(Duration::ZERO) {
            self.clear();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_message_stays_until_its_time_is_up() {
        let mut message = TimedMessage::default();
        assert_eq!(message.time_left(), None);

        message.show("Prepared Shield");
        message.clear_expired();
        assert_eq!(message.text(), Some("Prepared Shield"));
        assert!(message.time_left().unwrap() > Duration::from_secs(2));

        message.shown_at = Some(Instant::now() - MESSAGE_DURATION);
        message.clear_expired();
        assert_eq!(message.text(), None);
        assert_eq!(message.time_left(), None);
    }
}
