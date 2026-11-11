use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, Paragraph};
use ratatui::Frame;

use crate::app::App;
use crate::types::{Action, Modal};

impl App {
    pub(crate) fn draw_modal(&mut self, frame: &mut Frame<'_>) {
        let Some(modal) = self.modal.clone() else {
            return;
        };
        let area = frame.area();
        let width = area.width.saturating_sub(10).clamp(36, 64);
        let height = 7;
        let rect = Rect::new(
            area.x + (area.width.saturating_sub(width)) / 2,
            area.y + (area.height.saturating_sub(height)) / 2,
            width,
            height,
        );
        frame.render_widget(Clear, rect);

        let border_color = match modal {
            Modal::ConfirmReset { .. } => Color::Red,
            _ => Color::Cyan,
        };

        let block = Block::default()
            .borders(Borders::ALL)
            .title(format!(" {} ", modal.title()))
            .style(Style::default().bg(Color::Black).fg(border_color));
        let inner = block.inner(rect);
        frame.render_widget(block, rect);

        let lines = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(1),
                Constraint::Length(1),
                Constraint::Min(1),
            ])
            .split(inner);

        frame.render_widget(
            Paragraph::new(modal.hint()).style(Style::default().fg(Color::White)),
            lines[0],
        );

        if !matches!(modal, Modal::ConfirmReset { .. }) {
            frame.render_widget(
                Paragraph::new(Line::from(vec![
                    Span::styled("> ", Style::default().fg(Color::Cyan)),
                    Span::raw(modal.value().to_string()),
                    Span::styled("_", Style::default().fg(Color::Cyan)),
                ]))
                .style(Style::default().fg(Color::White)),
                lines[1],
            );
        }

        let buttons = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
            .split(lines[2]);

        self.draw_button(
            frame,
            buttons[0],
            "Cancelar (Esc)",
            Action::ModalCancel,
            true,
        );
        self.draw_button(
            frame,
            buttons[1],
            "Confirmar (Enter)",
            Action::ModalSubmit,
            true,
        );
    }
}

