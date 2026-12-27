use crate::{local::Index, store::Store};
use eframe::egui;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    sync::mpsc::{self, Receiver},
    time::{Duration, Instant},
};
type Response<T> = Result<T, &'static str>;
const AUTH: &str = "Revisa la cuenta de escritorio, la contraseña y el proyecto.";
const NETWORK: &str = "Firebase no responde. Se reintentará en un minuto.";
const ACCESS: &str = "Acceso denegado. Revisa las reglas y el UID de escritorio.";
const VAULT: &str = "No se pudo acceder al almacén de credenciales. Inicia sesión de nuevo.";
const CONFLICT: &str = "La nube tiene otra versión. No se sobrescribió. Usa el ordenador principal o restaura su última copia.";

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Config {
    api_key: String,
    database_url: String,
    writer: String,
}
impl Config {
    fn valid(&self) -> bool {
        let Some(host) = self.database_url.strip_prefix("https://") else {
            return false;
        };
        (host.ends_with(".firebaseio.com") || host.ends_with(".firebasedatabase.app"))
            && host
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b".-".contains(&c))
            && self.api_key.len() > 12
            && self
                .api_key
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"-_".contains(&c))
            && !self.writer.is_empty()
    }
    fn entry(&self) -> Response<keyring::Entry> {
        keyring::Entry::new(
            "Mi biblioteca Firebase",
            &format!("{}-{}", self.database_url, self.writer),
        )
        .map_err(|_| VAULT)
    }
}
#[derive(Default, Serialize, Deserialize)]
struct Checkpoint {
    rev: u64,
    digest: String,
    hashes: BTreeMap<String, String>,
}
type Books = BTreeMap<String, Value>;

fn fingerprint(bytes: &[u8]) -> String {
    blake3::hash(bytes).to_hex().to_string()
}
fn catalog(index: &Index) -> Books {
    let mut books = Books::new();
    for (i, r) in index.items.iter().enumerate() {
        let b = &r.book;
        let key = if r.saved.is_none() {
            format!("a{}", b.local_id.unwrap_or(i as u64))
        } else {
            format!(
                "m{}",
                fingerprint(format!("{}|{}|{}", b.title, b.author, b.isbn).as_bytes())
            )
        };
        let key = if books.contains_key(&key) {
            format!("{key}_{i}")
        } else {
            key
        };
        let field = |k: &str| b.fields.get(k).map(String::as_str).unwrap_or("");
        books.insert(key,json!({"title":b.title,"author":b.author,"publisher":b.publisher,"year":b.year,
            "isbn":b.isbn,"read":b.read,"collection":field("Colección"),"code":field("CódigoEjemplar"),
            "location":field("Ubicación"),"shelf":field("Signatura"),"subtitle":field("Subtitulo"),
            "edition":field("Edición"),"cover":b.cover_id,"language":field("Lengua")}));
    }
    books
}
fn prepare(mut books: Books, previous: &Checkpoint) -> (Checkpoint, Value) {
    let hashes: BTreeMap<_, _> = books
        .iter()
        .map(|(k, v)| (k.clone(), fingerprint(v.to_string().as_bytes())))
        .collect();
    let digest = fingerprint(&serde_json::to_vec(&hashes).unwrap());
    let rev = previous.rev + 1;
    let mut patch = json!({"head":{"rev":rev,"digest":digest,"count":books.len(),"updated":{".sv":"timestamp"}}});
    for (key, hash) in &hashes {
        if previous.hashes.get(key) != Some(hash) {
            let mut item = books.remove(key).unwrap();
            item["rev"] = json!(rev);
            patch[format!("items/{key}")] = item;
        }
    }
    for key in previous.hashes.keys() {
        if !hashes.contains_key(key) {
            patch[format!("items/{key}")] = json!({"deleted":true,"rev":rev});
        }
    }
    (
        Checkpoint {
            rev,
            digest,
            hashes,
        },
        patch,
    )
}
fn network_error(e: ureq::Error) -> &'static str {
    match e {
        ureq::Error::StatusCode(400..=499) => ACCESS,
        _ => NETWORK,
    }
}
fn agent() -> ureq::Agent {
    use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
    ureq::Agent::config_builder()
        .max_redirects(0)
        .timeout_global(Some(Duration::from_secs(40)))
        .tls_config(
            TlsConfig::builder()
                .provider(TlsProvider::NativeTls)
                .root_certs(RootCerts::PlatformVerifier)
                .build(),
        )
        .build()
        .into()
}
enum Credentials {
    Password(String, String),
    Refresh(String),
}

