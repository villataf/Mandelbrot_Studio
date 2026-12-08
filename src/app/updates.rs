//! Asking the person whether to download a newer version.

use std::sync::{Arc, Mutex};

use eframe::egui::{self, RichText};

use super::MandelApp;
use crate::update::{self, Update};

/// What the background check found.
pub enum UpdateResult {
    /// Automatic check at start-up.
    Startup(Result<Option<Update>, String>),
    /// Asked for from the Aiuto menu: also say when there is nothing new.
    Manual(Result<Option<Update>, String>),
}

pub type UpdateSlot = Arc<Mutex<Option<UpdateResult>>>;

impl MandelApp {
    /// Look for a newer version in the background.
    pub(super) fn start_update_check(&mut self, ctx: &egui::Context, manual: bool) {
        if self.update_checking {
            return;
        }
        self.update_checking = true;
        let slot = self.update_slot.clone();
        let ctx = ctx.clone();
        update::check_in_background(move |r| {
            *slot.lock().unwrap() = Some(if manual { UpdateResult::Manual(r) } else { UpdateResult::Startup(r) });
            ctx.request_repaint();
        });
    }

    /// Take the result of the check, if it arrived.
    pub(super) fn collect_update(&mut self) {
        let Some(result) = self.update_slot.lock().unwrap().take() else { return };
        self.update_checking = false;
        match result {
            UpdateResult::Startup(Ok(Some(u))) => {
                if self.s.skip_version.as_deref() != Some(u.version.as_str()) {
                    self.update_offer = Some(u);
                }
            }
            // At start-up, no news and no connection are not worth a message.
            UpdateResult::Startup(_) => {}
            UpdateResult::Manual(Ok(Some(u))) => self.update_offer = Some(u),
            UpdateResult::Manual(Ok(None)) => {
                self.notify(format!("Hai già la versione più recente ({}).", update::current_version()), false)
            }
            UpdateResult::Manual(Err(e)) => {
                self.notify(format!("Impossibile controllare gli aggiornamenti: {e}"), true)
            }
        }
    }

    /// The "Aggiornamento disponibile" window.
    pub(super) fn update_window(&mut self, ctx: &egui::Context) {
        let Some(u) = self.update_offer.clone() else { return };
        let mut open = true;
        let mut close = false;
        egui::Window::new("Aggiornamento disponibile")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(ctx, |ui| {
                ui.set_max_width(440.0);
                ui.label(
                    RichText::new(format!("È disponibile Mandelbrot Studio {}", u.version))
                        .strong()
                        .size(16.0),
                );
                ui.label(format!("La versione in uso è la {}. Vuoi scaricare quella nuova?", update::current_version()));
                if !u.notes.trim().is_empty() {
                    ui.add_space(4.0);
                    egui::ScrollArea::vertical().max_height(160.0).show(ui, |ui| {
                        ui.label(RichText::new(u.notes.trim()).small());
                    });
                }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    let label = if u.download.is_some() { "⬇ Scarica" } else { "⬇ Vai alla pagina di download" };
                    if ui.button(RichText::new(label).strong()).clicked() {
                        let url = u.download.clone().unwrap_or_else(|| u.page.clone());
                        ctx.open_url(egui::OpenUrl::new_tab(url));
                        close = true;
                    }
                    if u.download.is_some() && ui.button("Novità").clicked() {
                        ctx.open_url(egui::OpenUrl::new_tab(u.page.clone()));
                    }
                    if ui.button("Non ora").clicked() {
                        close = true;
                    }
                    if ui.button("Salta questa versione").on_hover_text("Non chiederlo più per questa versione").clicked() {
                        self.s.skip_version = Some(u.version.clone());
                        close = true;
                    }
                });
                if u.download.is_some() {
                    ui.label(
                        RichText::new(format!(
                            "Il file per questo computer ({}) si scarica nel browser; poi chiudi il programma e sostituiscilo con quello nuovo.",
                            update::platform_target()
                        ))
                        .small()
                        .weak(),
                    );
                }
            });
        if !open || close {
            self.update_offer = None;
        }
    }
}
