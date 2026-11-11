use ratatui::layout::{Alignment, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Gauge, Paragraph};
use ratatui::Frame;

use crate::app::App;
use crate::types::{Action, SliderKind};

impl App {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn draw_slider(
        &mut self,
        frame: &mut Frame<'_>,
        area: Rect,
        label: &str,
        value: f32,
        min: f32,
        max: f32,
        unit: &str,
        kind: SliderKind,
    ) {
        let ratio = ((value - min) / (max - min)).clamp(0.0, 1.0) as f64;
        let formatted_label = match unit {
            "dB" | "st" => format!("{label}: {value:+.1} {unit}"),
            "Hz" | "ms" => format!("{label}: {value:.0} {unit}"),
            ":1" => format!("{label}: {value:.1}:1"),
            "" => format!("{label}: {value:.2}"),
            _ => format!("{label}: {value:.2} {unit}"),
        };
        frame.render_widget(
            Gauge::default()
                .ratio(ratio)
                .label(formatted_label)
                .gauge_style(
                    Style::default()
                        .fg(Color::Cyan)
                        .bg(Color::DarkGray)
                        .add_modifier(Modifier::BOLD),
                ),
            area,
        );
        self.register(area, Action::Slider(kind));
    }

    pub(crate) fn draw_toggle(
        &mut self,
        frame: &mut Frame<'_>,
        area: Rect,
        label: &str,
        action: Action,
        active: bool,
    ) {
        let hovered = self.hover.is_some_and(|rect| rect == area);
        let style = if hovered {
            Style::default()
                .fg(Color::Black)
                .bg(Color::Cyan)
                .add_modifier(Modifier::BOLD)
        } else if active {
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(Color::Gray)
        };
        frame.render_widget(
            Paragraph::new(Line::from(Span::styled(format!(" {label} "), style)))
                .alignment(Alignment::Center),
            area,
        );
        self.register(area, action);
    }

    pub(crate) fn draw_button(
        &mut self,
        frame: &mut Frame<'_>,
        area: Rect,
        label: &str,
        action: Action,
        enabled: bool,
    ) {
        let hovered = self.hover.is_some_and(|rect| rect == area);
        let style = if !enabled {
            Style::default().fg(Color::DarkGray)
        } else if hovered {
            Style::default()
                .fg(Color::Black)
                .bg(Color::Cyan)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(Color::Gray)
        };
        frame.render_widget(
            Paragraph::new(Line::from(Span::styled(format!(" {label} "), style)))
                .alignment(Alignment::Center),
            area,
        );
        if enabled {
            self.register(area, action);
        }
    }
}

