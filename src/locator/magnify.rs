use super::*;
use windows_sys::Win32::UI::Magnification::{MagInitialize, MagShowSystemCursor, MagUninitialize};

#[derive(Default)]
struct CursorVisibility {
    initialized: bool,
    hidden: bool,
}

impl CursorVisibility {
    fn cloak(&mut self) -> io::Result<()> {
        if self.hidden {
            return Ok(());
        }
        if !self.initialized {
            if unsafe { MagInitialize() } == 0 {
                return Err(io::Error::other(
                    "Windows cursor magnification could not be initialized.",
                ));
            }
            self.initialized = true;
        }
        if unsafe { MagShowSystemCursor(0) } == 0 {
            return Err(io::Error::other(
                "The original Windows cursor could not be hidden.",
            ));
        }
        self.hidden = true;
        Ok(())
    }

    fn restore(&mut self) {
        if self.hidden && unsafe { MagShowSystemCursor(1) } != 0 {
            self.hidden = false;
        }
    }
}

impl Drop for CursorVisibility {
    fn drop(&mut self) {
        self.restore();
        if self.initialized {
            unsafe {
                MagUninitialize();
            }
        }
    }
}

struct CursorImage {
    handle: HICON,
    source: isize,
    width: i32,
    height: i32,
    hotspot: POINT,
    raster: Option<Overlay>,
}

impl CursorImage {
    fn capture(cursor: HCURSOR) -> io::Result<Self> {
        let handle = unsafe { CopyIcon(cursor) };
        if handle.is_null() {
            return Err(io::Error::last_os_error());
        }
        let mut image = Self {
            handle,
            source: cursor as isize,
            width: 0,
            height: 0,
            hotspot: POINT { x: 0, y: 0 },
            raster: None,
        };
        let mut info: ICONINFO = unsafe { std::mem::zeroed() };
        if unsafe { GetIconInfo(handle, &mut info) } == 0 {
            return Err(io::Error::last_os_error());
        }
        let mut bitmap: BITMAP = unsafe { std::mem::zeroed() };
        let object = if info.hbmColor.is_null() {
            info.hbmMask
        } else {
            info.hbmColor
        };
        let read = unsafe {
            GetObjectW(
                object,
                std::mem::size_of::<BITMAP>() as i32,
                (&mut bitmap as *mut BITMAP).cast(),
            )
        };
        image.width = bitmap.bmWidth;
        image.height = bitmap.bmHeight / if info.hbmColor.is_null() { 2 } else { 1 };
        image.hotspot = POINT {
            x: info.xHotspot as i32,
            y: info.yHotspot as i32,
        };
        unsafe {
            if !info.hbmColor.is_null() {
                DeleteObject(info.hbmColor);
            }
            if !info.hbmMask.is_null() {
                DeleteObject(info.hbmMask);
            }
        }
        if read == 0 || !(1..=512).contains(&image.width) || !(1..=512).contains(&image.height) {
            return Err(io::Error::other(
                "The current cursor image could not be read.",
            ));
        }
        image.raster = Some(capture_pixels(image.handle, image.width, image.height)?);
        Ok(image)
    }
}

impl Drop for CursorImage {
    fn drop(&mut self) {
        unsafe {
            DestroyIcon(self.handle);
        }
    }
}

#[derive(Default)]
pub(super) struct Magnify {
    image: Option<CursorImage>,
    surface: Option<Overlay>,
    visibility: CursorVisibility,
    frame: Option<(i32, i32)>,
}

impl Magnify {
    pub(super) fn begin(&mut self) {
        self.image = None;
        self.frame = None;
    }
    pub(super) fn hide(&mut self) {
        self.frame = None;
        self.visibility.restore();
        if let Some(surface) = &self.surface {
            surface.hide();
        }
    }

    pub(super) fn draw(&mut self, scale: f32, config: &crate::settings::Shake) -> io::Result<()> {
        let Some(info) = cursor_info() else {
            self.hide();
            return Ok(());
        };
        if self
            .image
            .as_ref()
            .is_none_or(|image| image.source != info.hCursor as isize)
        {
            self.image = Some(CursorImage::capture(info.hCursor)?);
            self.frame = None;
        }
        let image = self.image.as_ref().unwrap();
        let max_scale = (config.scale_percent as f32 / 100.0)
            .min(2048.0 / image.width.max(image.height) as f32);
        let width = (image.width as f32 * max_scale).ceil() as i32;
        let height = (image.height as f32 * max_scale).ceil() as i32;
        if self
            .surface
            .as_ref()
            .is_none_or(|surface| surface.size != width || surface.height != height)
        {
            if let Some(surface) = &self.surface {
                surface.hide();
            }
            self.surface = Some(Overlay::rectangle(width, height)?);
            self.frame = None;
        }
        let surface = self.surface.as_mut().unwrap();
        let scale = scale.min(max_scale).max(1.0);
        let draw_width = (image.width as f32 * scale).round() as i32;
        let draw_height = (image.height as f32 * scale).round() as i32;
        let origin = cursor_origin(
            pointer()?,
            image.hotspot,
            [image.width, image.height],
            [draw_width, draw_height],
        );
        if self.frame == Some((draw_width, draw_height)) {
            surface.reposition(origin)?;
        } else {
            scale_image(
                image.raster.as_ref().unwrap(),
                surface,
                draw_width,
                draw_height,
            )?;
            surface.present(
                cursor_origin(
                    pointer()?,
                    image.hotspot,
                    [image.width, image.height],
                    [draw_width, draw_height],
                ),
                255,
                SIZE {
                    cx: draw_width,
                    cy: draw_height,
                },
            )?;
            self.frame = Some((draw_width, draw_height));
        }
        self.visibility.cloak()
    }
    pub(super) fn follow(&self) -> io::Result<()> {
        if let (Some((width, height)), Some(image), Some(surface)) =
            (self.frame, &self.image, &self.surface)
        {
            surface.reposition(cursor_origin(
                pointer()?,
                image.hotspot,
                [image.width, image.height],
                [width, height],
            ))?;
        }
        Ok(())
    }
}

