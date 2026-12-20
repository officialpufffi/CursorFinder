#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
mod app;
#[cfg(windows)]
mod autostart;
#[cfg(windows)]
mod color_picker;
#[cfg(all(windows, debug_assertions))]
mod debug;
#[cfg(windows)]
mod design;
#[cfg(windows)]
mod effect_preview;
#[cfg(windows)]
mod effect_shapes;
#[cfg(windows)]
mod exclusions;
#[cfg(all(windows, debug_assertions))]
mod gif_export;
#[cfg(windows)]
mod highlight_ui;
#[cfg(windows)]
mod i18n;
#[cfg(windows)]
mod instance;
#[cfg(windows)]
mod licenses;
#[cfg(windows)]
mod lifecycle;
#[cfg(windows)]
#[allow(dead_code)]
mod locale_format;
#[cfg(windows)]
mod locator;
#[cfg(windows)]
mod settings;
#[cfg(windows)]
mod shake;
#[cfg(windows)]
mod update_ui;
#[cfg(windows)]
mod updater;

#[cfg(windows)]
const DEFAULT_WINDOW_SIZE: [f32; 2] = [900.0, 650.0];

#[cfg(windows)]
fn main() -> eframe::Result {
    let Some(_instance) = instance::Instance::acquire()
        .map_err(|error| eframe::Error::AppCreation(Box::new(error)))?
    else {
        return Ok(());
    };
    let icon = image::load_from_memory_with_format(
        include_bytes!("../assets/icons/app-256.png"),
        image::ImageFormat::Png,
    )
    .expect("The embedded application icon must be a valid PNG")
    .into_rgba8();
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title(crate::i18n::t("CursorFinder Settings"))
            .with_icon(eframe::egui::IconData {
                width: icon.width(),
                height: icon.height(),
                rgba: icon.into_raw(),
            })
            .with_inner_size(DEFAULT_WINDOW_SIZE)
            .with_min_inner_size([620.0, 500.0])
            .with_visible(crate::autostart::show_settings_on_launch()),
        ..Default::default()
    };

    eframe::run_native(
        "CursorFinder",
        options,
        Box::new(|cc| Ok(Box::new(app::CursorFinder::new(cc)?))),
    )
}

#[cfg(not(windows))]
fn main() {
    eprintln!("CursorFinder supports Windows only.");
    std::process::exit(1);
}
