use std::{
    ffi::OsString,
    os::windows::ffi::OsStringExt,
    path::Path,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{CloseHandle, BOOL, HWND, LPARAM},
    System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
    },
    UI::{Controls::Dialogs::*, Input::KeyboardAndMouse::GetActiveWindow, WindowsAndMessaging::*},
};

fn normalized(path: &str) -> String {
    path.strip_prefix("\\\\?\\")
        .unwrap_or(path)
        .replace('/', "\\")
        .to_lowercase()
}

pub fn matches(path: &str, excluded: &[String]) -> bool {
    let path = normalized(path);
    excluded.iter().any(|entry| normalized(entry) == path)
}

pub(crate) fn trackable_path(path: &str) -> bool {
    let path = normalized(path);
    let roots = [
        Some(std::env::temp_dir()),
        std::env::var_os("TEMP").map(Into::into),
        std::env::var_os("TMP").map(Into::into),
        std::env::var_os("LOCALAPPDATA").map(|root| std::path::PathBuf::from(root).join("Temp")),
        std::env::var_os("SystemRoot").map(|root| std::path::PathBuf::from(root).join("Temp")),
    ];
    if roots.into_iter().flatten().any(|root| {
        let root = normalized(&root.to_string_lossy());
        path == root || path.starts_with(&(root.trim_end_matches('\\').to_owned() + "\\"))
    }) {
        return false;
    }
    if let Some(root) = std::env::var_os("SystemRoot") {
        let root = normalized(&root.to_string_lossy());
        if path.starts_with(&(root + "\\")) {
            let name = path.rsplit('\\').next().unwrap_or_default();
            if [
                "applicationframehost.exe",
                "textinputhost.exe",
                "shellexperiencehost.exe",
                "pickerhost.exe",
            ]
            .contains(&name)
            {
                return false;
            }
        }
    }
    true
}

#[derive(Default)]
pub struct Foreground {
    window: isize,
    checked: Option<Instant>,
    path: Option<String>,
}

impl Foreground {
    pub fn path(&mut self) -> Option<&str> {
        let window = unsafe { GetForegroundWindow() };
        if self.window != window as isize
            || self
                .checked
                .is_none_or(|tick| tick.elapsed() > Duration::from_secs(1))
        {
            self.window = window as isize;
            self.checked = Some(Instant::now());
            self.path = None;
            if !window.is_null() {
                let mut pid = 0;
                unsafe {
                    GetWindowThreadProcessId(window, &mut pid);
                }
                self.path = process_path(pid);
            }
        }
        self.path.as_deref()
    }
}

fn process_path(pid: u32) -> Option<String> {
    let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if process.is_null() {
        return None;
    }
    let mut buffer = vec![0_u16; 32768];
    let mut length = buffer.len() as u32;
    let result =
        unsafe { QueryFullProcessImageNameW(process, 0, buffer.as_mut_ptr(), &mut length) };
    unsafe {
        CloseHandle(process);
    }
    (result != 0).then(|| {
        OsString::from_wide(&buffer[..length as usize])
            .to_string_lossy()
            .into_owned()
    })
}

struct OpenApp {
    title: String,
    path: String,
}

