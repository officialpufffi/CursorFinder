use crate::settings::{Effect, EffectStyle, Settings};
use eframe::egui::{self, Color32, Pos2};
use std::{
    collections::HashMap,
    io::Write,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        mpsc, Arc, Mutex,
    },
};

const SIZE: egui::Vec2 = egui::vec2(190.0, 110.0);

#[derive(Clone)]
struct ExportOptions {
    styles: Vec<EffectStyle>,
    names: Vec<String>,
    width: u32,
    fps: u32,
    background: Color32,
    grid: bool,
    names_visible: bool,
    pause: f32,
}

struct Exporter {
    options: ExportOptions,
    editor: crate::highlight_ui::Editor,
    selected: usize,
    started: f64,
    open: bool,
    focus: bool,
    receiver: Option<mpsc::Receiver<Result<PathBuf, String>>>,
    progress: Arc<AtomicUsize>,
    cancel: Arc<AtomicBool>,
    status: String,
}

impl Exporter {
    fn new(settings: &Settings) -> Self {
        Self {
            options: ExportOptions {
                styles: styles_from(&settings.highlight.style),
                names: Effect::ALL.iter().map(|effect| effect.label()).collect(),
                width: 760,
                fps: 25,
                background: Color32::from_rgb(14, 23, 40),
                grid: true,
                names_visible: true,
                pause: 0.4,
            },
            editor: Default::default(),
            selected: 0,
            started: 0.0,
            open: false,
            focus: false,
            receiver: None,
            progress: Default::default(),
            cancel: Default::default(),
            status: String::new(),
        }
    }
}

impl Drop for Exporter {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Release);
    }
}

fn styles_from(style: &EffectStyle) -> Vec<EffectStyle> {
    Effect::ALL
        .iter()
        .map(|effect| {
            let mut style = style.clone();
            style.effect = *effect;
            style.sanitize();
            style
        })
        .collect()
}

pub fn open(ctx: &egui::Context) {
    ctx.data_mut(|data| data.insert_temp(egui::Id::new("open-gif-export"), true));
}

pub fn show(ctx: &egui::Context, settings: &Settings) {
    let requested = ctx
        .data_mut(|data| data.remove_temp::<bool>(egui::Id::new("open-gif-export")))
        .unwrap_or(false);
    let id = egui::Id::new("gif-export-state");
    let state = ctx.data(|data| data.get_temp::<Arc<Mutex<Exporter>>>(id));
    if state.is_none() && !requested {
        return;
    }
    let state = state.unwrap_or_else(|| {
        let state = Arc::new(Mutex::new(Exporter::new(settings)));
        ctx.data_mut(|data| data.insert_temp(id, state.clone()));
        state
    });
    let mut state = state.lock().unwrap();
    if requested {
        state.open = true;
        state.focus = true;
    }
    if let Some(receiver) = &state.receiver {
        match receiver.try_recv() {
            Ok(result) => {
                state.receiver = None;
                state.status = match result {
                    Ok(path) => crate::i18n::t(&format!("GIF saved: {0}", path.display())),
                    Err(error) => crate::i18n::t(&error),
                };
            }
            Err(mpsc::TryRecvError::Disconnected) => {
                state.receiver = None;
                state.status = crate::i18n::t("GIF export failed.");
            }
            Err(mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(std::time::Duration::from_millis(100));
            }
        }
    }
    if !state.open {
        return;
    }
    let viewport = egui::ViewportId::from_hash_of("gif-export-window");
    let mut open = state.open;
    ctx.show_viewport_immediate(
        viewport,
        egui::ViewportBuilder::default()
            .with_title(crate::i18n::t("GIF export"))
            .with_inner_size([660.0, 760.0])
            .with_min_inner_size([420.0, 440.0])
            .with_resizable(true)
            .with_taskbar(true),
        |child, class| {
            if state.focus {
                child.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                child.send_viewport_cmd(egui::ViewportCommand::Focus);
                state.focus = false;
            }
            if class == egui::ViewportClass::Embedded {
                egui::Window::new(crate::i18n::t("GIF export"))
                    .open(&mut open)
                    .vscroll(true)
                    .show(child, |ui| controls(ui, &mut state, settings));
            } else if child.input(|input| input.viewport().close_requested()) {
                open = false;
            } else {
                egui::CentralPanel::default().show(child, |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| controls(ui, &mut state, settings));
                });
            }
        },
    );
    state.open = open;
}

