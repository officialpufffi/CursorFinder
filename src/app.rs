use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};

use eframe::egui::{self, RichText, ViewportCommand};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use tray_icon::{
    menu::{IconMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem},
    Icon, TrayIcon, TrayIconBuilder,
};

use crate::settings::{Appearance, Settings};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    PostMessageW, SetForegroundWindow, ShowWindow, SW_RESTORE, WM_CLOSE, WM_PAINT,
};

pub struct CursorFinder {
    settings: Settings,
    error: Option<String>,
    exiting: Arc<AtomicBool>,
    window: isize,
    settings_window: crate::instance::SettingsWindow,
    settings_requested: Arc<AtomicBool>,
    startup_hide_frames: u8,
    settings_open: bool,
    installed: bool,
    program_directory: String,
    _tray: TrayIcon,
    settings_item: IconMenuItem,
    exit_item: IconMenuItem,
    version_item: MenuItem,
    language_picker: crate::i18n::Picker,
    locator: Option<crate::locator::Locator>,
    highlight_editor: crate::highlight_ui::Editor,
    update_panel: crate::update_ui::UpdatePanel,
}

impl CursorFinder {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
    ) -> Result<Self, Box<dyn std::error::Error + Send + Sync>> {
        let (settings, mut error) = match Settings::load() {
            Ok(settings) => (settings, None),
            Err(error) => (Settings::default(), Some(error)),
        };
        crate::i18n::set_language(&settings.language);
        cc.egui_ctx
            .send_viewport_cmd(ViewportCommand::Title(crate::i18n::t(
                "CursorFinder Settings",
            )));
        let menu = Menu::new();
        let settings_item = IconMenuItem::new(
            crate::i18n::t("Settings"),
            true,
            Some(menu_icon(false)?),
            None,
        );
        let exit_item =
            IconMenuItem::new(crate::i18n::t("Quit"), true, Some(menu_icon(true)?), None);
        let version_item = MenuItem::new(version_label(), false, None);
        menu.append_items(&[
            &version_item,
            &PredefinedMenuItem::separator(),
            &settings_item,
            &PredefinedMenuItem::separator(),
            &exit_item,
        ])?;

        let tray = TrayIconBuilder::new()
            .with_tooltip(format!("CursorFinder {}", version_label()))
            .with_icon(tray_icon()?)
            .with_menu(Box::new(menu))
            .build()?;

        let exiting = Arc::new(AtomicBool::new(false));
        let exit_signal = Arc::clone(&exiting);
        let context = cc.egui_ctx.clone();
        let settings_id = settings_item.id().clone();
        let exit_id = exit_item.id().clone();
        let window = match cc.window_handle()?.as_raw() {
            RawWindowHandle::Win32(handle) => handle.hwnd.get(),
            _ => return Err("A Windows settings window is required.".into()),
        };
        let settings_window = crate::instance::SettingsWindow::register(window)?;
        let settings_requested = Arc::new(AtomicBool::new(false));
        let open_signal = Arc::clone(&settings_requested);
        MenuEvent::set_event_handler(Some(Arc::new(move |event| {
            if event.id == settings_id {
                open_signal.store(true, Ordering::Release);
                context.send_viewport_cmd(ViewportCommand::Visible(true));
                context.send_viewport_cmd(ViewportCommand::Minimized(false));
                unsafe {
                    ShowWindow(window as _, SW_RESTORE);
                    SetForegroundWindow(window as _);
                }
                context.request_repaint();
            } else if event.id == exit_id {
                request_quit(&context, &exit_signal, window);
            }
        })));

        let locator = match crate::locator::Locator::start(
            settings.ctrl_highlight,
            settings.highlight.clone(),
            settings.shake.clone(),
            settings.excluded_apps.clone(),
            settings.track_apps,
            cc.egui_ctx.clone(),
            window,
        ) {
            Ok(locator) => Some(locator),
            Err(failure) => {
                error = Some(match error {
                    Some(previous) => format!("{previous}\n{failure}"),
                    None => failure,
                });
                None
            }
        };
        apply_appearance(&cc.egui_ctx, settings.appearance);

        crate::design::configure(&cc.egui_ctx);
        let installed = crate::updater::installation_dir().is_some();
        let executable = std::env::current_exe()?;
        let program_directory = executable
            .parent()
            .ok_or("Could not locate the application folder.")?
            .display()
            .to_string();
        if crate::autostart::show_settings_on_launch() {
            cc.egui_ctx
                .send_viewport_cmd(ViewportCommand::Visible(true));
            cc.egui_ctx.send_viewport_cmd(ViewportCommand::Focus);
        }

        Ok(Self {
            settings,
            error,
            exiting,
            window,
            _tray: tray,
            settings_window,
            settings_requested,
            settings_open: crate::autostart::show_settings_on_launch(),
            startup_hide_frames: if crate::autostart::show_settings_on_launch() {
                0
            } else {
                2
            },
            installed,
            program_directory,
            settings_item,
            exit_item,
            version_item,
            language_picker: crate::i18n::Picker::default(),
            locator,
            highlight_editor: crate::highlight_ui::Editor::default(),
            update_panel: crate::update_ui::UpdatePanel::default(),
        })
    }
}