unsafe extern "system" fn collect_window(window: HWND, data: LPARAM) -> BOOL {
    if IsWindowVisible(window) == 0
        || window == GetShellWindow()
        || window == GetDesktopWindow()
        || GetWindowLongW(window, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW != 0
    {
        return 1;
    }
    let mut cloaked = 0_u32;
    if windows_sys::Win32::Graphics::Dwm::DwmGetWindowAttribute(
        window,
        windows_sys::Win32::Graphics::Dwm::DWMWA_CLOAKED as u32,
        (&mut cloaked as *mut u32).cast(),
        std::mem::size_of::<u32>() as u32,
    ) >= 0
        && cloaked != 0
    {
        return 1;
    }
    let mut bounds = std::mem::zeroed();
    if GetWindowRect(window, &mut bounds) == 0
        || bounds.right <= bounds.left
        || bounds.bottom <= bounds.top
    {
        return 1;
    }
    let length = GetWindowTextLengthW(window);
    if length <= 0 {
        return 1;
    }
    let mut pid = 0;
    GetWindowThreadProcessId(window, &mut pid);
    if pid == std::process::id() {
        return 1;
    }
    let Some(path) = process_path(pid) else {
        return 1;
    };
    let apps = &mut *(data as *mut Vec<OpenApp>);
    if apps
        .iter()
        .any(|app| normalized(&app.path) == normalized(&path))
    {
        return 1;
    }
    let mut title = vec![0_u16; (length as usize + 1).min(32768)];
    let count = GetWindowTextW(window, title.as_mut_ptr(), title.len() as i32);
    if count > 0 {
        apps.push(OpenApp {
            title: String::from_utf16_lossy(&title[..count as usize]),
            path,
        });
    }
    1
}

fn open_apps() -> Result<Vec<OpenApp>, String> {
    let mut apps: Vec<OpenApp> = Vec::new();
    if unsafe {
        EnumWindows(
            Some(collect_window),
            (&mut apps as *mut Vec<OpenApp>) as LPARAM,
        )
    } == 0
    {
        return Err(format!(
            "Could not list open apps: {}",
            std::io::Error::last_os_error()
        ));
    }
    apps.sort_by_key(|app| app.title.to_lowercase());
    Ok(apps)
}

fn select_app() -> Result<Option<String>, String> {
    let filter: Vec<u16> = format!("{}\0*.exe\0\0", crate::i18n::t("Programs (*.exe)"))
        .encode_utf16()
        .collect();
    let mut buffer = vec![0_u16; 32768];
    let mut dialog: OPENFILENAMEW = unsafe { std::mem::zeroed() };
    dialog.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
    dialog.hwndOwner = unsafe { GetActiveWindow() };
    dialog.lpstrFilter = filter.as_ptr();
    dialog.lpstrFile = buffer.as_mut_ptr();
    dialog.nMaxFile = buffer.len() as u32;
    dialog.Flags = OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR | OFN_DONTADDTORECENT;
    if unsafe { GetOpenFileNameW(&mut dialog) } == 0 {
        let error = unsafe { CommDlgExtendedError() };
        return if error == 0 {
            Ok(None)
        } else {
            Err(format!("Could not open the app picker ({error})."))
        };
    }
    let length = buffer
        .iter()
        .position(|value| *value == 0)
        .unwrap_or(buffer.len());
    let path = OsString::from_wide(&buffer[..length])
        .to_string_lossy()
        .into_owned();
    if !Path::new(&path).extension().is_some_and(|extension| {
        extension
            .to_str()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("exe"))
    }) {
        return Err("Choose an .exe file.".into());
    }
    Ok(Some(path))
}

#[derive(Default)]
pub struct Editor {
    error: Option<String>,
    picker_open: bool,
    apps: Vec<OpenApp>,
    search: String,
    excluded_search: String,
    tracked_search: String,
    selected: Option<DragApp>,
    icons: std::collections::HashMap<String, Option<eframe::egui::TextureHandle>>,
}

