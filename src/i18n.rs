use crate::locale_format::{self, Part};
use eframe::egui;
use std::{
    collections::BTreeMap,
    sync::{
        atomic::{AtomicUsize, Ordering},
        OnceLock,
    },
};

include!(concat!(env!("OUT_DIR"), "/locales.rs"));

struct Language {
    id: String,
    name: String,
    flag: Option<String>,
    messages: BTreeMap<String, String>,
}

struct Registry {
    languages: Vec<Language>,
    english: usize,
    keys: BTreeMap<String, String>,
    templates: Vec<(Vec<Part>, String)>,
}

static REGISTRY: OnceLock<Registry> = OnceLock::new();
static ACTIVE: AtomicUsize = AtomicUsize::new(usize::MAX);

fn registry() -> &'static Registry {
    REGISTRY.get_or_init(|| {
        let mut languages: Vec<_> = CATALOGS
            .iter()
            .map(|(_, json)| {
                let value: serde_json::Value =
                    serde_json::from_str(json).expect("Validated language catalog");
                Language {
                    id: value["_meta"]["locale"].as_str().unwrap().to_owned(),
                    name: value["_meta"]["name"].as_str().unwrap().to_owned(),
                    flag: value["_meta"]["flag"].as_str().map(str::to_owned),
                    messages: value
                        .as_object()
                        .unwrap()
                        .iter()
                        .filter_map(|(key, value)| {
                            value.as_str().map(|text| (key.clone(), text.to_owned()))
                        })
                        .collect(),
                }
            })
            .collect();
        languages.sort_by_key(|language| language.name.to_lowercase());
        let english = languages
            .iter()
            .position(|language| language.id == "en")
            .expect("English catalog");
        let keys = languages[english]
            .messages
            .iter()
            .map(|(key, text)| (text.clone(), key.clone()))
            .collect();
        let mut templates: Vec<_> = languages[english]
            .messages
            .iter()
            .filter_map(|(key, text)| {
                let parts = locale_format::parts(text);
                let literal_length: usize = parts
                    .iter()
                    .map(|part| match part {
                        Part::Text(text) => text.len(),
                        _ => 0,
                    })
                    .sum();
                (literal_length >= 3 && parts.iter().any(|part| matches!(part, Part::Field(_))))
                    .then(|| (parts, key.clone()))
            })
            .collect();
        templates.sort_by_key(|(parts, _)| {
            std::cmp::Reverse(
                parts
                    .iter()
                    .map(|part| match part {
                        Part::Text(text) => text.len(),
                        _ => 0,
                    })
                    .sum::<usize>(),
            )
        });
        Registry {
            languages,
            english,
            keys,
            templates,
        }
    })
}

fn windows_language() -> String {
    let mut buffer = [0_u16; 85];
    let length = unsafe {
        windows_sys::Win32::Globalization::LCIDToLocaleName(
            windows_sys::Win32::Globalization::GetUserDefaultUILanguage() as u32,
            buffer.as_mut_ptr(),
            buffer.len() as i32,
            0,
        )
    };
    if length <= 1 {
        "en".into()
    } else {
        String::from_utf16_lossy(&buffer[..length as usize - 1])
    }
}

fn resolve(preference: &str, system: &str) -> usize {
    let registry = registry();
    let requested = if preference == "system" {
        system
    } else {
        preference
    };
    registry
        .languages
        .iter()
        .position(|language| language.id.eq_ignore_ascii_case(requested))
        .or_else(|| {
            let base = requested.split(['-', '_']).next().unwrap_or(requested);
            registry
                .languages
                .iter()
                .position(|language| language.id.eq_ignore_ascii_case(base))
        })
        .unwrap_or(registry.english)
}

pub fn text_variants(text: &str) -> Vec<String> {
    let registry = registry();
    let Some(key) = registry.keys.get(text) else {
        return vec![text.to_owned()];
    };
    registry
        .languages
        .iter()
        .map(|language| {
            language
                .messages
                .get(key)
                .filter(|text| !text.is_empty())
                .cloned()
                .unwrap_or_else(|| text.to_owned())
        })
        .collect()
}

pub fn set_language(preference: &str) {
    ACTIVE.store(resolve(preference, &windows_language()), Ordering::Relaxed);
}

pub fn t(text: &str) -> String {
    let registry = registry();
    let language = registry
        .languages
        .get(ACTIVE.load(Ordering::Relaxed))
        .unwrap_or(&registry.languages[registry.english]);
    translate(registry, language, text)
}

fn translate(registry: &Registry, language: &Language, text: &str) -> String {
    if language.id == "en" {
        return text.to_owned();
    }
    if let Some(key) = registry.keys.get(text) {
        return language
            .messages
            .get(key)
            .filter(|text| !text.is_empty())
            .cloned()
            .unwrap_or_else(|| text.to_owned());
    }
    for (parts, key) in &registry.templates {
        if let Some(translation) = language.messages.get(key).filter(|text| !text.is_empty()) {
            if let Some(translated) = locale_format::translate_rendered(parts, translation, text) {
                return translated;
            }
        }
    }
    text.to_owned()
}

#[derive(Default)]
pub struct Picker {
    flags: BTreeMap<String, egui::TextureHandle>,
}

