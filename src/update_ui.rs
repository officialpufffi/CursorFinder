use eframe::egui::{self, RichText};

pub struct UpdatePanel {
    client: crate::updater::Client,
    pub quit_for_update: bool,
    exclusions: crate::exclusions::Editor,
    startup: Option<crate::autostart::Status>,
    startup_error: Option<String>,
    startup_checked: Option<std::time::Instant>,
    changelog_open: bool,
}

impl Default for UpdatePanel {
    fn default() -> Self {
        Self {
            client: crate::updater::Client::default(),
            quit_for_update: false,
            exclusions: crate::exclusions::Editor::default(),
            startup: None,
            startup_error: None,
            startup_checked: None,
            changelog_open: false,
        }
    }
}

impl UpdatePanel {
    pub fn tick(&mut self, ctx: &egui::Context, automatic: bool, settings_visible: bool) {
        self.client.tick(ctx, automatic, settings_visible);
    }

    pub fn show(&mut self, ui: &mut egui::Ui, settings: &mut crate::settings::Settings) {
        ui.label(RichText::new(crate::i18n::t("General")).size(17.0).strong());
        ui.add_space(6.0);
        if ui.available_width() >= 640.0 {
            let frame = egui::Frame::new()
                .fill(ui.visuals().window_fill)
                .corner_radius(14)
                .inner_margin(14);
            ui.columns(2, |columns| {
                let mut startup = frame.begin(&mut columns[0]);
                self.startup(&mut startup.content_ui);
                let mut updates = frame.begin(&mut columns[1]);
                self.updates(&mut updates.content_ui, settings);
                let height = startup
                    .content_ui
                    .min_rect()
                    .height()
                    .max(updates.content_ui.min_rect().height());
                let bottom = startup.content_ui.min_rect().top() + height;
                startup.content_ui.expand_to_include_y(bottom);
                let bottom = updates.content_ui.min_rect().top() + height;
                updates.content_ui.expand_to_include_y(bottom);
                startup.end(&mut columns[0]);
                updates.end(&mut columns[1]);
            });
        } else {
            let frame = egui::Frame::new()
                .fill(ui.visuals().window_fill)
                .corner_radius(14)
                .inner_margin(14);
            frame.show(ui, |ui| self.startup(ui));
            ui.add_space(8.0);
            frame.show(ui, |ui| self.updates(ui, settings));
        }
        self.exclusions.show(ui, settings);
    }