impl Editor {
    pub fn show(&mut self, ui: &mut eframe::egui::Ui, settings: &mut crate::settings::Settings) {
        use eframe::egui::{self, RichText};
        ui.add_space(8.0);
        egui::Frame::new().fill(ui.visuals().window_fill).corner_radius(14).inner_margin(14).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(crate::i18n::t("Excluded apps")).size(16.0).strong());
            ui.label(RichText::new(crate::i18n::t("Pause effects only while an excluded app is in the foreground.")).small().weak());
            ui.horizontal_wrapped(|ui| {
                if crate::design::button(ui, "Add app...").clicked() { self.refresh(); self.search.clear(); self.picker_open = true; }
                ui.checkbox(&mut settings.track_apps, crate::i18n::t("Track apps"));
                if ui.add_enabled(!settings.tracked_apps.is_empty(), crate::design::ThemedButton::new("Clear tracked apps")).clicked() {
                    settings.tracked_apps.clear();
                    if self.selected.as_ref().is_some_and(|app| !app.excluded) { self.selected = None; }
                }
            });
            if settings.track_apps { ui.label(RichText::new(crate::i18n::t("Remembers opened apps locally. Drag between lists, or select an app and use the arrows.")).small().weak()); }
            for path in settings.excluded_apps.iter().chain(settings.tracked_apps.iter()) { self.load_icon(ui.ctx(), path); }
            let mut tracked: Vec<_> = settings.tracked_apps.iter().filter(|path| !matches(path, &settings.excluded_apps)).cloned().collect();
            tracked.sort_by(|a, b| app_order(a, b));
            let mut refresh_tracked = false;
            let mut action = None;
            let mut remove = None;
            if settings.track_apps {
                let width = ((ui.available_width() - 64.0) / 2.0).max(100.0);
                ui.horizontal_top(|ui| {
                    if let Some(path) = app_list(ui, width, "Excluded", &mut self.excluded_search, &settings.excluded_apps, &self.icons, &mut self.selected, &mut remove, &mut refresh_tracked, true) { action = Some((path, true)); }
                    ui.allocate_ui_with_layout(egui::vec2(48.0, 300.0), egui::Layout::top_down(egui::Align::Center), |ui| {
                        ui.add_space(112.0);
                        let from_tracked = self.selected.as_ref().is_some_and(|app| !app.excluded);
                        if ui.add_enabled(from_tracked, egui::Button::new(crate::i18n::t("\u{2190}")).min_size(egui::vec2(36.0, 32.0))).on_hover_text(crate::i18n::t("Exclude selected app")).clicked() { action = self.selected.as_ref().map(|app| (app.path.clone(), true)); }
                        let from_excluded = self.selected.as_ref().is_some_and(|app| app.excluded);
                        if ui.add_enabled(from_excluded, egui::Button::new(crate::i18n::t("\u{2192}")).min_size(egui::vec2(36.0, 32.0))).on_hover_text(crate::i18n::t("Stop excluding selected app")).clicked() { action = self.selected.as_ref().map(|app| (app.path.clone(), false)); }
                    });
                    if let Some(path) = app_list(ui, width, "Tracked", &mut self.tracked_search, &tracked, &self.icons, &mut self.selected, &mut remove, &mut refresh_tracked, false) { action = Some((path, false)); }
                });
            } else {
                let width = ui.available_width();
                let _ = app_list(ui, width, "Excluded", &mut self.excluded_search, &settings.excluded_apps, &self.icons, &mut self.selected, &mut remove, &mut refresh_tracked, true);
                if ui.add_enabled(self.selected.as_ref().is_some_and(|app| app.excluded), crate::design::ThemedButton::new(crate::i18n::t("Remove"))).clicked() { action = self.selected.as_ref().map(|app| (app.path.clone(), false)); }
            }
            if let Some((path, exclude)) = action { transfer(settings, &path, exclude); self.selected = None; }
            if refresh_tracked {
                match open_apps() {
                    Ok(apps) => {
                        for app in apps { if trackable_path(&app.path) && !matches(&app.path, &settings.tracked_apps) { settings.tracked_apps.push(app.path); } }
                        settings.tracked_apps.sort_by(|a, b| app_order(a, b));
                        self.error = None;
                    }
                    Err(error) => self.error = Some(error),
                }
            }
            if let Some(path) = remove { forget(settings, &path); self.selected = None; }
            if let Some(error) = &self.error { ui.colored_label(ui.visuals().error_fg_color, crate::i18n::t(&(error))); }
        });
        self.picker(ui.ctx(), &mut settings.excluded_apps);
        self.drag_preview(ui.ctx());
    }
    fn drag_preview(&self, ctx: &eframe::egui::Context) {
        use eframe::egui::{self, RichText};
        let Some(app) = egui::DragAndDrop::payload::<DragApp>(ctx) else {
            return;
        };
        let Some(pointer) = ctx.pointer_interact_pos() else {
            return;
        };
        egui::Area::new(egui::Id::new("app-drag-preview"))
            .order(egui::Order::Tooltip)
            .interactable(false)
            .constrain(false)
            .fixed_pos(pointer - app.grab_offset)
            .show(ctx, |ui| {
                let (rect, _) = ui.allocate_exact_size(app.size, egui::Sense::hover());
                ui.painter()
                    .rect_filled(rect, 7.0, ui.visuals().widgets.inactive.bg_fill);
                ui.painter().rect_stroke(
                    rect,
                    7.0,
                    egui::Stroke::new(1.0_f32, ui.visuals().hyperlink_color),
                    egui::StrokeKind::Inside,
                );
                paint_icon(
                    ui,
                    self.icons
                        .get(&normalized(&app.path))
                        .and_then(|icon| icon.as_ref()),
                    egui::Rect::from_min_size(
                        rect.min + egui::vec2(7.0, 8.0),
                        egui::vec2(24.0, 24.0),
                    ),
                );
                ui.scope_builder(
                    egui::UiBuilder::new()
                        .max_rect(egui::Rect::from_min_max(
                            rect.min + egui::vec2(38.0, 7.0),
                            rect.max - egui::vec2(6.0, 5.0),
                        ))
                        .layout(egui::Layout::top_down(egui::Align::Min)),
                    |ui| {
                        ui.set_clip_rect(ui.clip_rect().intersect(ui.max_rect()));
                        ui.add(
                            egui::Label::new(
                                RichText::new(
                                    Path::new(&app.path)
                                        .file_name()
                                        .unwrap_or_default()
                                        .to_string_lossy(),
                                )
                                .strong(),
                            )
                            .truncate()
                            .selectable(false),
                        );
                        ui.add(
                            egui::Label::new(RichText::new(&app.path).small().weak())
                                .truncate()
                                .selectable(false),
                        );
                    },
                );
            });
        ctx.request_repaint();
    }

    fn load_icon(&mut self, ctx: &eframe::egui::Context, path: &str) {
        let key = normalized(path);
        if self.icons.contains_key(&key) {
            return;
        }
        let texture = extract_icon(path).map(|image| {
            ctx.load_texture(
                format!("app-icon:{key}"),
                image,
                eframe::egui::TextureOptions::LINEAR,
            )
        });
        self.icons.insert(key, texture);
    }

    fn refresh(&mut self) {
        match open_apps() {
            Ok(apps) => {
                self.apps = apps;
                self.error = None;
            }
            Err(error) => {
                self.apps.clear();
                self.error = Some(error);
            }
        }
    }

    fn picker(&mut self, ctx: &eframe::egui::Context, excluded: &mut Vec<String>) {
        use eframe::egui::{self, RichText};
        let mut open = self.picker_open;
        let mut added = false;
        egui::Window::new(crate::i18n::t("Add excluded app"))
            .id(egui::Id::new("excluded-app-picker-compact"))
            .open(&mut open)
            .default_width(580.0)
            .min_width(340.0)
            .max_width(720.0)
            .resizable(true)
            .collapsible(false)
            .show(ctx, |ui| {
                ui.label(
                    RichText::new(crate::i18n::t("Open apps"))
                        .size(17.0)
                        .strong(),
                );
                ui.label(
                    RichText::new(crate::i18n::t(
                        "Choose an open app, or browse for an executable below.",
                    ))
                    .small()
                    .weak(),
                );
                ui.horizontal_wrapped(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.search)
                            .hint_text(crate::i18n::t("Search open apps..."))
                            .desired_width(240.0),
                    );
                    if crate::design::button(ui, "Refresh").clicked() {
                        self.refresh();
                    }
                });
                let paths: Vec<_> = self.apps.iter().map(|app| app.path.clone()).collect();
                for path in paths {
                    self.load_icon(ui.ctx(), &path);
                }
                let search = self.search.trim().to_lowercase();
                egui::ScrollArea::vertical()
                    .max_height(330.0)
                    .show(ui, |ui| {
                        let columns = (ui.available_width() / 220.0).floor().max(1.0) as usize;
                        let width =
                            (ui.available_width() - (columns - 1) as f32 * 8.0) / columns as f32;
                        let mut visible = 0;
                        egui::Grid::new("open-app-tiles")
                            .num_columns(columns)
                            .spacing(egui::vec2(8.0, 8.0))
                            .show(ui, |ui| {
                                for (index, app) in self.apps.iter().enumerate() {
                                    if !search.is_empty()
                                        && !app.title.to_lowercase().contains(&search)
                                        && !app.path.to_lowercase().contains(&search)
                                    {
                                        continue;
                                    }
                                    visible += 1;
                                    ui.push_id(index, |ui| {
                                        let exists = matches(&app.path, excluded);
                                        if app_tile(
                                            ui,
                                            width,
                                            &app.path,
                                            &app.title,
                                            self.icons
                                                .get(&normalized(&app.path))
                                                .and_then(|icon| icon.as_ref()),
                                            if exists { "Added" } else { "Add" },
                                            !exists,
                                        ) {
                                            excluded.push(app.path.clone());
                                            added = true;
                                        }
                                    });
                                    if visible % columns == 0 {
                                        ui.end_row();
                                    }
                                }
                            });
                        if visible == 0 {
                            ui.weak(crate::i18n::t(
                                "No matching open apps. Try Refresh or browse for an .exe file.",
                            ));
                        }
                    });
                if let Some(error) = &self.error {
                    ui.colored_label(ui.visuals().error_fg_color, crate::i18n::t(&(error)));
                }
                ui.add_space(8.0);
                if crate::design::button(ui, "Browse .exe...").clicked() {
                    match select_app() {
                        Ok(Some(path)) => {
                            if !matches(&path, excluded) {
                                excluded.push(path);
                            }
                            self.error = None;
                            added = true;
                        }
                        Ok(None) => {}
                        Err(error) => self.error = Some(error),
                    }
                }
            });
        self.picker_open = open && !added;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tracking_rejects_temporary_apps_without_matching_similar_folders() {
        let root = std::env::temp_dir();
        let app = root.join("is-example.tmp").join("Setup.tmp");
        assert!(!trackable_path(&app.to_string_lossy()));
        assert!(!trackable_path(
            &app.to_string_lossy().to_uppercase().replace('\\', "/")
        ));
        let sibling = root
            .parent()
            .unwrap()
            .join("TempApplications")
            .join("App.exe");
        assert!(trackable_path(&sibling.to_string_lossy()));
    }

    #[test]
    fn tracking_keeps_java_apps_but_rejects_windows_shell_hosts() {
        assert!(trackable_path(r"C:\Apps\Game\javaw.exe"));
        if let Some(root) = std::env::var_os("SystemRoot") {
            let host = std::path::PathBuf::from(root)
                .join("System32")
                .join("ApplicationFrameHost.exe");
            assert!(!trackable_path(&host.to_string_lossy()));
        }
    }

    #[test]
    fn app_sort_uses_names_and_natural_numbers() {
        let mut paths = vec![
            "D:\\Apps\\App10.exe",
            "C:\\Apps\\app2.exe",
            "C:\\Apps\\App1.exe",
        ];
        paths.sort_by(|a, b| app_order(a, b));
        assert_eq!(
            paths,
            vec![
                "C:\\Apps\\App1.exe",
                "C:\\Apps\\app2.exe",
                "D:\\Apps\\App10.exe"
            ]
        );
        assert!(natural_cmp(
            "app999999999999999999999.exe",
            "app1000000000000000000000.exe"
        )
        .is_lt());
    }
    #[test]
    fn forgetting_an_app_removes_it_from_both_lists_only() {
        let mut settings = crate::settings::Settings::default();
        settings.excluded_apps = vec!["C:\\Apps\\One.exe".into(), "C:\\Apps\\Two.exe".into()];
        settings.tracked_apps = settings.excluded_apps.clone();
        forget(&mut settings, "c:\\apps\\ONE.exe");
        assert_eq!(settings.excluded_apps, vec!["C:\\Apps\\Two.exe"]);
        assert_eq!(settings.tracked_apps, vec!["C:\\Apps\\Two.exe"]);
    }
    #[test]
    fn moving_between_lists_preserves_history_without_duplicates() {
        let mut settings = crate::settings::Settings::default();
        let path = "C:\\Apps\\Example.exe";
        transfer(&mut settings, path, true);
        transfer(&mut settings, "c:\\apps\\EXAMPLE.EXE", true);
        assert_eq!(settings.excluded_apps.len(), 1);
        assert_eq!(settings.tracked_apps.len(), 1);
        transfer(&mut settings, path, false);
        assert!(settings.excluded_apps.is_empty());
        assert_eq!(settings.tracked_apps, vec![path]);
    }

    #[test]
    fn tracking_defaults_on_and_persists_when_disabled() {
        let mut settings: crate::settings::Settings = serde_json::from_str("{}").unwrap();
        assert!(settings.track_apps);
        settings.tracked_apps.push("C:\\Apps\\Example.exe".into());
        settings.track_apps = false;
        transfer(&mut settings, "C:\\Apps\\Other.exe", true);
        let restored: crate::settings::Settings =
            serde_json::from_str(&serde_json::to_string(&settings).unwrap()).unwrap();
        assert!(!restored.track_apps);
        assert_eq!(restored.tracked_apps.len(), 1);
        assert_eq!(restored.excluded_apps.len(), 1);
    }
    #[test]
    fn open_app_listing_has_unique_executables_and_valid_titles() {
        let apps = open_apps().unwrap();
        let mut paths = std::collections::BTreeSet::new();
        for app in apps {
            assert!(!app.title.is_empty());
            assert!(!app.path.is_empty());
            assert!(paths.insert(normalized(&app.path)));
        }
    }
    #[test]
    fn paths_match_case_insensitively_but_do_not_exclude_other_copies() {
        let excluded = vec!["C:\\Games\\Example.exe".to_owned()];
        assert!(matches("\\\\?\\c:\\games\\EXAMPLE.EXE", &excluded));
        assert!(!matches("D:\\Games\\Example.exe", &excluded));
        assert!(!matches("C:\\Games\\Other.exe", &excluded));
    }
}

