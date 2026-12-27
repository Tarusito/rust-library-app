use crate::library::isbn13;
use eframe::egui;
use image::{GrayImage, ImageReader};
#[cfg(windows)]
use nokhwa::{
    Camera,
    pixel_format::RgbFormat,
    utils::{CameraIndex, RequestedFormat, RequestedFormatType, Resolution},
};
use rxing::{BarcodeFormat, helpers};
use std::{
    path::Path,
    sync::mpsc::{self, Receiver, SyncSender},
    thread,
    time::{Duration, Instant},
};

const NO_CAMERA: &str = "No se pudo usar la cámara. Revisa los permisos o abre una foto.";
const NO_CODE: &str =
    "No se detectó un ISBN. Prueba otra foto con el código completo y bien enfocado.";
const BAD_IMAGE: &str =
    "No se pudo abrir la imagen. Usa una foto JPG, PNG o WebP de hasta 32 megapíxeles.";

fn decode(gray: &GrayImage) -> Result<String, &'static str> {
    let code = helpers::detect_in_luma_slice(
        gray.as_raw(),
        gray.width(),
        gray.height(),
        Some(BarcodeFormat::EAN_13),
    )
    .map_err(|_| NO_CODE)?;
    isbn13(code.getText()).map_err(|_| "El código leído no corresponde al ISBN de un libro.")
}

// Decode at full horizontal resolution. Sample across the frame so the
// decoder sees bars even when the ISBN is not exactly in the centre.
fn scan_lines(data: &[u8], w: usize, h: usize) -> Option<String> {
    if w < 95 || h < 8 || data.len() != w.checked_mul(h)? {
        return None;
    }
    let n = 48.min(h);
    let mut rows = Vec::with_capacity(n * w);
    for line in 0..n {
        let start = ((2 * line + 1) * h / (2 * n)) * w;
        rows.extend_from_slice(&data[start..start + w]);
    }
    let read = |pixels: &[u8]| {
        let item =
            helpers::detect_in_luma_slice(pixels, w as u32, n as u32, Some(BarcodeFormat::EAN_13))
                .ok()?;
        isbn13(item.getText()).ok()
    };
    if let Some(code) = read(&rows) {
        return Some(code);
    }
    // A locally adaptive threshold reduces glare and boosts blurred bars.
    let mut out = rows.clone();
    for (row, dst) in rows.chunks_exact(w).zip(out.chunks_exact_mut(w)) {
        let mut sum: i32 = row[..15].iter().map(|&v| i32::from(v)).sum();
        for x in 7..w - 7 {
            let contrast = i32::from(row[x]) * 15 - sum;
            dst[x] = if contrast < -45 { 0 } else { 255 };
            if x + 8 < w {
                sum += i32::from(row[x + 8]) - i32::from(row[x - 7]);
            }
        }
    }
    read(&out)
}

pub fn photo(path: &Path) -> Result<String, &'static str> {
    let reader = || ImageReader::open(path).map_err(|_| BAD_IMAGE);
    let (width, height) = reader()?.into_dimensions().map_err(|_| BAD_IMAGE)?;
    if width.saturating_mul(height) > 32_000_000 || width.max(height) > 12000 {
        return Err(BAD_IMAGE);
    }
    let image = reader()?.decode().map_err(|_| BAD_IMAGE)?;
    let gray = if width.max(height) > 2400 {
        image.thumbnail(2400, 2400).into_luma8()
    } else {
        image.into_luma8()
    };
    decode(&gray)
        .or_else(|_| {
            scan_lines(&gray, gray.width() as usize, gray.height() as usize).ok_or(NO_CODE)
        })
        .or_else(|_| decode(&image::imageops::rotate90(&gray)))
}

pub enum Event {
    Opening,
    Preview(egui::ColorImage),
    Done(Result<String, &'static str>),
}

#[cfg(target_os = "macos")]
#[path = "mac_camera.rs"]
mod mac_camera;
#[cfg(target_os = "macos")]
pub use mac_camera::camera;

#[cfg(windows)]
pub fn camera(ctx: egui::Context) -> Receiver<Event> {
    let (tx, rx) = mpsc::sync_channel(1);
    let (permission, granted) = mpsc::channel();
    nokhwa::nokhwa_initialize(move |ok| {
        let _ = permission.send(ok);
    });
    thread::spawn(move || {
        let result = match granted.recv_timeout(Duration::from_secs(60)) {
            Ok(true) if tx.send(Event::Opening).is_ok() => {
                ctx.request_repaint();
                capture(&tx, &ctx)
            }
            _ => Err(NO_CAMERA),
        };
        let _ = tx.send(Event::Done(result));
        ctx.request_repaint();
    });
    rx
}

#[cfg(windows)]
fn capture(tx: &SyncSender<Event>, ctx: &egui::Context) -> Result<String, &'static str> {
    let mut camera = [
        RequestedFormatType::HighestResolution(Resolution::new(1280, 720)),
        RequestedFormatType::HighestResolution(Resolution::new(640, 480)),
        RequestedFormatType::None,
    ]
    .into_iter()
    .find_map(|format| {
        Camera::new(
            CameraIndex::Index(0),
            RequestedFormat::new::<RgbFormat>(format),
        )
        .ok()
    })
    .ok_or(NO_CAMERA)?;
    camera.open_stream().map_err(|_| NO_CAMERA)?;
    let start = Instant::now();
    loop {
        if start.elapsed() > Duration::from_secs(60) {
            return Err(NO_CODE);
        }
        let frame = camera.frame().map_err(|_| NO_CAMERA)?;
        let rgb = frame.decode_image::<RgbFormat>().map_err(|_| NO_CAMERA)?;
        let preview = image::imageops::thumbnail(&rgb, 480, 270);
        let size = [preview.width() as usize, preview.height() as usize];
        let image = egui::ColorImage::from_rgb(size, preview.as_raw());
        if matches!(
            tx.try_send(Event::Preview(image)),
            Err(mpsc::TrySendError::Disconnected(_))
        ) {
            return Err(NO_CAMERA);
        }
        ctx.request_repaint();
        let gray = image::imageops::grayscale(&rgb);
        if let Ok(code) = decode(&gray).or_else(|_| decode(&image::imageops::rotate90(&gray))) {
            return Ok(code);
        }
        thread::sleep(Duration::from_millis(55));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_book_barcode_and_rejects_blank_images() {
        // EAN-13, including the start, middle and end guards.
        let modules = b"10101110110001001010011101111010100111010111101010101110011100101010000110011010011101000100101";
        let barcode = GrayImage::from_fn(476, 160, |x, _| {
            let ink = (x / 4)
                .checked_sub(12)
                .and_then(|i| modules.get(i as usize))
                == Some(&b'1');
            image::Luma([if ink { 0 } else { 255 }])
        });
        assert_eq!(decode(&barcode).unwrap(), "9780306406157");
        assert_eq!(
            scan_lines(&barcode, 476, 160).as_deref(),
            Some("9780306406157")
        );
        let mut frame = GrayImage::from_pixel(1920, 1080, image::Luma([192]));
        let blurred = image::imageops::blur(&barcode, 1.3);
        image::imageops::replace(&mut frame, &blurred, 645, 710);
        assert_eq!(
            scan_lines(&frame, 1920, 1080).as_deref(),
            Some("9780306406157")
        );
        assert!(scan_lines(&[70; 1024], 128, 8).is_none());
        assert!(decode(&GrayImage::new(400, 200)).is_err());
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("photo.jpg");
        image::imageops::rotate90(&barcode).save(&path).unwrap();
        assert_eq!(photo(&path).unwrap(), "9780306406157");
    }
}