impl eframe::App for CursorFinder {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.settings_window.take_quit_request() {
            if let Err(error) = self.settings.save() {
                self.error = Some(error);
                return;
            }
            request_quit(ctx, &self.exiting, self.window);
            return;
        }
        if self.exiting.load(Ordering::Acquire) {
            ctx.send_viewport_cmd(ViewportCommand::Close);
            return;
        }
        if self.settings_requested.swap(false, Ordering::AcqRel)
            | self.settings_window.take_open_request()
        {
            self.startup_hide_frames = 0;
            self.settings_open = true;
            ctx.send_viewport_cmd(ViewportCommand::Visible(true));
            ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(ViewportCommand::Focus);
            ctx.request_repaint();
        }
        if self.startup_hide_frames > 0 {
            self.startup_hide_frames -= 1;
            ctx.send_viewport_cmd(ViewportCommand::Visible(false));
            ctx.request_repaint();
        }
        if self.update_panel.quit_for_update {
            request_quit(ctx, &self.exiting, self.window);
            return;
        }
        if ctx.input(|input| input.viewport().close_requested()) {
            self.settings_open = false;
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(ViewportCommand::Visible(false));
        }
        let settings_visible = self.settings_open
            && unsafe {
                windows_sys::Win32::UI::WindowsAndMessaging::IsIconic(self.window as _) == 0
            };
        self.update_panel
            .tick(ctx, self.settings.automatic_updates, settings_visible);
        #[cfg(debug_assertions)]
        if ctx.input(|input| {
            input.viewport().fullscreen.unwrap_or(false) && input.key_pressed(egui::Key::Escape)
        }) {
            ctx.send_viewport_cmd(ViewportCommand::Fullscreen(false));
        }

