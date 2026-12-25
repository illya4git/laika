//! Takes a picture of the screen without showing anything.

use tauri::ipc::Response;

/// Returns a PNG of the screen that the mouse is on. Laika isn't in it while it's hidden from
/// capture.
#[tauri::command(async)]
pub fn screenshot() -> Result<Response, String> {
    system::capture()
        .map(Response::new)
        .map_err(|e| format!("can't take a screenshot: {e}"))
}

#[cfg(windows)]
mod system {
    use std::{ffi::c_void, io, mem::size_of};

    use windows::Win32::{
        Foundation::POINT,
        Graphics::Gdi::{
            BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC,
            GetDIBits, GetMonitorInfoW, MonitorFromPoint, ReleaseDC, SelectObject, BITMAPINFO,
            BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HDC, MONITORINFO, MONITOR_DEFAULTTONEAREST,
            SRCCOPY,
        },
        UI::WindowsAndMessaging::GetCursorPos,
    };

    pub fn capture() -> io::Result<Vec<u8>> {
        let mut mouse = POINT::default();
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        unsafe {
            GetCursorPos(&mut mouse)?;
            let monitor = MonitorFromPoint(mouse, MONITOR_DEFAULTTONEAREST);
            GetMonitorInfoW(monitor, &mut info).ok()?;
        }
        let area = info.rcMonitor;
        let (width, height) = (area.right - area.left, area.bottom - area.top);
        let pixels = unsafe {
            let screen = GetDC(None);
            let pixels = copy(screen, area.left, area.top, width, height);
            ReleaseDC(None, screen);
            pixels?
        };
        encode(&pixels, width as u32, height as u32)
    }

    /// Four bytes per pixel, in the order blue, green, red and unused, from the top row down.
    unsafe fn copy(screen: HDC, x: i32, y: i32, width: i32, height: i32) -> io::Result<Vec<u8>> {
        let mut pixels = vec![0; width as usize * height as usize * 4];
        let mut format = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                // Negative means from the top down.
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let memory = CreateCompatibleDC(Some(screen));
        let bitmap = CreateCompatibleBitmap(screen, width, height);
        let before = SelectObject(memory, bitmap.into());
        let copied = BitBlt(memory, 0, 0, width, height, Some(screen), x, y, SRCCOPY);
        // A bitmap can't be read while it's selected.
        SelectObject(memory, before);
        let rows = GetDIBits(
            memory,
            bitmap,
            0,
            height as u32,
            Some(pixels.as_mut_ptr().cast::<c_void>()),
            &mut format,
            DIB_RGB_COLORS,
        );
        let _ = DeleteObject(bitmap.into());
        let _ = DeleteDC(memory);
        copied?;
        if rows != height {
            return Err(io::Error::other("Windows didn't return the picture"));
        }
        Ok(pixels)
    }

    fn encode(pixels: &[u8], width: u32, height: u32) -> io::Result<Vec<u8>> {
        let rgb: Vec<u8> = pixels
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|p| [p[2], p[1], p[0]])
            .collect();
        let mut file = Vec::new();
        let mut encoder = png::Encoder::new(&mut file, width, height);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_compression(png::Compression::Fast);
        let mut writer = encoder.write_header()?;
        writer.write_image_data(&rgb)?;
        writer.finish()?;
        Ok(file)
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn keeps_colours_and_rows_in_order() {
            // Red and green above blue and white.
            let pixels = [
                [0, 0, 255, 0],
                [0, 255, 0, 0],
                [255, 0, 0, 0],
                [255, 255, 255, 0],
            ];
            let file = encode(&pixels.concat(), 2, 2).unwrap();
            let mut reader = png::Decoder::new(io::Cursor::new(file))
                .read_info()
                .unwrap();
            let mut rgb = [0; 12];
            reader.next_frame(&mut rgb).unwrap();
            assert_eq!(rgb, [255, 0, 0, 0, 255, 0, 0, 0, 255, 255, 255, 255]);
        }

        /// The picture stays in memory.
        #[test]
        #[ignore = "needs a desktop"]
        fn captures_the_screen() {
            let start = std::time::Instant::now();
            let file = capture().unwrap();
            let took = start.elapsed();
            let mut reader = png::Decoder::new(io::Cursor::new(&file))
                .read_info()
                .unwrap();
            let mut rgb = vec![0; reader.output_buffer_size().unwrap()];
            let info = reader.next_frame(&mut rgb).unwrap();
            println!(
                "{}x{}, {} KB in {took:.0?}",
                info.width,
                info.height,
                file.len() / 1024
            );
            assert!(rgb.iter().any(|&v| v != rgb[0]), "only one colour");
        }
    }
}

#[cfg(not(windows))]
mod system {
    use std::io;

    pub fn capture() -> io::Result<Vec<u8>> {
        Err(io::ErrorKind::Unsupported.into())
    }
}