fn extract_icon(path: &str) -> Option<eframe::egui::ColorImage> {
    use windows_sys::Win32::UI::Shell::*;
    let path: Vec<u16> = path.encode_utf16().chain(Some(0)).collect();
    let mut info: SHFILEINFOW = unsafe { std::mem::zeroed() };
    if unsafe {
        SHGetFileInfoW(
            path.as_ptr(),
            0,
            &mut info,
            std::mem::size_of::<SHFILEINFOW>() as u32,
            SHGFI_ICON | SHGFI_LARGEICON,
        )
    } == 0
        || info.hIcon.is_null()
    {
        return None;
    }
    let image = crate::locator::app_icon_image(info.hIcon);
    unsafe {
        DestroyIcon(info.hIcon);
    }
    image
}

fn app_tile(
    ui: &mut eframe::egui::Ui,
    width: f32,
    path: &str,
    title: &str,
    icon: Option<&eframe::egui::TextureHandle>,
    action: &str,
    enabled: bool,
) -> bool {
    use eframe::egui::{self, RichText};
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(width.max(120.0), 112.0), egui::Sense::hover());
    copy_menu(&response, path);
    ui.painter()
        .rect_filled(rect, 9.0, ui.visuals().widgets.inactive.weak_bg_fill);
    paint_icon(
        ui,
        icon,
        egui::Rect::from_min_size(rect.min + egui::vec2(10.0, 10.0), egui::vec2(28.0, 28.0)),
    );
    ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(egui::Rect::from_min_max(
                rect.min + egui::vec2(46.0, 10.0),
                egui::pos2(rect.right() - 10.0, rect.top() + 38.0),
            ))
            .layout(egui::Layout::top_down(egui::Align::Min)),
        |ui| {
            ui.set_clip_rect(ui.clip_rect().intersect(ui.max_rect()));
            ui.add(
                egui::Label::new(
                    RichText::new(
                        Path::new(path)
                            .file_name()
                            .unwrap_or_default()
                            .to_string_lossy(),
                    )
                    .strong(),
                )
                .truncate()
                .selectable(false),
            )
            .on_hover_text(title);
        },
    );
    ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(egui::Rect::from_min_max(
                rect.min + egui::vec2(10.0, 43.0),
                egui::pos2(rect.right() - 10.0, rect.top() + 66.0),
            ))
            .layout(egui::Layout::top_down(egui::Align::Min)),
        |ui| {
            ui.set_clip_rect(ui.clip_rect().intersect(ui.max_rect()));
            ui.add(egui::Label::new(RichText::new(path).small().weak()).truncate())
                .on_hover_text(path);
        },
    );
    ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(egui::Rect::from_min_size(
                rect.min + egui::vec2(10.0, 73.0),
                egui::vec2((width - 20.0).max(100.0), 30.0),
            ))
            .layout(egui::Layout::top_down(egui::Align::Min)),
        |ui| {
            ui.add_enabled(
                enabled,
                crate::design::ThemedButton::new(crate::i18n::t(&(action))),
            )
            .clicked()
        },
    )
    .inner
}