        if let Some(locator) = &self.locator {
            if let Some(error) = locator.take_error() {
                self.error = Some(error);
            }
        }
        if let Some(locator) = &self.locator {
            let observed = locator.take_observed_apps();
            let mut changed = false;
            if self.settings.track_apps {
                for path in observed {
                    if !crate::exclusions::matches(&path, &self.settings.tracked_apps) {
                        self.settings.tracked_apps.push(path);
                        changed = true;
                    }
                }
            }
            if changed {
                self.error = self.settings.save().err();
            }
        }
        if !settings_visible {
            #[cfg(debug_assertions)]
            {
                crate::debug::panels(ctx);
                crate::gif_export::show(ctx, &self.settings);
            }
            return;
        }
        let previous_tracking = self.settings.track_apps;
        let previous_history = self.settings.tracked_apps.clone();
        let previous_excluded = self.settings.excluded_apps.clone();
        let previous_shake = self.settings.shake.clone();
        let previous_ctrl = self.settings.ctrl_highlight;
        let previous_highlight = self.settings.highlight.clone();
        let theme_progress = crate::design::animate_palette(ctx);
        #[cfg(debug_assertions)]
        crate::debug::apply_colors(ctx);
        let mut requested_appearance = None;
        let header_panel = egui::TopBottomPanel::top("header")
            .show_separator_line(false)
            .frame(
                egui::Frame::new()
                    .fill(ctx.style().visuals.panel_fill)
                    .inner_margin(18),
            )
            .show(ctx, |ui| {
                let (header, _) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width(), 38.0),
                    egui::Sense::hover(),
                );
                ui.painter().text(
                    header.left_center(),
                    egui::Align2::LEFT_CENTER,
                    crate::i18n::t("Settings"),
                    egui::FontId::proportional(24.0),
                    ui.visuals().text_color(),
                );
                #[cfg(debug_assertions)]
                {
                    let menu_rect = egui::Rect::from_min_size(
                        egui::pos2(header.right() - 206.0, header.center().y - 15.0),
                        egui::vec2(76.0, 30.0),
                    );
                    ui.scope_builder(
                        egui::UiBuilder::new().max_rect(menu_rect),
                        crate::debug::menu,
                    );
                }
                let language_rect = egui::Rect::from_min_size(
                    egui::pos2(header.right() - 122.0, header.center().y - 15.0),
                    egui::vec2(38.0, 30.0),
                );
                ui.scope_builder(egui::UiBuilder::new().max_rect(language_rect), |ui| {
                    if self.language_picker.show(ui, &mut self.settings.language) {
                        crate::i18n::set_language(&self.settings.language);
                        self.settings_item.set_text(crate::i18n::t("Settings"));
                        self.exit_item.set_text(crate::i18n::t("Quit"));
                        self.version_item.set_text(version_label());
                        self._tray
                            .set_tooltip(Some(format!("CursorFinder {}", version_label())))
                            .ok();
                        ctx.send_viewport_cmd(ViewportCommand::Title(crate::i18n::t(
                            "CursorFinder Settings",
                        )));
                        self.error = self.settings.save().err();
                        ctx.request_repaint();
                    }
                });
                let switch = egui::Rect::from_min_size(
                    egui::pos2(header.right() - 76.0, header.center().y - 15.0),
                    egui::vec2(76.0, 30.0),
                );
                ui.scope_builder(egui::UiBuilder::new().max_rect(switch), |ui| {
                    let mut dark = ui.visuals().dark_mode;
                    if crate::design::theme_switch(ui, &mut dark, theme_progress).changed() {
                        let appearance = if dark {
                            Appearance::Dark
                        } else {
                            Appearance::Light
                        };
                        self.settings.appearance = appearance;
                        requested_appearance = Some(appearance);
                        self.error = self.settings.save().err();
                    }
                });
            });
        let footer_panel = egui::TopBottomPanel::bottom("footer")
            .show_separator_line(false)
            .frame(
                egui::Frame::new()
                    .fill(ctx.style().visuals.panel_fill)
                    .inner_margin(egui::Margin::symmetric(18, 12)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let version = version_label();
                    crate::design::github_link(ui);
                    let edition = crate::i18n::t(if self.installed {
                        "Installed"
                    } else {
                        "Portable"
                    });
                    let license_link = ui
                        .add(
                            egui::Label::new(
                                RichText::new(format!("{version} · {edition}"))
                                    .size(12.0)
                                    .weak(),
                            )
                            .sense(egui::Sense::click()),
                        )
                        .on_hover_text(format!(
                            "{}\n{}",
                            self.program_directory,
                            crate::i18n::t("Click to view licenses")
                        ))
                        .on_hover_cursor(egui::CursorIcon::PointingHand);
                    if license_link.clicked() {
                        if let Err(error) = crate::licenses::open() {
                            self.error = Some(error);
                        }
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        match crate::design::split_close_button(ui) {
                            crate::design::CloseAction::Hide => {
                                self.settings_open = false;
                                ctx.send_viewport_cmd(ViewportCommand::Visible(false))
                            }
                            crate::design::CloseAction::Quit => {
                                request_quit(ctx, &self.exiting, self.window)
                            }
                            crate::design::CloseAction::Restart => {
                                match self
                                    .settings
                                    .save()
                                    .and_then(|_| crate::lifecycle::restart())
                                {
                                    Ok(()) => request_quit(ctx, &self.exiting, self.window),
                                    Err(error) => self.error = Some(error),
                                }
                            }
                            crate::design::CloseAction::None => {}
                        }
                    });
                });
            });

        let content_panel = egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(ctx.style().visuals.panel_fill)
                    .inner_margin(18),
            )
            .show(ctx, |ui| {
                let content_width = (ui.available_width()
                    - ui.spacing().scroll.bar_width
                    - ui.spacing().scroll.bar_inner_margin
                    - ui.spacing().scroll.bar_outer_margin)
                    .max(0.0);
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.set_width(content_width);
                        ui.label(
                            RichText::new(crate::i18n::t("Find your pointer"))
                                .size(21.0)
                                .strong(),
                        );
                        ui.weak(crate::i18n::t(
                            "Two ways to bring your cursor back into view.",
                        ));
                        ui.add_space(16.0);
                        self.highlight_editor
                            .show(ui, &mut self.settings, self.locator.as_ref());
                        ui.add_space(12.0);
                        self.update_panel.show(ui, &mut self.settings);
                        ui.add_space(12.0);
                        ui.label(
                            RichText::new(crate::i18n::t(
                                "Closing Settings keeps CursorFinder running in the tray.",
                            ))
                            .size(12.0)
                            .weak(),
                        );
                        ui.add_space(8.0);
                        if crate::design::button(ui, "Licenses")
                            .on_hover_text(crate::i18n::t("Click to view licenses"))
                            .clicked()
                        {
                            if let Err(error) = crate::licenses::open() {
                                self.error = Some(error);
                            }
                        }
                        if let Some(error) = &self.error {
                            ui.add_space(12.0);
                            ui.colored_label(ui.visuals().error_fg_color, crate::i18n::t(&(error)));
                        }
                    });
            });
        #[cfg(debug_assertions)]
        {
            crate::debug::outline(ctx, header_panel.response.rect, "Header");
            crate::debug::outline(ctx, footer_panel.response.rect, "Footer");
            crate::debug::outline(ctx, content_panel.response.rect, "Content");
            crate::debug::panels(ctx);
            crate::gif_export::show(ctx, &self.settings);
        }
        #[cfg(not(debug_assertions))]
        let _ = (header_panel, footer_panel, content_panel);
        if previous_ctrl != self.settings.ctrl_highlight
            || previous_highlight != self.settings.highlight
            || previous_shake != self.settings.shake
            || previous_excluded != self.settings.excluded_apps
            || previous_tracking != self.settings.track_apps
            || previous_history != self.settings.tracked_apps
        {
            if let Some(locator) = &self.locator {
                locator.configure(
                    self.settings.ctrl_highlight,
                    self.settings.highlight.clone(),
                    self.settings.shake.clone(),
                    self.settings.excluded_apps.clone(),
                    self.settings.track_apps,
                );
            }
            self.error = self.settings.save().err();
        }
        if let Some(appearance) = requested_appearance {
            apply_appearance(ctx, appearance);
            ctx.request_repaint();
        }
    }
}
impl Drop for CursorFinder {
    fn drop(&mut self) {
        MenuEvent::set_event_handler(None);
    }
}