fn controls(ui: &mut egui::Ui, state: &mut Exporter, settings: &Settings) {
    let busy = state.receiver.is_some();
    ui.label(crate::i18n::t(
        "Export all eight effects in sequence. Changes here do not affect your settings.",
    ));
    ui.add_enabled_ui(!busy, |ui| {
        ui.horizontal_wrapped(|ui| {
            if crate::design::button(ui, "Use keyboard settings").clicked() {
                state.options.styles = styles_from(&settings.highlight.style);
                state.editor = Default::default();
            }
            if crate::design::button(ui, "Use shake settings").clicked() {
                state.options.styles = styles_from(&settings.shake.style);
                state.editor = Default::default();
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label(crate::i18n::t("Width (px)"));
            ui.add(egui::DragValue::new(&mut state.options.width).range(380..=1140));
            ui.label(format!("× {} px", height(state.options.width)));
            egui::ComboBox::from_id_salt("gif-fps")
                .selected_text(format!("{} FPS", state.options.fps))
                .show_ui(ui, |ui| {
                    for fps in [10, 20, 25, 50] {
                        ui.selectable_value(&mut state.options.fps, fps, format!("{fps} FPS"));
                    }
                });
        });
        let mut rgb = [
            state.options.background.r(),
            state.options.background.g(),
            state.options.background.b(),
        ];
        ui.horizontal_wrapped(|ui| {
            ui.label(crate::i18n::t("Background"));
            if crate::color_picker::edit(ui, &mut rgb).changed() {
                state.options.background = Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut state.options.grid, crate::i18n::t("Grid"));
            ui.checkbox(
                &mut state.options.names_visible,
                crate::i18n::t("Show effect names"),
            );
            ui.label(crate::i18n::t("Pause between effects (s)"));
            ui.add(
                egui::DragValue::new(&mut state.options.pause)
                    .range(0.0..=2.0)
                    .speed(0.1),
            );
        });
        ui.separator();
        let selected = state.selected;
        state
            .editor
            .export_effect_options(ui, &mut state.options.styles[selected]);
        let requested = state.options.styles[selected].effect;
        state.options.styles[selected].effect = Effect::ALL[selected];
        if let Some(index) = Effect::ALL.iter().position(|effect| *effect == requested) {
            if index != selected {
                state.selected = index;
                state.started = ui.input(|input| input.time);
            }
        }
    });
    ui.separator();
    let time = (ui.input(|input| input.time) - state.started) as f32;
    let style = &state.options.styles[state.selected];
    let time = time.rem_euclid(effect_seconds(style) + state.options.pause);
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width().min(570.0), 330.0),
        egui::Sense::hover(),
    );
    let scale = (rect.width() / SIZE.x).min(rect.height() / SIZE.y);
    let layer = egui::LayerId::new(ui.layer_id().order, ui.id().with("gif-canvas"));
    ui.ctx().set_sublayer(ui.layer_id(), layer);
    let visible = rect.intersect(ui.clip_rect());
    let clip = egui::Rect::from_min_max(
        Pos2::ZERO + (visible.min - rect.min) / scale,
        Pos2::ZERO + (visible.max - rect.min) / scale,
    );
    let painter = egui::Painter::new(ui.ctx().clone(), layer, clip);
    paint_frame(&painter, &state.options, state.selected, time, false);
    ui.ctx().transform_layer_shapes(
        layer,
        egui::emath::TSTransform::new(rect.min.to_vec2(), scale),
    );
    if state.options.names_visible {
        egui::Painter::new(ui.ctx().clone(), layer, visible).text(
            rect.min + egui::vec2(8.0, 8.0) * scale,
            egui::Align2::LEFT_TOP,
            &state.options.names[state.selected],
            egui::FontId::proportional(7.0 * scale),
            Color32::WHITE,
        );
    }
    ui.ctx()
        .request_repaint_after(std::time::Duration::from_millis(40));
    if busy {
        ui.add(
            egui::ProgressBar::new(state.progress.load(Ordering::Acquire) as f32 / 1000.0)
                .show_percentage(),
        );
        if crate::design::button(ui, "Cancel export").clicked() {
            state.cancel.store(true, Ordering::Release);
        }
    } else if crate::design::button(ui, "Export GIF...").clicked() {
        match choose_path() {
            Ok(Some(path)) => {
                state.options.names = Effect::ALL.iter().map(|effect| effect.label()).collect();
                let options = state.options.clone();
                let progress = Arc::new(AtomicUsize::new(0));
                let cancel = Arc::new(AtomicBool::new(false));
                state.progress = progress.clone();
                state.cancel = cancel.clone();
                let (sender, receiver) = mpsc::channel();
                state.receiver = Some(receiver);
                state.status.clear();
                let ctx = ui.ctx().clone();
                std::thread::spawn(move || {
                    let result = export(&path, &options, &progress, &cancel).map(|_| path);
                    let _ = sender.send(result);
                    ctx.request_repaint();
                });
            }
            Ok(None) => {}
            Err(error) => state.status = error,
        }
    }
    if !state.status.is_empty() {
        ui.label(&state.status);
    }
}