#[derive(Clone)]
struct DragApp {
    path: String,
    excluded: bool,
    grab_offset: eframe::egui::Vec2,
    size: eframe::egui::Vec2,
}

fn paint_icon(
    ui: &eframe::egui::Ui,
    icon: Option<&eframe::egui::TextureHandle>,
    rect: eframe::egui::Rect,
) {
    use eframe::egui::{self, Color32};
    if let Some(icon) = icon {
        ui.painter().image(
            icon.id(),
            rect,
            egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
            Color32::WHITE,
        );
    } else {
        ui.painter().rect_filled(
            rect.shrink(2.0),
            5.0,
            ui.visuals().hyperlink_color.gamma_multiply(0.25),
        );
    }
}

fn app_list(
    ui: &mut eframe::egui::Ui,
    width: f32,
    title: &str,
    search: &mut String,
    paths: &[String],
    icons: &std::collections::HashMap<String, Option<eframe::egui::TextureHandle>>,
    selected: &mut Option<DragApp>,
    remove: &mut Option<String>,
    refresh: &mut bool,
    excluded: bool,
) -> Option<String> {
    use eframe::egui::{self, RichText};
    let title = crate::i18n::t(title);
    let panel = ui.allocate_ui_with_layout(
        egui::vec2(width, 300.0),
        egui::Layout::top_down(egui::Align::Min),
        |ui| {
            ui.set_width(width);
            ui.horizontal(|ui| {
                ui.set_min_height(28.0);
                ui.label(
                    RichText::new(crate::i18n::t(&(format!("{title} ({})", paths.len())))).strong(),
                );
                if !excluded
                    && ui
                        .small_button(crate::i18n::t("Refresh"))
                        .on_hover_text(crate::i18n::t(
                            "Add currently open apps missing from this list",
                        ))
                        .clicked()
                {
                    *refresh = true;
                }
            });
            ui.add(
                egui::TextEdit::singleline(search)
                    .hint_text(crate::i18n::t("Search apps..."))
                    .desired_width((width - 8.0).max(80.0)),
            );
            egui::Frame::new()
                .inner_margin(4)
                .corner_radius(8)
                .show(ui, |ui| {
                    ui.set_width((width - 8.0).max(80.0));
                    ui.set_min_height(240.0);
                    let query = search.trim().to_lowercase();
                    egui::ScrollArea::vertical()
                        .id_salt(("app-list", excluded))
                        .max_height(240.0)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            let mut count = 0;
                            for path in paths {
                                if !path.to_lowercase().contains(&query) {
                                    continue;
                                }
                                count += 1;
                                let (rect, response) = ui.allocate_exact_size(
                                    egui::vec2(ui.available_width(), 60.0),
                                    egui::Sense::click_and_drag(),
                                );
                                let chosen = selected.as_ref().is_some_and(|app| {
                                    app.excluded == excluded
                                        && normalized(&app.path) == normalized(path)
                                });
                                ui.painter().rect_filled(
                                    rect,
                                    7.0,
                                    if chosen {
                                        ui.visuals().selection.bg_fill
                                    } else {
                                        ui.visuals().widgets.inactive.weak_bg_fill
                                    },
                                );
                                paint_icon(
                                    ui,
                                    icons.get(&normalized(path)).and_then(|icon| icon.as_ref()),
                                    egui::Rect::from_min_size(
                                        rect.min + egui::vec2(7.0, 8.0),
                                        egui::vec2(24.0, 24.0),
                                    ),
                                );
                                ui.scope_builder(
                                    egui::UiBuilder::new()
                                        .max_rect(egui::Rect::from_min_max(
                                            rect.min + egui::vec2(38.0, 7.0),
                                            rect.max - egui::vec2(38.0, 5.0),
                                        ))
                                        .layout(egui::Layout::top_down(egui::Align::Min)),
                                    |ui| {
                                        ui.set_clip_rect(ui.clip_rect().intersect(ui.max_rect()));
                                        let name = Path::new(path)
                                            .file_name()
                                            .unwrap_or_default()
                                            .to_string_lossy();
                                        ui.add(
                                            egui::Label::new(RichText::new(name.as_ref()).strong())
                                                .truncate()
                                                .selectable(false),
                                        );
                                        ui.add(
                                            egui::Label::new(RichText::new(path).small().weak())
                                                .truncate()
                                                .selectable(false),
                                        )
                                        .on_hover_text(path);
                                    },
                                );
                                copy_menu(&response, path);
                                let bin = egui::Rect::from_min_size(
                                    egui::pos2(rect.right() - 31.0, rect.center().y - 13.0),
                                    egui::vec2(26.0, 26.0),
                                );
                                let delete = ui
                                    .interact(
                                        bin,
                                        ui.make_persistent_id(("forget-app", excluded, path)),
                                        egui::Sense::click(),
                                    )
                                    .on_hover_text(crate::i18n::t(
                                        "Remove app from both lists until it is opened again",
                                    ));
                                let color = if delete.hovered() {
                                    ui.visuals().error_fg_color
                                } else {
                                    ui.visuals().weak_text_color()
                                };
                                let stroke = egui::Stroke::new(1.5_f32, color);
                                let center = bin.center();
                                ui.painter().line_segment(
                                    [
                                        center + egui::vec2(-7.0, -5.0),
                                        center + egui::vec2(7.0, -5.0),
                                    ],
                                    stroke,
                                );
                                ui.painter().rect_stroke(
                                    egui::Rect::from_min_max(
                                        center + egui::vec2(-5.0, -4.0),
                                        center + egui::vec2(5.0, 8.0),
                                    ),
                                    1.5,
                                    stroke,
                                    egui::StrokeKind::Inside,
                                );
                                ui.painter().line_segment(
                                    [
                                        center + egui::vec2(-2.0, -8.0),
                                        center + egui::vec2(2.0, -8.0),
                                    ],
                                    stroke,
                                );
                                for x in [-2.0, 2.0] {
                                    ui.painter().line_segment(
                                        [center + egui::vec2(x, -1.0), center + egui::vec2(x, 5.0)],
                                        stroke,
                                    );
                                }
                                if delete.clicked() {
                                    *remove = Some(path.clone());
                                }
                                let app = DragApp {
                                    path: path.clone(),
                                    excluded,
                                    grab_offset: ui
                                        .input(|input| input.pointer.press_origin())
                                        .map_or(rect.size() / 2.0, |point| point - rect.min),
                                    size: rect.size(),
                                };
                                if response.clicked() || response.secondary_clicked() {
                                    *selected = Some(app.clone());
                                }
                                response.dnd_set_drag_payload(app);
                            }
                            if count == 0 {
                                ui.weak(crate::i18n::t("No apps to show."));
                            }
                        });
                });
        },
    );
    let app = egui::DragAndDrop::payload::<DragApp>(ui.ctx())?;
    if app.excluded == excluded {
        return None;
    }
    let target = panel.response.rect.intersect(ui.clip_rect());
    let over_target = ui.input(|input| {
        input
            .pointer
            .interact_pos()
            .is_some_and(|point| target.contains(point))
    });
    if over_target {
        ui.painter().rect_stroke(
            target,
            8.0,
            egui::Stroke::new(2.0_f32, ui.visuals().hyperlink_color),
            egui::StrokeKind::Inside,
        );
        if ui.input(|input| input.pointer.button_released(egui::PointerButton::Primary)) {
            return Some(app.path.clone());
        }
    }
    None
}

