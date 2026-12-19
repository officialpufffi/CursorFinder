use eframe::egui::{self, Color32, Stroke};

#[derive(Clone)]
struct Fields {
    value: [u8; 3],
    rgb: String,
    hex: String,
    error: Option<String>,
}

fn hex(color: [u8; 3]) -> String {
    format!("#{:02X}{:02X}{:02X}", color[0], color[1], color[2])
}
fn rgb(color: [u8; 3]) -> String {
    format!("{}, {}, {}", color[0], color[1], color[2])
}
fn parse_hex(text: &str) -> Option<[u8; 3]> {
    let text = text.trim().trim_start_matches('#');
    if text.len() != 6 || !text.is_ascii() {
        return None;
    }
    let value = u32::from_str_radix(text, 16).ok()?;
    Some([(value >> 16) as u8, (value >> 8) as u8, value as u8])
}
fn parse_rgb(text: &str) -> Option<[u8; 3]> {
    let values: Vec<u8> = text
        .split(',')
        .map(|value| value.trim().parse::<u8>())
        .collect::<Result<_, _>>()
        .ok()?;
    values.try_into().ok()
}

pub fn edit(ui: &mut egui::Ui, color: &mut [u8; 3]) -> egui::Response {
    let before = *color;
    let (rect, allocation) = ui.allocate_exact_size(egui::vec2(34.0, 26.0), egui::Sense::hover());
    egui::color_picker::show_color_at(
        ui.painter(),
        Color32::from_rgb(color[0], color[1], color[2]),
        rect,
    );
    let mut response = ui.interact(rect, allocation.id.with("color"), egui::Sense::click());
    let id = response.id.with("rgb-picker");
    if response.clicked() {
        ui.memory_mut(|memory| memory.toggle_popup(id));
    }
    egui::popup::popup_below_widget(
        ui,
        id,
        &response,
        egui::popup::PopupCloseBehavior::CloseOnClickOutside,
        |ui| {
            ui.set_width(390.0);
            ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
            let fields_id = id.with("fields");
            let mut fields = ui
                .ctx()
                .data(|data| data.get_temp::<Fields>(fields_id))
                .filter(|fields| fields.value == *color)
                .unwrap_or_else(|| Fields {
                    value: *color,
                    rgb: rgb(*color),
                    hex: hex(*color),
                    error: None,
                });
            ui.horizontal(|ui| {
                if icon_button(ui, false).clicked() {
                    ui.ctx().copy_text(hex(*color));
                    fields.error = None;
                }
                if icon_button(ui, true).clicked() {
                    match arboard::Clipboard::new().and_then(|mut clipboard| clipboard.get_text()) {
                        Ok(text) => {
                            if let Some(value) = parse_hex(&text).or_else(|| parse_rgb(&text)) {
                                *color = value;
                                fields.rgb = rgb(value);
                                fields.hex = hex(value);
                                fields.error = None;
                            } else {
                                fields.error = Some("Paste #RRGGBB or R, G, B (0–255).".into());
                            }
                        }
                        Err(_) => fields.error = Some("Could not read the clipboard.".into()),
                    }
                }
                ui.label(crate::i18n::t("RGB"));
                if ui
                    .add(
                        egui::TextEdit::singleline(&mut fields.rgb)
                            .desired_width(112.0)
                            .hint_text(crate::i18n::t("RGB")),
                    )
                    .on_hover_text(crate::i18n::t("RGB: R, G, B (0–255)"))
                    .changed()
                {
                    if let Some(value) = parse_rgb(&fields.rgb) {
                        *color = value;
                        fields.hex = hex(value);
                        fields.error = None;
                    }
                }
                ui.label(crate::i18n::t("HEX"));
                if ui
                    .add(
                        egui::TextEdit::singleline(&mut fields.hex)
                            .desired_width(100.0)
                            .hint_text(crate::i18n::t("HEX")),
                    )
                    .on_hover_text(crate::i18n::t("HEX: #RRGGBB"))
                    .changed()
                {
                    if let Some(value) = parse_hex(&fields.hex) {
                        *color = value;
                        fields.rgb = rgb(value);
                        fields.error = None;
                    }
                }
            });
            let (swatch, _) = ui
                .allocate_exact_size(egui::vec2(ui.available_width(), 22.0), egui::Sense::hover());
            ui.painter()
                .rect_filled(swatch, 3.0, Color32::from_rgb(color[0], color[1], color[2]));
            if plane(ui, color, id.with("hsv")) {
                fields.rgb = rgb(*color);
                fields.hex = hex(*color);
                fields.error = None;
            }
            if let Some(error) = &fields.error {
                ui.colored_label(ui.visuals().error_fg_color, crate::i18n::t(&(error)));
            }
            fields.value = *color;
            ui.ctx()
                .data_mut(|data| data.insert_temp(fields_id, fields));
        },
    );
    if before != *color {
        response.mark_changed();
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn icon_button(ui: &mut egui::Ui, paste: bool) -> egui::Response {
    let (rect, allocation) = ui.allocate_exact_size(egui::vec2(30.0, 28.0), egui::Sense::hover());
    let response = ui.interact(rect, allocation.id.with("icon"), egui::Sense::click());
    let visuals = ui.style().interact(&response);
    ui.painter().rect(
        rect,
        7.0,
        visuals.bg_fill,
        visuals.bg_stroke,
        egui::StrokeKind::Inside,
    );
    let stroke = Stroke::new(1.4_f32, visuals.fg_stroke.color);
    let center = rect.center();
    if paste {
        ui.painter().rect_stroke(
            egui::Rect::from_center_size(center + egui::vec2(0.0, 1.0), egui::vec2(13.0, 16.0)),
            2.0,
            stroke,
            egui::StrokeKind::Inside,
        );
        ui.painter().rect_filled(
            egui::Rect::from_center_size(center - egui::vec2(0.0, 7.0), egui::vec2(7.0, 4.0)),
            1.0,
            stroke.color,
        );
    } else {
        for offset in [egui::vec2(-2.0, -2.0), egui::vec2(2.0, 2.0)] {
            ui.painter().rect(
                egui::Rect::from_center_size(center + offset, egui::vec2(11.0, 14.0)),
                2.0,
                visuals.bg_fill,
                stroke,
                egui::StrokeKind::Inside,
            );
        }
    }
    if response.has_focus() {
        ui.painter()
            .rect_stroke(rect.expand(2.0), 8.0, stroke, egui::StrokeKind::Outside);
    }
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::WidgetType::Button,
            ui.is_enabled(),
            if paste { "Paste color" } else { "Copy color" },
        )
    });
    response
        .on_hover_text(crate::i18n::t(
            &(if paste {
                "Paste color"
            } else {
                "Copy color as HEX"
            }),
        ))
        .on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn plane(ui: &mut egui::Ui, color: &mut [u8; 3], id: egui::Id) -> bool {
    let mut hsv = ui
        .ctx()
        .data(|data| data.get_temp::<([u8; 3], egui::ecolor::Hsva)>(id))
        .filter(|value| value.0 == *color)
        .map(|value| value.1)
        .unwrap_or_else(|| {
            egui::ecolor::Hsva::from(Color32::from_rgb(color[0], color[1], color[2]))
        });
    let before = hsv;
    let (square, response) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), 230.0),
        egui::Sense::click_and_drag(),
    );
    if let Some(pointer) = response.interact_pointer_pos() {
        hsv.s = ((pointer.x - square.left()) / square.width()).clamp(0.0, 1.0);
        hsv.v = (1.0 - (pointer.y - square.top()) / square.height()).clamp(0.0, 1.0);
    }
    let (hue, response) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), 18.0),
        egui::Sense::click_and_drag(),
    );
    if let Some(pointer) = response.interact_pointer_pos() {
        hsv.h = ((pointer.x - hue.left()) / hue.width()).clamp(0.0, 1.0);
    }
    let mut mesh = egui::Mesh::default();
    for y in 0..=20 {
        for x in 0..=32 {
            let s = x as f32 / 32.0;
            let v = 1.0 - y as f32 / 20.0;
            mesh.colored_vertex(
                egui::pos2(
                    square.left() + s * square.width(),
                    square.top() + (1.0 - v) * square.height(),
                ),
                Color32::from(egui::ecolor::Hsva {
                    h: hsv.h,
                    s,
                    v,
                    a: 1.0,
                }),
            );
        }
    }
    for y in 0..20_u32 {
        for x in 0..32_u32 {
            let n = y * 33 + x;
            mesh.add_triangle(n, n + 1, n + 34);
            mesh.add_triangle(n, n + 34, n + 33);
        }
    }
    ui.painter().add(egui::Shape::mesh(mesh));
    for step in 0..96 {
        let rect = egui::Rect::from_min_max(
            egui::pos2(hue.left() + hue.width() * step as f32 / 96.0, hue.top()),
            egui::pos2(
                hue.left() + hue.width() * (step + 1) as f32 / 96.0,
                hue.bottom(),
            ),
        );
        ui.painter().rect_filled(
            rect,
            0.0,
            Color32::from(egui::ecolor::Hsva {
                h: step as f32 / 96.0,
                s: 1.0,
                v: 1.0,
                a: 1.0,
            }),
        );
    }
    let point = egui::pos2(
        square.left() + hsv.s * square.width(),
        square.top() + (1.0 - hsv.v) * square.height(),
    );
    ui.painter()
        .circle_stroke(point, 6.0, Stroke::new(2.0_f32, Color32::BLACK));
    ui.painter()
        .circle_stroke(point, 5.0, Stroke::new(1.0_f32, Color32::WHITE));
    let x = hue.left() + hsv.h * hue.width();
    ui.painter().line_segment(
        [egui::pos2(x, hue.top()), egui::pos2(x, hue.bottom())],
        Stroke::new(2.0_f32, Color32::WHITE),
    );
    let rgba = Color32::from(hsv).to_array();
    *color = [rgba[0], rgba[1], rgba[2]];
    ui.ctx()
        .data_mut(|data| data.insert_temp(id, (*color, hsv)));
    hsv != before
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn accepts_hex_and_rgb_and_rejects_invalid_values() {
        assert_eq!(parse_hex("#DBADFF"), Some([219, 173, 255]));
        assert_eq!(parse_rgb("219, 173, 255"), Some([219, 173, 255]));
        assert_eq!(parse_rgb("256, 0, 0"), None);
        assert_eq!(parse_rgb("1, 2"), None);
        assert_eq!(parse_hex("#GG0000"), None);
    }
}