fn height(width: u32) -> u32 {
    (width as f32 * SIZE.y / SIZE.x).round() as u32
}
fn effect_seconds(style: &EffectStyle) -> f32 {
    (4.55 + style.duration_ms as f32 / 1000.0).min(7.5)
}

fn paint_frame(
    painter: &egui::Painter,
    options: &ExportOptions,
    index: usize,
    time: f32,
    draw_name: bool,
) {
    let style = &options.styles[index];
    let time = if time >= effect_seconds(style) {
        -1.0
    } else {
        time
    };
    crate::effect_preview::paint(
        painter,
        egui::Rect::from_min_size(Pos2::ZERO, SIZE),
        style,
        time,
        true,
        options.background,
        options.grid.then_some(Color32::from_white_alpha(18)),
    );
    if options.names_visible && draw_name {
        painter.text(
            egui::pos2(8.0, 8.0),
            egui::Align2::LEFT_TOP,
            &options.names[index],
            egui::FontId::proportional(7.0),
            Color32::WHITE,
        );
    }
}

fn choose_path() -> Result<Option<PathBuf>, String> {
    use std::os::windows::ffi::OsStringExt;
    use windows_sys::Win32::UI::{Controls::Dialogs::*, Input::KeyboardAndMouse::GetActiveWindow};
    let mut buffer = vec![0_u16; 32768];
    for (slot, unit) in buffer
        .iter_mut()
        .zip("cursorfinder-effects.gif".encode_utf16())
    {
        *slot = unit;
    }
    let filter: Vec<u16> = "GIF (*.gif)\0*.gif\0\0".encode_utf16().collect();
    let extension: Vec<u16> = "gif\0".encode_utf16().collect();
    let mut dialog: OPENFILENAMEW = unsafe { std::mem::zeroed() };
    dialog.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
    dialog.hwndOwner = unsafe { GetActiveWindow() };
    dialog.lpstrFilter = filter.as_ptr();
    dialog.lpstrDefExt = extension.as_ptr();
    dialog.lpstrFile = buffer.as_mut_ptr();
    dialog.nMaxFile = buffer.len() as u32;
    dialog.Flags = OFN_OVERWRITEPROMPT | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR | OFN_DONTADDTORECENT;
    if unsafe { GetSaveFileNameW(&mut dialog) } == 0 {
        return if unsafe { CommDlgExtendedError() } == 0 {
            Ok(None)
        } else {
            Err(crate::i18n::t("Could not open the GIF save dialog."))
        };
    }
    let length = buffer
        .iter()
        .position(|unit| *unit == 0)
        .unwrap_or(buffer.len());
    Ok(Some(
        std::ffi::OsString::from_wide(&buffer[..length]).into(),
    ))
}