fn transfer(settings: &mut crate::settings::Settings, path: &str, exclude: bool) {
    if settings.track_apps && !matches(path, &settings.tracked_apps) {
        settings.tracked_apps.push(path.to_owned());
    }
    if exclude {
        if !matches(path, &settings.excluded_apps) {
            settings.excluded_apps.push(path.to_owned());
        }
    } else {
        settings
            .excluded_apps
            .retain(|entry| normalized(entry) != normalized(path));
    }
}

pub(crate) fn running_paths() -> Vec<String> {
    open_apps()
        .unwrap_or_default()
        .into_iter()
        .map(|app| app.path)
        .filter(|path| trackable_path(path))
        .collect()
}

fn forget(settings: &mut crate::settings::Settings, path: &str) {
    let key = normalized(path);
    settings
        .excluded_apps
        .retain(|entry| normalized(entry) != key);
    settings
        .tracked_apps
        .retain(|entry| normalized(entry) != key);
}

fn copy_menu(response: &eframe::egui::Response, path: &str) {
    response.context_menu(|ui| {
        if ui.button(crate::i18n::t("Copy name")).clicked() {
            ui.ctx().copy_text(
                Path::new(path)
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned(),
            );
            ui.close_menu();
        }
        if ui.button(crate::i18n::t("Copy path")).clicked() {
            ui.ctx().copy_text(path.to_owned());
            ui.close_menu();
        }
    });
}

