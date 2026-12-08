//! Separate, dockable windows: Posizione, Iterazioni, Calcolo, Colori and Animazione are
//! separate windows that can be docked to the edges or beside each other (as tabs or
//! stacked), dragged out to float anywhere, closed, and opened again from the "Visualizza"
//! menu. The fractal view stays in the middle. The layout is remembered between sessions.

use eframe::egui::{self, RichText, WidgetText};
use egui_dock::{
    DockArea, DockState, LeafTranslations, NodeIndex, Style, SurfaceIndex, TabContextMenuTranslations, TabViewer,
    Translations,
};
use serde::{Deserialize, Serialize};

use super::MandelApp;

/// One window of the layout.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Pane {
    /// The fractal itself (always shown, can't be closed or floated).
    Vista,
    Posizione,
    Iterazioni,
    Calcolo,
    Colori,
    Animazione,
}

impl Pane {
    /// The windows the person can show and hide, in menu order.
    pub const TOOLS: [Pane; 5] = [Pane::Posizione, Pane::Iterazioni, Pane::Calcolo, Pane::Colori, Pane::Animazione];

    pub fn title(self) -> &'static str {
        match self {
            Pane::Vista => "Frattale",
            Pane::Posizione => "📍 Posizione",
            Pane::Iterazioni => "🔁 Iterazioni",
            Pane::Calcolo => "⚙ Calcolo",
            Pane::Colori => "🎨 Colori",
            Pane::Animazione => "🎞 Animazione",
        }
    }

    /// Keyboard shortcut that shows or hides the window.
    pub fn shortcut(self) -> Option<egui::Key> {
        match self {
            Pane::Posizione => Some(egui::Key::F3),
            Pane::Iterazioni => Some(egui::Key::F4),
            Pane::Calcolo => Some(egui::Key::F5),
            Pane::Colori => Some(egui::Key::F6),
            Pane::Animazione => Some(egui::Key::F7),
            Pane::Vista => None,
        }
    }
}

fn italian() -> Translations {
    let mut leaf = LeafTranslations::english();
    leaf.close_button_disabled_tooltip = "Questo riquadro contiene finestre che non si possono chiudere.".into();
    leaf.close_all_button = "Chiudi la finestra".into();
    leaf.close_all_button_menu_hint = "Clic destro per chiudere questa finestra.".into();
    leaf.close_all_button_modifier_hint = "Tieni premuto Maiusc per chiudere questa finestra.".into();
    leaf.close_all_button_modifier_menu_hint =
        "Tieni premuto Maiusc o fai clic destro per chiudere questa finestra.".into();
    leaf.close_all_button_disabled_tooltip = "Questa finestra contiene riquadri che non si possono chiudere.".into();
    leaf.minimize_button = "Riduci la finestra".into();
    leaf.minimize_button_menu_hint = "Clic destro per ridurre questa finestra.".into();
    leaf.minimize_button_modifier_hint = "Tieni premuto Maiusc per ridurre questa finestra.".into();
    leaf.minimize_button_modifier_menu_hint =
        "Tieni premuto Maiusc o fai clic destro per ridurre questa finestra.".into();
    Translations {
        tab_context_menu: TabContextMenuTranslations {
            close_button: "Chiudi".into(),
            eject_button: "Stacca in una finestra separata".into(),
        },
        leaf,
    }
}

/// The starting layout: Posizione, Iterazioni and Calcolo/Colori stacked on the left, the
/// fractal in the middle, Animazione on the right.
pub fn default_layout() -> DockState<Pane> {
    let mut dock = DockState::new(vec![Pane::Vista]).with_translations(italian());
    // Each fraction is the share of the left (or top) part of the split.
    let tree = dock.main_surface_mut();
    let [vista, left] = tree.split_left(NodeIndex::root(), 0.21, vec![Pane::Posizione]);
    let [_, below] = tree.split_below(left, 0.42, vec![Pane::Iterazioni]);
    tree.split_below(below, 0.33, vec![Pane::Calcolo, Pane::Colori]);
    tree.split_right(vista, 0.76, vec![Pane::Animazione]);
    dock
}

