pub mod footer;
pub mod header;
pub mod modal;
pub mod tab_ajustes;
pub mod tab_clonacion;
pub mod tab_dispositivos;
pub mod tab_filtros;
pub mod tab_perfiles;
pub mod widgets;

use ratatui::{
    layout::{Constraint, Direction, Layout},
    Frame,
};

use crate::app::App;
use crate::types::Tab;

impl App {
    pub fn draw(&mut self, frame: &mut Frame<'_>) {
        self.hitboxes.clear();
        let area = frame.area();

        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(4), // Header
                Constraint::Length(1), // Tabs
                Constraint::Min(8),    // Body
                Constraint::Length(2), // Footer
            ])
            .split(area);

        self.draw_header(frame, chunks[0]);
        self.draw_tabs_bar(frame, chunks[1]);

        match self.tab {
            Tab::Perfiles => self.draw_perfiles(frame, chunks[2]),
            Tab::Filtros => self.draw_filtros(frame, chunks[2]),
            Tab::Dispositivos => self.draw_dispositivos(frame, chunks[2]),
            Tab::Clonacion => self.draw_clonacion(frame, chunks[2]),
            Tab::Ajustes => self.draw_ajustes(frame, chunks[2]),
        }

        self.draw_footer(frame, chunks[3]);

        if self.modal.is_some() {
            self.draw_modal(frame);
        }
    }
}