fn export(
    path: &Path,
    options: &ExportOptions,
    progress: &AtomicUsize,
    cancel: &AtomicBool,
) -> Result<(), String> {
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let temporary = path.with_extension(format!("gif.{}.{nonce}.part", std::process::id()));
    let result = export_inner(&temporary, options, progress, cancel).and_then(|_| {
        if cancel.load(Ordering::Acquire) {
            return Err("GIF export cancelled.".into());
        }
        std::fs::rename(&temporary, path).map_err(|error| error.to_string())
    });
    if result.is_err() {
        let _ = std::fs::remove_file(&temporary);
    }
    result
}

fn export_inner(
    path: &Path,
    options: &ExportOptions,
    progress: &AtomicUsize,
    cancel: &AtomicBool,
) -> Result<(), String> {
    let file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|error| error.to_string())?;
    let mut file = std::io::BufWriter::new(file);
    let mut encoder = image::codecs::gif::GifEncoder::new_with_speed(&mut file, 10);
    encoder
        .set_repeat(image::codecs::gif::Repeat::Infinite)
        .map_err(|error| error.to_string())?;
    let counts: Vec<usize> = options
        .styles
        .iter()
        .map(|style| ((effect_seconds(style) + options.pause) * options.fps as f32).ceil() as usize)
        .collect();
    let total: usize = counts.iter().sum();
    let mut completed = 0;
    let mut renderer = Renderer::default();
    for (index, count) in counts.into_iter().enumerate() {
        for frame in 0..count {
            if cancel.load(Ordering::Acquire) {
                return Err("GIF export cancelled.".into());
            }
            let pixels = renderer.render(options, index, frame as f32 / options.fps as f32)?;
            let rgba = image::RgbaImage::from_raw(options.width, height(options.width), pixels)
                .ok_or("Invalid GIF frame size.")?;
            encoder
                .encode_frame(image::Frame::from_parts(
                    rgba,
                    0,
                    0,
                    image::Delay::from_numer_denom_ms(1000, options.fps),
                ))
                .map_err(|error| error.to_string())?;
            completed += 1;
            progress.store(completed * 1000 / total, Ordering::Release);
        }
    }
    drop(encoder);
    file.flush().map_err(|error| error.to_string())?;
    file.get_ref()
        .sync_all()
        .map_err(|error| error.to_string())?;
    Ok(())
}

#[derive(Default)]
struct Renderer {
    ctx: egui::Context,
    textures: HashMap<egui::TextureId, egui::ColorImage>,
    clock: f64,
}