/// The layout saved last time, if it is still usable.
pub fn restore_layout(saved: Option<&serde_json::Value>) -> DockState<Pane> {
    saved
        .and_then(|v| serde_json::from_value::<DockState<Pane>>(v.clone()).ok())
        .filter(|d| d.find_tab(&Pane::Vista).is_some_and(|(s, _, _)| s.is_main()))
        .map(|d| d.with_translations(italian()))
        .unwrap_or_else(default_layout)
}

pub fn save_layout(dock: &DockState<Pane>) -> Option<serde_json::Value> {
    serde_json::to_value(dock).ok()
}

pub fn is_open(dock: &DockState<Pane>, pane: Pane) -> bool {
    dock.find_tab(&pane).is_some()
}

/// Show or hide one window. A window shown again joins the other docked windows, or
/// floats when none is docked.
pub fn toggle(dock: &mut DockState<Pane>, pane: Pane, ctx: &egui::Context) {
    if let Some(found) = dock.find_tab(&pane) {
        dock.remove_tab(found);
        return;
    }
    let docked_neighbour = Pane::TOOLS
        .iter()
        .filter(|p| **p != pane)
        .find_map(|p| dock.find_tab(p).filter(|(s, _, _)| s.is_main()));
    match docked_neighbour {
        Some((surface, node, _)) => {
            dock.set_focused_node_and_surface((surface, node));
            dock.push_to_focused_leaf(pane);
        }
        None => {
            float(dock, pane, ctx);
        }
    }
}

fn float(dock: &mut DockState<Pane>, pane: Pane, ctx: &egui::Context) -> SurfaceIndex {
    let screen = ctx.screen_rect();
    let surface = dock.add_window(vec![pane]);
    if let Some(state) = dock.get_window_state_mut(surface) {
        let n = Pane::TOOLS.iter().position(|p| *p == pane).unwrap_or(0) as f32;
        state
            .set_position(egui::pos2(screen.min.x + 80.0 + 30.0 * n, screen.min.y + 90.0 + 30.0 * n))
            .set_size(egui::vec2(340.0, 460.0));
    }
    surface
}

/// Draws each window's contents.
struct PaneViewer<'a> {
    app: &'a mut MandelApp,
}

impl TabViewer for PaneViewer<'_> {
    type Tab = Pane;

    fn title(&mut self, pane: &mut Pane) -> WidgetText {
        RichText::new(pane.title()).into()
    }

    fn ui(&mut self, ui: &mut egui::Ui, pane: &mut Pane) {
        let app = &mut *self.app;
        match pane {
            Pane::Vista => app.viewer(ui),
            Pane::Posizione => app.position_section(ui),
            Pane::Iterazioni => app.iterations_section(ui),
            Pane::Calcolo => app.engine_section(ui),
            Pane::Colori => app.colors_section(ui),
            Pane::Animazione => app.animation_pane(ui),
        }
    }

    fn id(&mut self, pane: &mut Pane) -> egui::Id {
        egui::Id::new(("pannello", *pane))
    }

    fn closeable(&mut self, pane: &mut Pane) -> bool {
        *pane != Pane::Vista
    }

    fn allowed_in_windows(&self, pane: &mut Pane) -> bool {
        *pane != Pane::Vista
    }

    fn clear_background(&self, pane: &Pane) -> bool {
        *pane != Pane::Vista
    }

    fn scroll_bars(&self, pane: &Pane) -> [bool; 2] {
        if *pane == Pane::Vista {
            [false, false]
        } else {
            [false, true]
        }
    }
}

impl MandelApp {
    /// Draw the whole docking area (fills the space left by the menu and status bars).
    pub(super) fn dock_area(&mut self, ctx: &egui::Context) {
        let Some(mut dock) = self.dock.take() else { return };
        let mut style = Style::from_egui(ctx.style().as_ref());
        style.tab_bar.height = 26.0;
        DockArea::new(&mut dock)
            .id(egui::Id::new("disposizione"))
            .style(style)
            .show_close_buttons(true)
            .show_add_buttons(false)
            .show_leaf_close_all_buttons(false)
            .show(ctx, &mut PaneViewer { app: self });
        self.dock = Some(dock);
    }