fn exchange(
    agent: &ureq::Agent,
    config: &Config,
    credentials: Credentials,
) -> Response<(String, String)> {
    #[cfg(test)]
    const BASE: &str = "http://127.0.0.1:19099/";
    #[cfg(not(test))]
    const BASE: &str = "https://";
    let response = match credentials {
        Credentials::Password(email, password) => agent
            .post(format!(
                "{BASE}identitytoolkit.googleapis.com/v1/accounts:signInWithPassword"
            ))
            .query("key", &config.api_key)
            .send_json(json!({"email":email.trim(),"password":password,"returnSecureToken":true})),
        Credentials::Refresh(refresh) => agent
            .post(format!("{BASE}securetoken.googleapis.com/v1/token"))
            .query("key", &config.api_key)
            .send_form([
                ("grant_type", "refresh_token"),
                ("refresh_token", refresh.as_str()),
            ]),
    };
    let data: Value = response
        .map_err(|e| {
            if network_error(e) == ACCESS {
                AUTH
            } else {
                NETWORK
            }
        })?
        .body_mut()
        .read_json()
        .map_err(|_| AUTH)?;
    let value = |k: &str, alt: &str| data[k].as_str().or_else(|| data[alt].as_str()).ok_or(AUTH);
    if value("localId", "user_id")? != config.writer {
        return Err(AUTH);
    }
    Ok((
        value("idToken", "id_token")?.into(),
        value("refreshToken", "refresh_token")?.into(),
    ))
}
fn session(
    agent: &ureq::Agent,
    config: &Config,
    login: Option<(String, String)>,
) -> Response<String> {
    if !config.valid() {
        return Err(AUTH);
    }
    let entry = config.entry()?;
    let credentials = match login {
        Some((email, password)) => Credentials::Password(email, password),
        None => Credentials::Refresh(entry.get_password().map_err(|_| VAULT)?),
    };
    let (token, refresh) = exchange(agent, config, credentials)?;
    if entry.get_password().ok().as_deref() != Some(refresh.as_str()) {
        entry.set_password(&refresh).map_err(|_| VAULT)?;
    }
    Ok(token)
}

fn publish(
    agent: &ureq::Agent,
    base: &str,
    token: &str,
    books: Books,
    old: Checkpoint,
) -> Response<Checkpoint> {
    let remote: Value = agent
        .get(format!("{base}/catalog/head.json"))
        .query("auth", token)
        .call()
        .map_err(network_error)?
        .body_mut()
        .read_json()
        .map_err(|_| NETWORK)?;
    let (mut current, patch) = prepare(books, &old);
    if remote["digest"] == current.digest {
        current.rev = remote["rev"].as_u64().ok_or(CONFLICT)?;
        return Ok(current);
    }
    if !(remote.is_null() && old.rev == 0)
        && (remote["digest"] != old.digest || remote["rev"] != old.rev)
    {
        return Err(CONFLICT);
    }
    if current.hashes.is_empty() && old.hashes.is_empty() {
        return Err("La biblioteca está vacía. Se conserva la copia online.");
    }
    agent
        .patch(format!("{base}/catalog.json"))
        .query("auth", token)
        .query("print", "silent")
        .send_json(patch)
        .map_err(network_error)?;
    Ok(current)
}