impl Renderer {
    fn render(
        &mut self,
        options: &ExportOptions,
        index: usize,
        time: f32,
    ) -> Result<Vec<u8>, String> {
        let width = options.width as usize;
        let height = height(options.width) as usize;
        let scale = width as f32 / SIZE.x;
        self.clock += 1.0 / options.fps as f64;
        let mut input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, SIZE)),
            time: Some(self.clock),
            ..Default::default()
        };
        input
            .viewports
            .get_mut(&egui::ViewportId::ROOT)
            .unwrap()
            .native_pixels_per_point = Some(scale);
        let output = self.ctx.run(input, |ctx| {
            let painter = ctx.layer_painter(egui::LayerId::background());
            paint_frame(&painter, options, index, time, true);
        });
        for (id, delta) in output.textures_delta.set {
            let image = match delta.image {
                egui::ImageData::Color(image) => (*image).clone(),
                egui::ImageData::Font(image) => egui::ColorImage {
                    size: image.size,
                    pixels: image.srgba_pixels(None).collect(),
                },
            };
            if let Some([x, y]) = delta.pos {
                let texture = self.textures.get_mut(&id).ok_or("Missing GIF texture.")?;
                for row in 0..image.size[1] {
                    let start = (y + row) * texture.size[0] + x;
                    texture.pixels[start..start + image.size[0]].copy_from_slice(
                        &image.pixels[row * image.size[0]..(row + 1) * image.size[0]],
                    );
                }
            } else {
                self.textures.insert(id, image);
            }
        }
        let primitives = self.ctx.tessellate(output.shapes, scale);
        let mut pixels = vec![0_u8; width * height * 4];
        let background = options.background.to_array();
        for pixel in pixels.chunks_exact_mut(4) {
            pixel.copy_from_slice(&background);
        }
        for primitive in primitives {
            let egui::epaint::Primitive::Mesh(mesh) = primitive.primitive else {
                return Err("Unsupported GIF drawing primitive.".into());
            };
            let texture = self
                .textures
                .get(&mesh.texture_id)
                .ok_or("Missing GIF texture.")?;
            for triangle in mesh.indices.chunks_exact(3) {
                let vertices = [
                    mesh.vertices[triangle[0] as usize],
                    mesh.vertices[triangle[1] as usize],
                    mesh.vertices[triangle[2] as usize],
                ];
                raster_triangle(
                    &mut pixels,
                    width,
                    height,
                    vertices,
                    texture,
                    primitive.clip_rect,
                    scale,
                );
            }
        }
        for id in output.textures_delta.free {
            self.textures.remove(&id);
        }
        Ok(pixels)
    }
}

fn edge(a: Pos2, b: Pos2, p: Pos2) -> f32 {
    (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x)
}

