use crate::{
    catalog,
    library::{Book, isbn13},
};
use eframe::egui;
use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver, Sender},
    time::{Duration, Instant},
};

const FAIL: &str = "No se pudo cargar la portada de Open Library.";
const NONE: &str = "Open Library no tiene portada para este libro.";
// Open Library allows 100 cover requests by ISBN every five minutes. Requests by ID have no limit.
const ISBN_PAUSE: Duration = Duration::from_millis(3200);
const PARALLEL: usize = 3;
const KEEP: usize = 300;

enum Loaded {
    Image(egui::ColorImage),
    NotOnDisk,
    Failed(&'static str),
}

pub enum Cover {
    /// Not on this computer. It can be requested.
    Absent,
    Waiting,
    Ready(egui::TextureHandle),
    Failed(&'static str),
}

struct Item {
    cover: Cover,
    used: u64,
}

pub struct Covers {
    /// The user allows downloading the covers of the shelf.
    pub auto: bool,
    dir: Option<PathBuf>,
    items: HashMap<String, Item>,
    running: usize,
    last_isbn: Option<Instant>,
    tx: Sender<(String, Loaded)>,
    rx: Receiver<(String, Loaded)>,
}

impl Default for Covers {
    fn default() -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            auto: false,
            dir: None,
            items: HashMap::new(),
            running: 0,
            last_isbn: None,
            tx,
            rx,
        }
    }
}

pub fn key(book: &Book) -> Option<String> {
    if let Some(id) = book.cover_id.filter(|&id| id > 0) {
        Some(format!("id/{id}"))
    } else {
        isbn13(&book.isbn).ok().map(|code| format!("isbn/{code}"))
    }
}

fn decode(bytes: Vec<u8>) -> Result<egui::ColorImage, &'static str> {
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|_| FAIL)?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(2400);
    limits.max_image_height = Some(2400);
    reader.limits(limits);
    let rgb = reader.decode().map_err(|_| FAIL)?.into_rgb8();
    if rgb.width() < 4 || rgb.height() < 4 {
        return Err(FAIL);
    }
    Ok(egui::ColorImage::from_rgb(
        [rgb.width() as usize, rgb.height() as usize],
        rgb.as_raw(),
    ))
}

fn download(key: &str) -> Result<Vec<u8>, &'static str> {
    catalog::client()
        .get(format!(
            "https://covers.openlibrary.org/b/{key}-M.jpg?default=false"
        ))
        .call()
        .map_err(|e| match e {
            ureq::Error::StatusCode(404) => NONE,
            _ => FAIL,
        })?
        .body_mut()
        .with_config()
        .limit(3_000_000)
        .read_to_vec()
        .map_err(|_| FAIL)
}

// An empty file records that Open Library has no cover, so it is not requested again.
fn load(file: Option<&Path>, key: &str, online: bool) -> Loaded {
    if let Some(bytes) = file.and_then(|f| fs::read(f).ok()) {
        if bytes.is_empty() {
            return Loaded::Failed(NONE);
        }
        if let Ok(image) = decode(bytes) {
            return Loaded::Image(image);
        }
    }
    if !online {
        return Loaded::NotOnDisk;
    }
    let save = |bytes: &[u8]| {
        if let Some(file) = file {
            let _ = crate::store::atomic(file, bytes);
        }
    };
    match download(key).and_then(|bytes| Ok((decode(bytes.clone())?, bytes))) {
        Ok((image, bytes)) => {
            save(&bytes);
            Loaded::Image(image)
        }
        Err(message) => {
            if message == NONE {
                save(&[]);
            }
            Loaded::Failed(message)
        }
    }
}

impl Covers {
    pub fn init(&mut self, dir: PathBuf, auto: bool) {
        self.dir = fs::create_dir_all(&dir).is_ok().then_some(dir);
        self.auto = auto;
    }

    pub fn poll(&mut self, ctx: &egui::Context) {
        let now = ctx.cumulative_pass_nr();
        while let Ok((key, loaded)) = self.rx.try_recv() {
            self.running -= 1;
            let cover = match loaded {
                Loaded::Image(image) => {
                    Cover::Ready(ctx.load_texture(&key, image, egui::TextureOptions::LINEAR))
                }
                Loaded::NotOnDisk => Cover::Absent,
                Loaded::Failed(message) => Cover::Failed(message),
            };
            self.items.insert(key, Item { cover, used: now });
        }
        let ready = |item: &Item| matches!(item.cover, Cover::Ready(_));
        if self.items.values().filter(|i| ready(i)).count() > KEEP {
            self.items.retain(|_, i| !ready(i) || i.used + 60 > now);
        }
    }

    /// `online` allows a download. Without it only the copy on disk is used.
    pub fn get(&mut self, ctx: &egui::Context, book: &Book, online: bool) -> Option<&Cover> {
        let key = key(book)?;
        let now = ctx.cumulative_pass_nr();
        let start = match self.items.get(&key) {
            None => true,
            Some(item) => online && matches!(item.cover, Cover::Absent),
        };
        if start && self.running < PARALLEL {
            // The first pass over an item only looks at the disk.
            let online = online && self.items.contains_key(&key);
            let by_isbn = online && key.starts_with("isbn/");
            let wait = self
                .last_isbn
                .filter(|_| by_isbn)
                .and_then(|t| ISBN_PAUSE.checked_sub(t.elapsed()));
            if let Some(wait) = wait {
                ctx.request_repaint_after(wait);
            } else {
                if by_isbn {
                    self.last_isbn = Some(Instant::now());
                }
                self.running += 1;
                let file = self
                    .dir
                    .as_ref()
                    .map(|d| d.join(key.replace('/', "-") + ".jpg"));
                let (tx, ctx, name) = (self.tx.clone(), ctx.clone(), key.clone());
                std::thread::spawn(move || {
                    let loaded = load(file.as_deref(), &name, online);
                    let _ = tx.send((name, loaded));
                    ctx.request_repaint();
                });
                self.items.insert(
                    key.clone(),
                    Item {
                        cover: Cover::Waiting,
                        used: now,
                    },
                );
            }
        }
        let item = self.items.get_mut(&key)?;
        item.used = now;
        Some(&item.cover)
    }

    pub fn texture(
        &mut self,
        ctx: &egui::Context,
        book: &Book,
        online: bool,
    ) -> Option<egui::TextureHandle> {
        match self.get(ctx, book, online)? {
            Cover::Ready(texture) => Some(texture.clone()),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn uses_the_disk_and_remembers_missing_covers() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("isbn-1.jpg");
        assert!(matches!(
            load(Some(&file), "isbn/1", false),
            Loaded::NotOnDisk
        ));
        let mut png = std::io::Cursor::new(Vec::new());
        image::RgbImage::new(8, 12)
            .write_to(&mut png, image::ImageFormat::Png)
            .unwrap();
        fs::write(&file, png.into_inner()).unwrap();
        assert!(matches!(
            load(Some(&file), "isbn/1", false),
            Loaded::Image(_)
        ));
        fs::write(&file, []).unwrap();
        assert!(matches!(
            load(Some(&file), "isbn/1", true),
            Loaded::Failed(NONE)
        ));
    }
    #[test]
    #[ignore = "Consulta la API de portadas"]
    fn live_cover() {
        let Loaded::Image(image) = load(None, "id/7382591", true) else {
            panic!("Sin portada")
        };
        assert!(image.resolution()[0] > 30);
    }
}