impl Picker {
    fn icon(&mut self, ui: &egui::Ui, flag: Option<&str>, rect: egui::Rect) {
        if let Some(flag) = flag {
            if !self.flags.contains_key(flag) {
                if let Some((_, bytes)) = FLAGS.iter().find(|(id, _)| *id == flag) {
                    if let Ok(image) = image::load_from_memory(bytes) {
                        let image = image.to_rgba8();
                        self.flags.insert(
                            flag.to_owned(),
                            ui.ctx().load_texture(
                                format!("flag:{flag}"),
                                egui::ColorImage::from_rgba_unmultiplied(
                                    [image.width() as usize, image.height() as usize],
                                    image.as_raw(),
                                ),
                                egui::TextureOptions::LINEAR,
                            ),
                        );
                    }
                }
            }
            if let Some(texture) = self.flags.get(flag) {
                ui.painter().image(
                    texture.id(),
                    egui::Rect::from_center_size(rect.center(), egui::vec2(20.0, 13.0)),
                    egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
                    egui::Color32::WHITE,
                );
                return;
            }
        }
        let center = rect.center();
        let stroke = egui::Stroke::new(1.0_f32, ui.visuals().text_color());
        ui.painter().circle_stroke(center, 6.0, stroke);
        ui.painter().line_segment(
            [center - egui::vec2(6.0, 0.0), center + egui::vec2(6.0, 0.0)],
            stroke,
        );
        let points = (0..=32)
            .map(|index| {
                let angle = index as f32 * std::f32::consts::TAU / 32.0;
                center + egui::vec2(angle.cos() * 3.0, angle.sin() * 6.0)
            })
            .collect();
        ui.painter().add(egui::Shape::line(points, stroke));
    }

    fn row(&mut self, ui: &mut egui::Ui, flag: Option<&str>, name: &str, selected: bool) -> bool {
        let (rect, response) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), 30.0), egui::Sense::click());
        let visuals = ui.style().interact_selectable(&response, selected);
        if selected || response.hovered() {
            ui.painter().rect_filled(rect, 5, visuals.bg_fill);
        }
        self.icon(
            ui,
            flag,
            egui::Rect::from_center_size(
                egui::pos2(rect.left() + 18.0, rect.center().y),
                egui::vec2(20.0, 16.0),
            ),
        );
        ui.painter().text(
            egui::pos2(rect.left() + 36.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            name,
            egui::TextStyle::Body.resolve(ui.style()),
            visuals.text_color(),
        );
        response.widget_info(|| {
            egui::WidgetInfo::selected(
                egui::WidgetType::SelectableLabel,
                ui.is_enabled(),
                selected,
                name,
            )
        });
        response.clicked()
    }

    pub fn show(&mut self, ui: &mut egui::Ui, preference: &mut String) -> bool {
        let before = preference.clone();
        let registry = registry();
        let selected = registry
            .languages
            .iter()
            .find(|language| language.id == *preference)
            .or_else(|| {
                (preference.as_str() != "system").then_some(&registry.languages[registry.english])
            });
        let name = selected.map_or_else(|| t("System language"), |language| language.name.clone());
        let (rect, response) = ui.allocate_exact_size(egui::vec2(38.0, 30.0), egui::Sense::click());
        let visuals = ui.style().interact(&response);
        ui.painter().rect(
            rect,
            8,
            visuals.bg_fill,
            visuals.bg_stroke,
            egui::StrokeKind::Inside,
        );
        self.icon(
            ui,
            selected.and_then(|language| language.flag.as_deref()),
            rect,
        );
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), &name)
        });
        let response = response.on_hover_text(name);
        let popup = ui.make_persistent_id("language-picker");
        if response.clicked() {
            ui.memory_mut(|memory| memory.toggle_popup(popup));
        }
        egui::popup::popup_below_widget(
            ui,
            popup,
            &response,
            egui::popup::PopupCloseBehavior::CloseOnClickOutside,
            |ui| {
                ui.set_min_width(210.0);
                if self.row(
                    ui,
                    None,
                    &t("System language"),
                    preference.as_str() == "system",
                ) {
                    *preference = "system".into();
                    ui.memory_mut(|memory| memory.close_popup());
                }
                for language in &registry.languages {
                    if self.row(
                        ui,
                        language.flag.as_deref(),
                        &language.name,
                        *preference == language.id,
                    ) {
                        *preference = language.id.clone();
                        ui.memory_mut(|memory| memory.close_popup());
                    }
                }
            },
        );
        *preference != before
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn system_language_resolves_variants_and_has_english_fallback() {
        assert_eq!(registry().languages[resolve("system", "de-DE")].id, "de");
        assert_eq!(registry().languages[resolve("system", "en-US")].id, "en");
        assert_eq!(registry().languages[resolve("system", "xx-YY")].id, "en");
        assert_eq!(registry().languages[resolve("de", "en-US")].id, "de");
    }
    #[test]
    fn missing_messages_fall_back_to_english_and_templates_translate_values() {
        let registry = registry();
        let partial = Language {
            id: "test".into(),
            name: "Test".into(),
            flag: None,
            messages: BTreeMap::new(),
        };
        assert_eq!(translate(registry, &partial, "Settings"), "Settings");
        assert_eq!(
            translate(registry, &partial, "Unknown message"),
            "Unknown message"
        );
        let german = &registry.languages[resolve("de", "en")];
        assert_eq!(translate(registry, german, "Settings"), "Einstellungen");
        assert_eq!(
            translate(registry, german, "Current version v0.5.0"),
            "Aktuelle Version v0.5.0"
        );
    }

    #[test]
    fn available_translations_preserve_placeholders() {
        let registry = registry();
        for language in &registry.languages {
            for (key, source) in &registry.languages[registry.english].messages {
                if let Some(translated) = language.messages.get(key) {
                    assert_eq!(
                        locale_format::fields(source),
                        locale_format::fields(translated),
                        "{key}"
                    );
                } else {
                    assert_eq!(translate(registry, language, source), *source);
                }
            }
        }
    }
}