fn apply_appearance(ctx: &egui::Context, appearance: Appearance) {
    ctx.set_theme(match appearance {
        Appearance::System => egui::ThemePreference::System,
        Appearance::Light => egui::ThemePreference::Light,
        Appearance::Dark => egui::ThemePreference::Dark,
    });
}

fn tray_icon() -> Result<Icon, Box<dyn std::error::Error + Send + Sync>> {
    let image = image::load_from_memory_with_format(
        include_bytes!("../assets/icons/app-32.png"),
        image::ImageFormat::Png,
    )?
    .into_rgba8();
    let (width, height) = image.dimensions();
    Ok(Icon::from_rgba(image.into_raw(), width, height)?)
}

fn menu_icon(
    quit: bool,
) -> Result<tray_icon::menu::Icon, Box<dyn std::error::Error + Send + Sync>> {
    let size = 20_u32;
    let mut rgba = vec![0_u8; (size * size * 4) as usize];
    for y in 0..size {
        for x in 0..size {
            let dx = x as f32 - 9.5;
            let dy = y as f32 - 9.5;
            let radius = dx.hypot(dy);
            let painted = if quit {
                ((5.5..7.5).contains(&radius) && !(dy < -2.0 && dx.abs() < 3.5))
                    || (dx.abs() < 1.0 && (-8.0..0.0).contains(&dy))
            } else {
                let angle = dy.atan2(dx);
                let outer = if (angle * 8.0).cos() > 0.0 { 8.0 } else { 6.5 };
                (3.0..outer).contains(&radius)
            };
            if painted {
                let offset = ((y * size + x) * 4) as usize;
                let color = if quit {
                    [210, 87, 100, 255]
                } else {
                    [44, 137, 235, 255]
                };
                rgba[offset..offset + 4].copy_from_slice(&color);
            }
        }
    }
    Ok(tray_icon::menu::Icon::from_rgba(rgba, size, size)?)
}

fn version_label() -> String {
    #[cfg(debug_assertions)]
    {
        crate::i18n::t(&format!(
            "v{} dev build #{}",
            env!("CARGO_PKG_VERSION"),
            env!("CURSORFINDER_DEV_BUILD")
        ))
    }
    #[cfg(not(debug_assertions))]
    {
        format!("v{}", env!("CARGO_PKG_VERSION"))
    }
}

fn request_quit(ctx: &egui::Context, exiting: &AtomicBool, window: isize) {
    exiting.store(true, Ordering::Release);
    ctx.send_viewport_cmd(ViewportCommand::Close);
    ctx.request_repaint();
    unsafe {
        PostMessageW(window as _, WM_CLOSE, 0, 0);
        PostMessageW(window as _, WM_PAINT, 0, 0);
    }
}
