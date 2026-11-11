use ratatui::layout::Rect;
use ratatui::style::{Color, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use ratatui::Frame;

use crate::app::App;
use crate::widgets::key_style;

impl App {
    pub(crate) fn draw_footer(&mut self, frame: &mut Frame<'_>, area: Rect) {
        let help = Line::from(vec![
            Span::styled(" q ", key_style()),
            Span::raw("Salir  "),
            Span::styled(" 1-5 ", key_style()),
            Span::raw("Tabs  "),
            Span::styled(" s ", key_style()),
            Span::raw("Monitor  "),
            Span::styled(" m ", key_style()),
            Span::raw("Mute  "),
            Span::styled(" b ", key_style()),
            Span::raw("Bypass  "),
            Span::styled(" l ", key_style()),
            Span::raw("Loop  "),
            Span::styled(" n ", key_style()),
            Span::raw("Nuevo  "),
            Span::styled(" +/- ", key_style()),
            Span::raw("Volumen"),
        ]);
        let status = Line::from(vec![
            Span::styled("Estado: ", Style::default().fg(Color::Gray)),
            Span::raw(&self.status),
        ]);
        frame.render_widget(Paragraph::new(vec![help, status]), area);
    }
}