impl Drop for Magnify {
    fn drop(&mut self) {
        self.hide();
    }
}

fn cursor_origin(point: POINT, hotspot: POINT, native: [i32; 2], scaled: [i32; 2]) -> POINT {
    POINT {
        x: point.x - (hotspot.x as f32 * scaled[0] as f32 / native[0] as f32).round() as i32,
        y: point.y - (hotspot.y as f32 * scaled[1] as f32 / native[1] as f32).round() as i32,
    }
}

fn scale_image(source: &Overlay, destination: &Overlay, width: i32, height: i32) -> io::Result<()> {
    unsafe {
        std::ptr::write_bytes(destination.pixels, 0, (destination.size * height) as usize);
        if GdiAlphaBlend(
            destination.dc,
            0,
            0,
            width,
            height,
            source.dc,
            0,
            0,
            source.size,
            source.height,
            BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA as u8,
            },
        ) == 0
        {
            return Err(io::Error::last_os_error());
        }
        GdiFlush();
    }
    Ok(())
}

pub(super) fn capture_pixels(handle: HICON, width: i32, height: i32) -> io::Result<Overlay> {
    let surface = Overlay::rectangle(width, height)?;
    let pixels =
        unsafe { std::slice::from_raw_parts_mut(surface.pixels, (width * height) as usize) };
    pixels.fill(0);
    unsafe {
        if DrawIconEx(
            surface.dc,
            0,
            0,
            handle,
            width,
            height,
            0,
            ptr::null_mut(),
            DI_NORMAL,
        ) == 0
        {
            return Err(io::Error::last_os_error());
        }
        GdiFlush();
    }
    let black = pixels.to_vec();
    pixels.fill(0x00ffffff);
    unsafe {
        if DrawIconEx(
            surface.dc,
            0,
            0,
            handle,
            width,
            height,
            0,
            ptr::null_mut(),
            DI_NORMAL,
        ) == 0
        {
            return Err(io::Error::last_os_error());
        }
        GdiFlush();
    }
    for (white, black) in pixels.iter_mut().zip(black) {
        *white = cursor_pixel(black, *white);
    }
    Ok(surface)
}

fn cursor_pixel(black: u32, white: u32) -> u32 {
    let mut transparency = 0;
    for shift in [0, 8, 16] {
        transparency =
            transparency.max(((white >> shift) & 255).saturating_sub((black >> shift) & 255));
    }
    let alpha = 255 - transparency;
    (alpha << 24)
        | (((black >> 16) & 255).min(alpha) << 16)
        | (((black >> 8) & 255).min(alpha) << 8)
        | (black & 255).min(alpha)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cached_image_scaling_preserves_alpha_and_clears_previous_pixels() {
        let source = Overlay::rectangle(2, 2).unwrap();
        let destination = Overlay::rectangle(8, 8).unwrap();
        unsafe {
            let pixels = std::slice::from_raw_parts_mut(source.pixels, 4);
            pixels.copy_from_slice(&[0, 0xffff0000, 0x80402010, 0xff000000]);
        }
        scale_image(&source, &destination, 8, 8).unwrap();
        let pixels = unsafe { std::slice::from_raw_parts(destination.pixels, 64) };
        assert_eq!(pixels[0], 0);
        assert_eq!(pixels[7], 0xffff0000);
        assert_eq!(pixels[7 * 8], 0x80402010);
        assert_eq!(pixels[63], 0xff000000);
        scale_image(&source, &destination, 4, 4).unwrap();
        let pixels = unsafe { std::slice::from_raw_parts(destination.pixels, 32) };
        assert_eq!(pixels[0], 0);
        assert_eq!(pixels[3], 0xffff0000);
        assert_eq!(pixels[3 * 8], 0x80402010);
        assert_eq!(pixels[3 * 8 + 3], 0xff000000);
    }

    #[test]
    fn cursor_hotspot_remains_at_pointer_position_at_different_scales() {
        let point = POINT { x: -250, y: 120 };
        let hotspot = POINT { x: 8, y: 4 };
        for size in [[32, 32], [128, 128], [960, 960]] {
            let origin = cursor_origin(point, hotspot, [32, 32], size);
            assert_eq!(origin.x + 8 * size[0] / 32, point.x);
            assert_eq!(origin.y + 4 * size[1] / 32, point.y);
        }
    }

    #[test]
    fn cursor_alpha_preserves_colors_and_transparent_background() {
        assert_eq!(cursor_pixel(0, 0x00ffffff), 0);
        assert_eq!(cursor_pixel(0x003080ff, 0x003080ff), 0xff3080ff);
        assert_eq!(cursor_pixel(0, 0), 0xff000000);
        assert_eq!(cursor_pixel(0x00402010, 0x00bf9f8f), 0x80402010);
    }
}