fn app_order(a: &str, b: &str) -> std::cmp::Ordering {
    let name = |path: &str| {
        Path::new(path)
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_lowercase()
    };
    natural_cmp(&name(a), &name(b)).then_with(|| normalized(a).cmp(&normalized(b)))
}

fn natural_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    let (a, b) = (a.as_bytes(), b.as_bytes());
    let (mut i, mut j) = (0, 0);
    while i < a.len() && j < b.len() {
        if a[i].is_ascii_digit() && b[j].is_ascii_digit() {
            let (start_i, start_j) = (i, j);
            while i < a.len() && a[i].is_ascii_digit() {
                i += 1;
            }
            while j < b.len() && b[j].is_ascii_digit() {
                j += 1;
            }
            let mut x = &a[start_i..i];
            let mut y = &b[start_j..j];
            while x.first() == Some(&b'0') {
                x = &x[1..];
            }
            while y.first() == Some(&b'0') {
                y = &y[1..];
            }
            let order = x
                .len()
                .cmp(&y.len())
                .then_with(|| x.cmp(y))
                .then_with(|| (i - start_i).cmp(&(j - start_j)));
            if order != Ordering::Equal {
                return order;
            }
        } else {
            let order = a[i].cmp(&b[j]);
            if order != Ordering::Equal {
                return order;
            }
            i += 1;
            j += 1;
        }
    }
    (a.len() - i).cmp(&(b.len() - j))
}