    fn updates(&mut self, ui: &mut egui::Ui, settings: &mut crate::settings::Settings) {
        #[cfg(debug_assertions)]
        let simulated = ui
            .ctx()
            .data(|data| data.get_temp::<bool>(egui::Id::new("debug-update-available")))
            .unwrap_or(false);
        #[cfg(not(debug_assertions))]
        let simulated = false;
        let release = self.client.release.clone();
        #[cfg(debug_assertions)]
        let release = if simulated {
            Some(crate::updater::Release {
                tag_name: preview_version(),
                body: Some(crate::i18n::t("Sample notes for the simulated update.")),
                assets: Vec::new(),
                draft: false,
                prerelease: false,
            })
        } else {
            release
        };
        ui.set_width(ui.available_width());
        ui.set_min_height(150.0);
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(crate::i18n::t("Updates")).size(16.0).strong());
            ui.weak(crate::i18n::t(&format!(
                "Current version v{}",
                env!("CARGO_PKG_VERSION")
            )));
        });
        ui.add_space(6.0);
        if ui
            .checkbox(
                &mut settings.automatic_updates,
                crate::i18n::t("Check for updates automatically"),
            )
            .changed()
        {
            if let Err(error) = settings.save() {
                self.client.error = Some(error);
            }
        }
        ui.weak(crate::i18n::t(
            "Updates are checked on GitHub. Downloads start only when you choose.",
        ));
        if let Some(release) = &release {
            ui.add_space(8.0);
            let accent = if ui.visuals().dark_mode {
                egui::Color32::from_rgb(74, 205, 132)
            } else {
                egui::Color32::from_rgb(22, 126, 67)
            };
            ui.colored_label(
                accent,
                RichText::new(crate::i18n::t("A new version is available")).strong(),
            );
            ui.label(format!("CursorFinder {}", release.tag_name));
            ui.horizontal_wrapped(|ui| {
                if crate::design::button(ui, "View changelog").clicked() {
                    self.changelog_open = true;
                }
                if simulated {
                    ui.add_enabled(
                        false,
                        crate::design::ThemedButton::new("Download update").emphasized(),
                    );
                } else if let Some(path) = self.client.ready.clone() {
                    if ui
                        .add(crate::design::ThemedButton::new("Install and restart").emphasized())
                        .clicked()
                    {
                        match settings.save().and_then(|_| crate::updater::install(&path)) {
                            Ok(()) => {
                                self.quit_for_update = true;
                                ui.ctx().request_repaint();
                            }
                            Err(error) => self.client.error = Some(error),
                        }
                    }
                } else if release.asset().is_some() {
                    if ui
                        .add_enabled(
                            !self.client.busy(),
                            crate::design::ThemedButton::new("Download update").emphasized(),
                        )
                        .clicked()
                    {
                        self.client.download(ui.ctx());
                    }
                }
            });
            if simulated {
                ui.weak(crate::i18n::t(
                    "Simulated release \u{b7} shown by the Debug menu",
                ));
            } else if release.asset().is_none() {
                ui.weak(crate::i18n::t(
                    "This release has no compatible Windows download.",
                ));
                ui.hyperlink_to(
                    crate::i18n::t("Open GitHub releases"),
                    crate::updater::RELEASES,
                );
            }
        }
        if !self.client.status.is_empty()
            && self.client.status != "A new version is available"
            && (!simulated || self.client.busy())
        {
            ui.label(crate::i18n::t(self.client.status));
        }
        if let Some(error) = &self.client.error {
            ui.colored_label(ui.visuals().error_fg_color, crate::i18n::t(error));
        }
        ui.add_space(6.0);
        if ui
            .add_enabled(
                !self.client.busy(),
                crate::design::ThemedButton::new("Check for updates"),
            )
            .clicked()
        {
            self.client.check(ui.ctx());
        }
        if let Some(rate) = &self.client.rate_limit {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs();
            let remaining = rate.reset.saturating_sub(now);
            let label = if remaining > 0 {
                let time = if remaining >= 3600 {
                    format!(
                        "{}:{:02}:{:02}",
                        remaining / 3600,
                        remaining / 60 % 60,
                        remaining % 60
                    )
                } else {
                    format!("{}:{:02}", remaining / 60, remaining % 60)
                };
                crate::i18n::t(&format!(
                    "{0}/{1} requests · reset in {2}",
                    rate.remaining, rate.limit, time
                ))
            } else {
                crate::i18n::t(&format!(
                    "{0}/{1} requests · reset due",
                    rate.remaining, rate.limit
                ))
            };
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.label(egui::RichText::new(label).size(12.0).weak());
                let (rect, response) = ui.allocate_exact_size(egui::vec2(14.0, 14.0), egui::Sense::hover());
                let color = ui.visuals().hyperlink_color;
                ui.painter().circle_stroke(rect.center(), 5.5, egui::Stroke::new(1.0_f32, color));
                ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, "i", egui::FontId::proportional(10.0), color);
                response.on_hover_text(crate::i18n::t("Remaining GitHub API requests for your public IP, shared with other unauthenticated apps. Refreshed when Settings opens and every five minutes while visible. The status request does not use the regular quota. The countdown shows when GitHub resets the hourly limit."));
            });
        }
        if self.client.rate_error {
            ui.weak(crate::i18n::t(
                "Could not refresh the GitHub request limit. Showing the last known status.",
            ));
        }
        if let Some(release) = &release {
            self.changelog(ui.ctx(), release);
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

        ui.set_width(ui.available_width());
        ui.set_min_height(150.0);
        ui.label(RichText::new(crate::i18n::t("Startup")).size(16.0).strong());
        let mut enabled = self.startup.as_ref().is_some_and(|status| status.enabled);
        let changed = ui
            .add_enabled(
                self.startup.is_some(),
                egui::Checkbox::new(&mut enabled, crate::i18n::t("Start with Windows")),
            )
            .changed();
        ui.label(
            RichText::new(crate::i18n::t(
                "Start quietly in the system tray when you sign in.",
            ))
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
                RichText::new(crate::i18n::t(
                    "Startup currently points to another copy of CursorFinder.",
                ))
                .small()
                .weak(),
            );
            if crate::design::button(ui, "Use this copy").clicked() {
                self.set_startup(true);
            }
        }
        if let Some(error) = &self.startup_error {
            ui.colored_label(ui.visuals().error_fg_color, crate::i18n::t(&(error)));
        }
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

    fn changelog(&mut self, ctx: &egui::Context, release: &crate::updater::Release) {
        let mut close = false;
        egui::Window::new(crate::i18n::t(&format!(
            "What's new in {}",
            release.tag_name
        )))
        .id(egui::Id::new("update-changelog"))
        .open(&mut self.changelog_open)
        .default_width(480.0)
        .resizable(true)
        .collapsible(false)
        .show(ctx, |ui| {
            egui::ScrollArea::vertical()
                .max_height(360.0)
                .show(ui, |ui| {
                    ui.label(
                        RichText::new(crate::i18n::t("Release notes"))
                            .size(18.0)
                            .strong(),
                    );
                    ui.add_space(8.0);
                    ui.label(
                        release
                            .body
                            .as_deref()
                            .filter(|body| !body.trim().is_empty())
                            .map(str::to_owned)
                            .unwrap_or_else(|| crate::i18n::t("No release notes were provided.")),
                    );
                });
            ui.add_space(8.0);
            if crate::design::button(ui, "Close").clicked() {
                close = true;
            }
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