type Job = Receiver<Response<(Checkpoint, Config, i64)>>;
#[derive(Default)]
pub struct Cloud {
    pub open: bool,
    config: Option<Config>,
    draft: Option<Config>,
    email: String,
    password: String,
    job: Option<Job>,
    next: Option<Instant>,
    pub status: String,
    active: bool,
}
impl Cloud {
    pub fn init(&mut self, db: &Store) {
        self.config = db
            .sync_value("config")
            .ok()
            .flatten()
            .and_then(|v| serde_json::from_str::<Config>(&v).ok())
            .filter(Config::valid);
        self.active = self.config.is_some();
        self.changed();
    }
    pub fn changed(&mut self) {
        if self.active {
            self.next = Some(Instant::now() + Duration::from_secs(2));
        }
    }
    fn start(
        &mut self,
        db: &Store,
        index: &Index,
        config: Config,
        login: Option<(String, String)>,
    ) {
        self.next = None;
        let key = format!("checkpoint:{}", config.database_url);
        let old = match db.sync_value(&key) {
            Ok(None) => Checkpoint::default(),
            Ok(Some(s)) => match serde_json::from_str(&s) {
                Ok(c) => c,
                Err(_) => {
                    self.status = CONFLICT.into();
                    return;
                }
            },
            _ => {
                self.status = CONFLICT.into();
                return;
            }
        };
        if !db.is_current() {
            self.active = false;
            self.status =
                "La biblioteca cambió en otra ventana. Vuelve a abrir la aplicación.".into();
            return;
        }
        let books = catalog(index);
        let revision = db.revision;
        let (tx, rx) = mpsc::channel();
        self.job = Some(rx);
        self.status = "Sincronizando…".into();
        self.next = None;
        std::thread::spawn(move || {
            let http = agent();
            let result = session(&http, &config, login)
                .and_then(|token| publish(&http, &config.database_url, &token, books, old));
            let _ = tx.send(result.map(|v| (v, config, revision)));
        });
    }
    pub fn tick(&mut self, ctx: &egui::Context, db: &Store, index: &Index) {
        if let Some(rx) = &self.job {
            let result = match rx.try_recv() {
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(Duration::from_millis(150));
                    return;
                }
                Err(_) => Err(NETWORK),
                Ok(r) => r,
            };
            self.job = None;
            match result {
                Ok((checkpoint, cfg, revision)) => {
                    if db
                        .put_sync(
                            &format!("checkpoint:{}", cfg.database_url),
                            &serde_json::to_string(&checkpoint).unwrap(),
                        )
                        .is_err()
                        || db
                            .put_sync("config", &serde_json::to_string(&cfg).unwrap())
                            .is_err()
                    {
                        self.status = "No se pudo guardar la configuración local.".into();
                        return;
                    }
                    self.config = Some(cfg);
                    self.active = true;
                    self.draft = None;
                    self.status = format!("Sincronizado · {} ejemplares", checkpoint.hashes.len());
                    if revision != db.revision {
                        self.changed();
                    }
                }
                Err(message) => {
                    self.status = message.into();
                    self.next = None;
                    if message == NETWORK && self.active {
                        self.next = Some(Instant::now() + Duration::from_secs(60));
                    } else {
                        self.active = false;
                    }
                }
            }
        }
        if let Some(at) = self.next {
            if at <= Instant::now() {
                if let Some(config) = self.config.clone() {
                    self.start(db, index, config, None);
                }
                ctx.request_repaint();
            } else {
                ctx.request_repaint_after(at - Instant::now().min(at));
            }
        }
        if !self.open {
            return;
        }
        let mut open = true;
        egui::Window::new("Sincronización con el móvil").open(&mut open).collapsible(false).default_width(390.).show(ctx,|ui|{
            ui.label("Este ordenador publica la biblioteca. El móvil solo consulta el catálogo. Las notas y los importes permanecen en el equipo.");
            if !self.status.is_empty(){ui.label(&self.status);}
            if self.job.is_some(){ui.spinner();return;}
            if let Some(c)=self.config.clone(){
                ui.label(&c.database_url);
                if ui.button("Sincronizar ahora").clicked(){self.active=true;self.next=Some(Instant::now());ctx.request_repaint();}
                if ui.button("Desconectar este equipo").clicked(){
                    self.active=false;self.next=None;
                    if db.put_sync("config","").is_ok(){
                        self.config=None;
                        self.status=match c.entry().and_then(|e|e.delete_credential().map_err(|_|VAULT)){
                            Ok(())=>"Desconectado. Se conserva la copia remota.",
                            Err(_)=>"Desconectado. Revisa la credencial de Firebase en el llavero."
                        }.into();
                    }
                }
            }
            ui.separator();
            if ui.button("Elegir sync-config.json").clicked() && let Some(p)=rfd::FileDialog::new().add_filter("Configuración",&["json"]).pick_file(){
                self.draft=std::fs::read(p).ok().and_then(|v|serde_json::from_slice::<Config>(&v).ok()).filter(Config::valid);
                if self.draft.is_none(){self.status="Configuración inválida.".into();}
            }
            if let Some(config)=self.draft.clone().or_else(||self.config.clone()){
                ui.label(format!("Destino · {}",config.database_url));
                ui.add(egui::TextEdit::singleline(&mut self.email).hint_text("Correo de escritorio"));
                ui.add(egui::TextEdit::singleline(&mut self.password).password(true).hint_text("Contraseña"));
                if ui.add_enabled(!self.email.is_empty()&&!self.password.is_empty(),egui::Button::new("Conectar y sincronizar")).clicked(){
                    let login=(self.email.clone(),std::mem::take(&mut self.password));
                    self.start(db,index,config,Some(login));ctx.request_repaint();
                }
            }else{ui.label("Genera el archivo en la configuración inicial de Firebase.");}
        });
        self.open = open;
        if !open {
            self.password.clear();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::Library;
    fn test_index() -> Index {
        Index::from_rows("catalogo.json".as_ref(),vec![
          json!({"ID":1,"Titulo":"El árbol de las palabras","Autor":"Ana Díaz","Editorial":"Sur","ISBN":"0306406152","Notas":"dato privado","CódigoEjemplar":"AB-102","Ubicación":"Sala 3"}),
          json!({"ID":2,"Titulo":"Viaje al mar","Autor":"María Luz","Editorial":"Bosque","Año":"2018"}),
          json!({"ID":3,"Titulo":"Las islas","Autor":"Raúl Torres","Año":"2004"})
        ]).unwrap()
    }
    #[test]
    #[ignore = "Necesita un catálogo ABIES local. No envía datos"]
    fn measure_linked_catalog() {
        let index = Index::restore().unwrap();
        assert!(index.len() > 0);
        let (first, patch) = prepare(catalog(&index), &Checkpoint::default());
        assert_eq!(first.hashes.len(), index.len());
        println!(
            "{} registros, {} bytes de envío inicial",
            index.len(),
            serde_json::to_vec(&patch).unwrap().len()
        );
    }
    #[test]
    fn delta_excludes_private_data_and_keeps_deletions() {
        let mut index = test_index();
        let (old, first) = prepare(catalog(&index), &Checkpoint::default());
        assert!(!first.to_string().contains("dato privado"));
        index.set_read(&mut Library::default(), 0, true);
        index.items.pop();
        let (_, patch) = prepare(catalog(&index), &old);
        assert!(patch.get("items/a2").is_none());
        assert_eq!(patch["items/a3"]["deleted"], true);
        assert_eq!(patch["items/a1"]["read"], true);
    }
    #[test]
    #[ignore = "Necesita los emuladores locales y un usuario de prueba"]
    fn emulator_publish() {
        let config = Config {
            api_key: "demo".into(),
            database_url: "http://127.0.0.1:19000".into(),
            writer: std::env::var("TEST_WRITER").unwrap(),
        };
        let base = "http://127.0.0.1:19000";
        let agent = agent();
        let login = Credentials::Password(
            std::env::var("TEST_EMAIL").unwrap(),
            std::env::var("TEST_PASSWORD").unwrap(),
        );
        let (_, refresh) = exchange(&agent, &config, login).unwrap();
        let (token, _) = exchange(&agent, &config, Credentials::Refresh(refresh)).unwrap();
        let mut index = test_index();
        let first = publish(&agent, base, &token, catalog(&index), Checkpoint::default()).unwrap();
        assert_eq!(first.rev, 1);
        index.set_read(&mut Library::default(), 0, true);
        index.items.pop();
        let second = publish(&agent, base, &token, catalog(&index), first).unwrap();
        assert_eq!(second.rev, 2);
        let same = publish(&agent, base, &token, catalog(&index), second).unwrap();
        assert_eq!(same.rev, 2);
        assert!(
            publish(
                &agent,
                base,
                &token,
                catalog(&test_index()),
                Checkpoint::default()
            )
            .is_err()
        );
    }
}
