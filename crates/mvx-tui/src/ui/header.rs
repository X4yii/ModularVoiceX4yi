use ratatui::layout::{Alignment, Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph};
use ratatui::Frame;

use crate::app::App;
use crate::types::{Action, SliderKind, Tab};

impl App {
    pub(crate) fn draw_header(&mut self, frame: &mut Frame<'_>, area: Rect) {
        let block = Block::default()
            .borders(Borders::BOTTOM)
            .style(Style::default().bg(Color::Rgb(14, 16, 20)));
        let inner = block.inner(area);
        frame.render_widget(block, area);

        let rows = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Length(1), Constraint::Length(2)])
            .split(inner);

        // Fila 0: Identidad y Telemetria
        let running_text = if self.state.running {
            "[ACTIVO]"
        } else {
            "[DETENIDO]"
        };
        let running_color = if self.state.running {
            Color::Green
        } else {
            Color::Red
        };

        let row0 = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([
                Constraint::Percentage(35),
                Constraint::Percentage(30),
                Constraint::Percentage(35),
            ])
            .split(rows[0]);

        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(
                    " MVX 1.0 ",
                    Style::default()
                        .fg(Color::Black)
                        .bg(Color::Cyan)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::raw(" ModularVoiceX4yi "),
                Span::styled(
                    running_text,
                    Style::default()
                        .fg(running_color)
                        .add_modifier(Modifier::BOLD),
                ),
            ])),
            row0[0],
        );

        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::raw("Latencia: "),
                Span::styled(
                    format!("{:.1}ms", self.state.total_latency_ms),
                    Style::default()
                        .fg(Color::Yellow)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::raw(" (DSP: "),
                Span::styled(
                    format!("{:.1}ms", self.state.dsp_latency_ms),
                    Style::default().fg(Color::DarkGray),
                ),
                Span::raw(")"),
            ]))
            .alignment(Alignment::Center),
            row0[1],
        );

        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::raw("Activo: "),
                Span::styled(
                    &self.state.active_preset_name,
                    Style::default()
                        .fg(Color::Cyan)
                        .add_modifier(Modifier::BOLD),
                ),
            ]))
            .alignment(Alignment::Right),
            row0[2],
        );

        // Fila 1: Boton directo Monitor + Sliders + Mute/Bypass
        let row1_cols = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([
                Constraint::Percentage(24), // Monitor
                Constraint::Percentage(22), // Retorno
                Constraint::Percentage(16), // Mute
                Constraint::Percentage(16), // Bypass
                Constraint::Percentage(22), // Master
            ])
            .split(rows[1]);

        let (mon_text, mon_style) = if self.state.monitor_enabled {
            (
                "[MONITOR: ON (s)]",
                Style::default()
                    .fg(Color::Black)
                    .bg(Color::Green)
                    .add_modifier(Modifier::BOLD),
            )
        } else {
            ("[MONITOR: OFF (s)]", Style::default().fg(Color::Gray))
        };
        frame.render_widget(
            Paragraph::new(Line::from(Span::styled(mon_text, mon_style)))
                .alignment(Alignment::Center),
            row1_cols[0],
        );
        self.register(row1_cols[0], Action::ToggleMonitor);

        self.draw_slider(
            frame,
            row1_cols[1],
            "Retorno",
            self.state.monitor_gain_db,
            -24.0,
            12.0,
            "dB",
            SliderKind::MonitorGain,
        );

        let (mute_text, mute_style) = if self.state.muted {
            (
                "[MUTE: ON (m)]",
                Style::default()
                    .fg(Color::Black)
                    .bg(Color::Red)
                    .add_modifier(Modifier::BOLD),
            )
        } else {
            ("[MUTE (m)]", Style::default().fg(Color::White))
        };
        frame.render_widget(
            Paragraph::new(Line::from(Span::styled(mute_text, mute_style)))
                .alignment(Alignment::Center),
            row1_cols[2],
        );
        self.register(row1_cols[2], Action::ToggleMute);

        let (bypass_text, bypass_style) = if self.state.bypass {
            (
                "[BYPASS: ON (b)]",
                Style::default()
                    .fg(Color::Black)
                    .bg(Color::Yellow)
                    .add_modifier(Modifier::BOLD),
            )
        } else {
            ("[BYPASS (b)]", Style::default().fg(Color::White))
        };
        frame.render_widget(
            Paragraph::new(Line::from(Span::styled(bypass_text, bypass_style)))
                .alignment(Alignment::Center),
            row1_cols[3],
        );
        self.register(row1_cols[3], Action::ToggleBypass);

        self.draw_slider(
            frame,
            row1_cols[4],
            "Master",
            self.master_edit,
            -24.0,
            24.0,
            "dB",
            SliderKind::Master,
        );
    }

    pub(crate) fn draw_tabs_bar(&mut self, frame: &mut Frame<'_>, area: Rect) {
        let tabs = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([
                Constraint::Percentage(20),
                Constraint::Percentage(20),
                Constraint::Percentage(20),
                Constraint::Percentage(20),
                Constraint::Percentage(20),
            ])
            .split(area);

        self.draw_tab_button(frame, tabs[0], "1 PERFILES", Tab::Perfiles);
        self.draw_tab_button(frame, tabs[1], "2 FILTROS", Tab::Filtros);
        self.draw_tab_button(frame, tabs[2], "3 DISPOSITIVOS", Tab::Dispositivos);
        self.draw_tab_button(frame, tabs[3], "4 CLONACION [ALPHA]", Tab::Clonacion);
        self.draw_tab_button(frame, tabs[4], "5 AJUSTES", Tab::Ajustes);
    }

    pub(crate) fn draw_tab_button(&mut self, frame: &mut Frame<'_>, area: Rect, label: &str, tab: Tab) {
        let selected = self.tab == tab;
        let style = if selected {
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
        self.register(area, Action::Tab(tab));
    }
}

