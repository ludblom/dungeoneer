use ratatui::crossterm::event::{KeyCode, KeyEvent};
use ratatui::{prelude::*, widgets::*};

use crate::tabs::inventory::tab_block;

/// The answer to a "y/N" question.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Yes,
    No,
    /// Any other key: keep asking.
    Waiting,
}

/// y or Y means yes; n, N or Enter means no (the default); anything else is ignored.
pub fn answer(key: KeyEvent) -> Answer {
    match key.code {
        KeyCode::Char('y' | 'Y') => Answer::Yes,
        KeyCode::Char('n' | 'N') | KeyCode::Enter => Answer::No,
        _ => Answer::Waiting,
    }
}

/// Draws a small box with `question` in the middle of `area`.
pub fn render_confirm(title: &str, question: &str, area: Rect, buf: &mut Buffer) {
    let text_width = question.chars().count().max(title.chars().count()) as u16;
    let width = (text_width + 4).min(area.width);
    let height = 3.min(area.height);
    let popup = Rect {
        x: area.x + (area.width - width) / 2,
        y: area.y + (area.height - height) / 2,
        width,
        height,
    };
    Clear.render(popup, buf);
    Paragraph::new(question)
        .alignment(Alignment::Center)
        .block(tab_block(title))
        .render(popup, buf);
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::crossterm::event::KeyModifiers;

    fn key(code: KeyCode) -> Answer {
        answer(KeyEvent::new(code, KeyModifiers::NONE))
    }

    #[test]
    fn y_confirms_n_and_enter_cancel_and_the_rest_waits() {
        assert_eq!(key(KeyCode::Char('y')), Answer::Yes);
        assert_eq!(key(KeyCode::Char('Y')), Answer::Yes);
        assert_eq!(key(KeyCode::Char('n')), Answer::No);
        assert_eq!(key(KeyCode::Char('N')), Answer::No);
        assert_eq!(key(KeyCode::Enter), Answer::No);
        assert_eq!(key(KeyCode::Char('q')), Answer::Waiting);
        assert_eq!(key(KeyCode::Esc), Answer::Waiting);
    }
}
