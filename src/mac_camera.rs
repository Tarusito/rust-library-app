use super::*;
use std::ffi::c_void;

unsafe extern "C" {
    fn book_camera_request_permission();
    fn book_camera_open(error: *mut i32) -> *mut c_void;
    fn book_camera_frame(
        handle: *mut c_void,
        rgb: *mut u8,
        width: usize,
        height: usize,
        code: *mut u8,
    ) -> i32;
    fn book_camera_close(handle: *mut c_void);
}

struct Session(*mut c_void);

impl Drop for Session {
    fn drop(&mut self) {
        // SAFETY: this worker owns the retained handle and releases it exactly once.
        unsafe { book_camera_close(self.0) };
    }
}

impl Session {
    fn open(tx: &SyncSender<Event>) -> Result<Self, &'static str> {
        // SAFETY: blocking permission prompt on this worker, no shared buffers.
        unsafe { book_camera_request_permission() };
        // The user may have left the scanner while the dialog was open.
        tx.send(Event::Opening).map_err(|_| NO_CAMERA)?;
        let mut error = 0;
        // SAFETY: the error output is writable for the duration of this call.
        let handle = unsafe { book_camera_open(&mut error) };
        if handle.is_null() {
            return Err(match error {
                1 => {
                    "Permite el acceso en Ajustes del Sistema → Privacidad y seguridad → Cámara. Si usas cargo run, revisa el permiso de Terminal."
                }
                2 => "No hay una cámara disponible. Conecta una cámara y vuelve a intentarlo.",
                _ => NO_CAMERA,
            });
        }
        Ok(Self(handle))
    }

    fn next(&self) -> Result<Option<(egui::ColorImage, Option<String>)>, &'static str> {
        const W: usize = 480;
        const H: usize = 270;
        let mut rgb = vec![0; W * H * 3];
        let mut code = [0; 13];
        // SAFETY: the session is live, both output slices have the sizes required
        // by camera.m, and the native call never retains their pointers.
        match unsafe { book_camera_frame(self.0, rgb.as_mut_ptr(), W, H, code.as_mut_ptr()) } {
            0 => Ok(None),
            1 => {
                let isbn = std::str::from_utf8(&code).ok().and_then(|s| isbn13(s).ok());
                Ok(Some((egui::ColorImage::from_rgb([W, H], &rgb), isbn)))
            }
            _ => Err(NO_CAMERA),
        }
    }
}

pub fn camera(ctx: egui::Context) -> Receiver<Event> {
    let (tx, rx) = mpsc::sync_channel(1);
    thread::spawn(move || {
        let result = capture(&tx, &ctx);
        let _ = tx.send(Event::Done(result));
        ctx.request_repaint();
    });
    rx
}

fn capture(tx: &SyncSender<Event>, ctx: &egui::Context) -> Result<String, &'static str> {
    let session = Session::open(tx)?;
    let start = Instant::now();
    let mut last_frame = start;
    while start.elapsed() < Duration::from_secs(60) {
        let event = match session.next()? {
            Some((_, Some(code))) => return Ok(code),
            Some((preview, None)) => {
                last_frame = Instant::now();
                Event::Preview(preview)
            }
            None if last_frame.elapsed() > Duration::from_secs(8) => return Err(NO_CAMERA),
            None => Event::Opening,
        };
        match tx.try_send(event) {
            Err(mpsc::TrySendError::Disconnected(_)) => return Err(NO_CAMERA),
            Ok(()) | Err(mpsc::TrySendError::Full(_)) => ctx.request_repaint(),
        }
        thread::sleep(Duration::from_millis(55));
    }
    Err(NO_CODE)
}

#[test]
#[ignore = "Enciende la cámara física. Ejecutar solo con permiso explícito."]
fn physical_preview() {
    let (tx, _rx) = mpsc::sync_channel(1);
    let session = Session::open(&tx).unwrap();
    let start = Instant::now();
    let mut count = 0;
    while start.elapsed() < Duration::from_secs(6) {
        if let Some((image, _)) = session.next().unwrap() {
            assert_eq!(image.resolution(), [480, 270]);
            count += 1;
            if count == 5 {
                return;
            }
        }
        thread::sleep(Duration::from_millis(100));
    }
    panic!("No se recibieron cinco fotogramas");
}