    pub(super) fn toggle_pane(&mut self, pane: Pane, ctx: &egui::Context) {
        if let Some(dock) = self.dock.as_mut() {
            toggle(dock, pane, ctx);
        }
    }

    pub(super) fn pane_open(&self, pane: Pane) -> bool {
        self.dock.as_ref().is_some_and(|d| is_open(d, pane))
    }

    /// The "Visualizza" menu.
    pub(super) fn view_menu(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        ui.label(RichText::new("Finestre").strong());
        for pane in Pane::TOOLS {
            let mut open = self.pane_open(pane);
            let key = pane.shortcut().map(|k| format!("   {}", k.name())).unwrap_or_default();
            if ui.checkbox(&mut open, format!("{}{key}", pane.title())).changed() {
                self.toggle_pane(pane, ctx);
            }
        }
        ui.separator();
        if ui.button("Mostra tutte le finestre").clicked() {
            for pane in Pane::TOOLS {
                if !self.pane_open(pane) {
                    self.toggle_pane(pane, ctx);
                }
            }
            ui.close_menu();
        }
        if ui.button("Nascondi tutte le finestre   F2").clicked() {
            self.hide_all_panes();
            ui.close_menu();
        }
        if ui.button("Ripristina la disposizione iniziale").clicked() {
            self.dock = Some(default_layout());
            ui.close_menu();
        }
        ui.separator();
        ui.label(
            RichText::new(
                "Trascina la linguetta di una finestra per spostarla: rilasciala su un bordo o \
                 accanto a un'altra per agganciarla, o altrove per lasciarla libera.",
            )
            .small()
            .weak(),
        );
    }

    /// F2: hide every window, or bring back the ones hidden this way.
    pub(super) fn hide_all_panes(&mut self) {
        let Some(dock) = self.dock.as_mut() else { return };
        let open: Vec<Pane> = Pane::TOOLS.into_iter().filter(|p| is_open(dock, *p)).collect();
        if open.is_empty() {
            // Nothing shown: bring back the earlier layout, or the starting one.
            *dock = self.hidden_layout.take().unwrap_or_else(default_layout);
        } else {
            self.hidden_layout = Some(dock.clone());
            for pane in open {
                if let Some(found) = dock.find_tab(&pane) {
                    dock.remove_tab(found);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_layout_has_every_window() {
        let dock = default_layout();
        for pane in Pane::TOOLS.into_iter().chain([Pane::Vista]) {
            assert!(is_open(&dock, pane), "{pane:?}");
        }
    }

    #[test]
    fn toggling_hides_and_shows_again() {
        let ctx = egui::Context::default();
        let mut dock = default_layout();
        toggle(&mut dock, Pane::Colori, &ctx);
        assert!(!is_open(&dock, Pane::Colori));
        toggle(&mut dock, Pane::Colori, &ctx);
        assert!(is_open(&dock, Pane::Colori));
        // With every other tool window closed, it comes back floating.
        for p in Pane::TOOLS {
            if let Some(found) = dock.find_tab(&p) {
                dock.remove_tab(found);
            }
        }
        toggle(&mut dock, Pane::Animazione, &ctx);
        let (surface, _, _) = dock.find_tab(&Pane::Animazione).unwrap();
        assert!(!surface.is_main());
    }

    #[test]
    fn layout_survives_saving() {
        let mut dock = default_layout();
        dock.add_window(vec![Pane::Calcolo]);
        let saved = save_layout(&dock);
        let back = restore_layout(saved.as_ref());
        assert!(is_open(&back, Pane::Calcolo) && is_open(&back, Pane::Vista));
        // Something unusable falls back to the starting layout.
        let broken = serde_json::json!({"nonsense": 1});
        assert!(is_open(&restore_layout(Some(&broken)), Pane::Posizione));
    }
}