fn raster_triangle(
    pixels: &mut [u8],
    width: usize,
    height: usize,
    mut vertices: [egui::epaint::Vertex; 3],
    texture: &egui::ColorImage,
    clip: egui::Rect,
    scale: f32,
) {
    for vertex in &mut vertices {
        vertex.pos = Pos2::ZERO + vertex.pos.to_vec2() * scale;
    }
    let mut area = edge(vertices[0].pos, vertices[1].pos, vertices[2].pos);
    if area.abs() < 0.00001 {
        return;
    }
    if area < 0.0 {
        vertices.swap(1, 2);
        area = -area;
    }
    let [a, b, c] = vertices;
    let left = a
        .pos
        .x
        .min(b.pos.x)
        .min(c.pos.x)
        .max(clip.min.x * scale)
        .floor()
        .max(0.0) as usize;
    let right = a
        .pos
        .x
        .max(b.pos.x)
        .max(c.pos.x)
        .min(clip.max.x * scale)
        .ceil()
        .clamp(0.0, width as f32) as usize;
    let top = a
        .pos
        .y
        .min(b.pos.y)
        .min(c.pos.y)
        .max(clip.min.y * scale)
        .floor()
        .max(0.0) as usize;
    let bottom = a
        .pos
        .y
        .max(b.pos.y)
        .max(c.pos.y)
        .min(clip.max.y * scale)
        .ceil()
        .clamp(0.0, height as f32) as usize;
    let inclusive = |a: Pos2, b: Pos2| b.y < a.y || (b.y == a.y && b.x > a.x);
    for y in top..bottom {
        for x in left..right {
            let p = egui::pos2(x as f32 + 0.5, y as f32 + 0.5);
            let edges = [
                edge(b.pos, c.pos, p),
                edge(c.pos, a.pos, p),
                edge(a.pos, b.pos, p),
            ];
            if edges
                .iter()
                .zip([
                    inclusive(b.pos, c.pos),
                    inclusive(c.pos, a.pos),
                    inclusive(a.pos, b.pos),
                ])
                .any(|(edge, inclusive)| *edge < 0.0 || (*edge == 0.0 && !inclusive))
            {
                continue;
            }
            let weights = edges.map(|edge| edge / area);
            let u = a.uv.x * weights[0] + b.uv.x * weights[1] + c.uv.x * weights[2];
            let v = a.uv.y * weights[0] + b.uv.y * weights[1] + c.uv.y * weights[2];
            let tx = (u * texture.size[0] as f32)
                .floor()
                .clamp(0.0, (texture.size[0] - 1) as f32) as usize;
            let ty = (v * texture.size[1] as f32)
                .floor()
                .clamp(0.0, (texture.size[1] - 1) as f32) as usize;
            let sample = texture.pixels[ty * texture.size[0] + tx].to_array();
            let colors = [a.color.to_array(), b.color.to_array(), c.color.to_array()];
            let color: [f32; 4] = std::array::from_fn(|channel| {
                (colors[0][channel] as f32 * weights[0]
                    + colors[1][channel] as f32 * weights[1]
                    + colors[2][channel] as f32 * weights[2])
                    * sample[channel] as f32
                    / 255.0
            });
            let destination = &mut pixels[(y * width + x) * 4..(y * width + x + 1) * 4];
            for channel in 0..3 {
                destination[channel] = (color[channel]
                    + destination[channel] as f32 * (1.0 - color[3] / 255.0))
                    .round()
                    .clamp(0.0, 255.0) as u8;
            }
            destination[3] = 255;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn options() -> ExportOptions {
        ExportOptions {
            styles: styles_from(&EffectStyle::default()),
            names: Effect::ALL.iter().map(|effect| effect.label()).collect(),
            width: 64,
            fps: 10,
            background: Color32::from_rgb(14, 23, 40),
            grid: false,
            names_visible: false,
            pause: 0.0,
        }
    }

    #[test]
    fn each_effect_renders_opaque_frames_with_the_requested_background() {
        let options = options();
        let mut renderer = Renderer::default();
        for index in 0..Effect::ALL.len() {
            let pixels = renderer.render(&options, index, 1.2).unwrap();
            assert_eq!(
                pixels.len(),
                (options.width * height(options.width) * 4) as usize
            );
            assert!(pixels.chunks_exact(4).all(|pixel| pixel[3] == 255));
            assert!(pixels
                .chunks_exact(4)
                .any(|pixel| pixel[..3] != options.background.to_array()[..3]));
        }
    }

    #[test]
    fn gif_can_be_decoded_and_cancellation_preserves_existing_output() {
        use image::AnimationDecoder;
        let root = std::env::temp_dir().join(format!(
            "cursorfinder-gif-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&root).unwrap();
        let path = root.join("effects.gif");
        let mut options = options();
        options.styles.truncate(1);
        let progress = AtomicUsize::new(0);
        export(&path, &options, &progress, &AtomicBool::new(false)).unwrap();
        let bytes = std::fs::read(&path).unwrap();
        let decoder = image::codecs::gif::GifDecoder::new(std::io::Cursor::new(&bytes)).unwrap();
        let frames = decoder.into_frames().collect_frames().unwrap();
        assert_eq!(
            frames.len(),
            (effect_seconds(&options.styles[0]) * options.fps as f32).ceil() as usize
        );
        assert_eq!(
            frames[0].buffer().dimensions(),
            (options.width, height(options.width))
        );
        assert_eq!(progress.load(Ordering::Acquire), 1000);
        assert!(export(&path, &options, &progress, &AtomicBool::new(true)).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        assert_eq!(std::fs::read_dir(&root).unwrap().count(), 1);
        std::fs::remove_dir_all(root).unwrap();
    }
}
