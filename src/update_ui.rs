use eframe::egui::{self, RichText};

pub struct UpdatePanel {
    automatic: bool,
    exclusions: crate::exclusions::Editor,
    startup: Option<crate::autostart::Status>,
    startup_error: Option<String>,
    startup_checked: Option<std::time::Instant>,
    #[cfg(debug_assertions)]
    changelog_open: bool,
}

impl Default for UpdatePanel {
    fn default() -> Self {
        Self {
            automatic: true,
            exclusions: crate::exclusions::Editor::default(),
            startup: None,
            startup_error: None,
            startup_checked: None,
            #[cfg(debug_assertions)]
            changelog_open: false,
        }
    }
}

impl UpdatePanel {
    pub fn show(&mut self, ui: &mut egui::Ui, settings: &mut crate::settings::Settings) {
        ui.label(RichText::new("General").size(17.0).strong());
        ui.add_space(6.0);
        if ui.available_width() >= 640.0 {
            ui.columns(2, |columns| {
                self.startup(&mut columns[0]);
                self.updates(&mut columns[1]);
            });
        } else {
            self.startup(ui);
            ui.add_space(8.0);
            self.updates(ui);
        }
        self.exclusions.show(ui, settings);
    }

    fn updates(&mut self, ui: &mut egui::Ui) {
        #[cfg(debug_assertions)]
        let available = ui
            .ctx()
            .data(|data| data.get_temp::<bool>(egui::Id::new("debug-update-available")))
            .unwrap_or(false);
        egui::Frame::new()
            .fill(ui.visuals().window_fill)
            .corner_radius(14)
            .inner_margin(14)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.set_min_height(150.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("Updates").size(16.0).strong());
                    ui.label(
                        RichText::new(format!("Current version v{}", env!("CARGO_PKG_VERSION")))
                            .weak(),
                    );
                });
                ui.add_space(6.0);
                ui.checkbox(&mut self.automatic, "Check for updates automatically");
                ui.label(
                    RichText::new("Update checks and downloads are not connected in this preview.")
                        .small()
                        .weak(),
                );
                ui.add_space(8.0);
                #[cfg(debug_assertions)]
                if available {
                    let accent = ui.visuals().hyperlink_color;
                    egui::Frame::new()
                        .fill(accent.gamma_multiply(0.10))
                        .stroke(egui::Stroke::new(1.0_f32, accent.gamma_multiply(0.4)))
                        .corner_radius(10)
                        .inner_margin(12)
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.label(
                                RichText::new("A new version is available")
                                    .strong()
                                    .color(accent),
                            );
                            ui.label(format!("CursorFinder {}", preview_version()));
                            ui.label("Keep your settings and get the latest improvements.");
                            ui.add_space(6.0);
                            if crate::design::button(ui, "View changelog").clicked() {
                                self.changelog_open = true;
                            }
                            ui.add_space(4.0);
                            ui.add_enabled(
                                false,
                                crate::design::ThemedButton::new("Download update"),
                            )
                            .on_hover_text("Preview only. No download will be started.");
                            ui.label(
                                RichText::new("Simulated release · shown by the Debug menu")
                                    .small()
                                    .weak(),
                            );
                        });
                }
                ui.add_space(6.0);
                ui.add_enabled(false, crate::design::ThemedButton::new("Check for updates"))
                    .on_hover_text("Update checking will be available in a future release.");
            });
        #[cfg(debug_assertions)]
        {
            if !available {
                self.changelog_open = false;
            }
            self.changelog(ui.ctx());
        }
    }

    fn startup(&mut self, ui: &mut egui::Ui) {
        if self
            .startup_checked
            .is_none_or(|checked| checked.elapsed() >= std::time::Duration::from_secs(1))
        {
            self.startup_checked = Some(std::time::Instant::now());
            match crate::autostart::status() {
                Ok(status) => self.startup = Some(status),
                Err(error) => {
                    self.startup = None;
                    self.startup_error = Some(format!("Could not read startup settings: {error}"));
                }
            }
        }
        egui::Frame::new()
            .fill(ui.visuals().window_fill)
            .corner_radius(14)
            .inner_margin(14)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.set_min_height(150.0);
                ui.label(RichText::new("Startup").size(16.0).strong());
                let mut enabled = self.startup.as_ref().is_some_and(|status| status.enabled);
                let changed = ui
                    .add_enabled(
                        self.startup.is_some(),
                        egui::Checkbox::new(&mut enabled, "Start with Windows"),
                    )
                    .changed();
                ui.label(
                    RichText::new("Start quietly in the system tray when you sign in.")
                        .small()
                        .weak(),
                );
                if changed {
                    self.set_startup(enabled);
                }
                if self
                    .startup
                    .as_ref()
                    .is_some_and(|status| status.different_copy)
                {
                    ui.label(
                        RichText::new("Startup currently points to another copy of CursorFinder.")
                            .small()
                            .weak(),
                    );
                    if crate::design::button(ui, "Use this copy").clicked() {
                        self.set_startup(true);
                    }
                }
                if let Some(error) = &self.startup_error {
                    ui.colored_label(ui.visuals().error_fg_color, error);
                }
            });
    }

    fn set_startup(&mut self, enabled: bool) {
        match crate::autostart::set(enabled) {
            Ok(status) => {
                self.startup = Some(status);
                self.startup_error = None;
            }
            Err(error) => {
                self.startup_error = Some(format!("Could not change startup settings: {error}"))
            }
        }
    }

    #[cfg(debug_assertions)]
    fn changelog(&mut self, ctx: &egui::Context) {
        let mut close = false;
        egui::Window::new(format!("What's new in {}", preview_version())).id(egui::Id::new("update-changelog")).open(&mut self.changelog_open).default_width(420.0).resizable(true).collapsible(false).show(ctx, |ui| {
            egui::ScrollArea::vertical().max_height(280.0).show(ui, |ui| {
                ui.label(RichText::new("Release notes").size(18.0).strong());
                ui.label(RichText::new("Sample notes for the simulated update.").small().weak());
                ui.add_space(10.0);
                ui.label(RichText::new("Improvements").strong());
                ui.label("• Smoother cursor effects.\n• Refined settings and previews.");
                ui.add_space(8.0);
                ui.label(RichText::new("Fixes").strong());
                ui.label("• Small usability and stability fixes.");
                ui.add_space(10.0);
                ui.weak("You can read the changelog before downloading. Nothing is installed from this preview.");
            });
            ui.add_space(8.0);
            ui.horizontal(|ui| ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if crate::design::button(ui, "Close").clicked() { close = true; }
            }));
        });
        if close {
            self.changelog_open = false;
        }
    }
}

#[cfg(debug_assertions)]
fn preview_version() -> String {
    let mut parts = env!("CARGO_PKG_VERSION").split('.');
    let major = parts.next().unwrap_or("0");
    let minor = parts.next().unwrap_or("0");
    let patch = parts
        .next()
        .and_then(|part| part.parse::<u32>().ok())
        .unwrap_or(0);
    format!("v{major}.{minor}.{}", patch + 1)
}
