//! Paquete `.sfpack`: todo lo necesario para dejar SignalFrame igual en otro PC.
//!
//! Es un ZIP con `manifest.json`, la configuración (`config.json`, o `config.bin`
//! cifrado con contraseña) y los archivos que usan las escenas y los sonidos. En
//! la configuración, las rutas de esos archivos son `pack:…` y al importar pasan
//! a la carpeta donde se han extraído.
//!
//! Un paquete puede venir de cualquiera: al abrirlo no se confía en sus nombres,
//! sus tamaños ni sus rutas.

use crate::config::{Config, ExtraAudioKind, SourceKind};
use crate::engine::devices::{self, DeviceInfo};
use crate::i18n::tr;
use anyhow::{Context, Result, bail};
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeSet, HashMap};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

pub const EXTENSION: &str = "sfpack";
/// Versión del formato. Una app sólo abre las que conoce.
const FORMAT: u32 = 1;
/// Marca de una ruta que está dentro del paquete.
const SCHEME: &str = "pack:";
const MANIFEST: &str = "manifest.json";
const CONFIG: &str = "config.json";
const LOCKED_CONFIG: &str = "config.bin";
/// La configuración es texto: una mayor que esto no es de SignalFrame.
const MAX_CONFIG: u64 = 64 << 20;
const MAX_ENTRIES: usize = 20_000;
/// Archivos que se siguen desde una página local.
const MAX_PAGE_FILES: usize = 2_000;
/// Lo más que se lee de un archivo de texto en busca de otros.
const MAX_PAGE_TEXT: u64 = 8 << 20;
const SALT: usize = 16;
const NONCE: usize = 24;
const AAD: &[u8] = b"signalframe-sfpack-1";
pub const MIN_PASSWORD: usize = 8;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Manifest {
    format: u32,
    app: String,
    created: String,
    locked: bool,
}

/// Lo que va en `config.json` o `config.bin`.
#[derive(Serialize, Deserialize)]
struct Contents {
    config: Value,
    #[serde(default)]
    devices: Devices,
}

/// Nombres de los dispositivos: sus ids no sirven en otro PC.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Devices {
    pub cameras: Vec<Named>,
    pub microphones: Vec<Named>,
    pub displays: Vec<Screen>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Named {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Screen {
    pub id: u32,
    pub uuid: String,
    pub width: u32,
    pub height: u32,
}

impl Devices {
    /// Los de este equipo; la pantalla principal, primero. Puede tardar.
    pub fn connected() -> Self {
        let named = |list: Vec<DeviceInfo>| list.into_iter().map(|d| Named { id: d.id, name: d.name }).collect();
        let mut displays = platform::draw::displays();
        displays.sort_by_key(|d| !d.primary);
        let displays = displays.into_iter().map(|d| Screen {
            id: d.id,
            uuid: platform::draw::display_uuid(d.id),
            width: d.width,
            height: d.height,
        });
        Self {
            cameras: named(devices::list_cameras()),
            microphones: named(devices::list_microphones()),
            displays: displays.collect(),
        }
    }

    /// Sólo los que usa `config`.
    fn used_by(&self, config: &Config) -> Self {
        let mut mics: BTreeSet<&str> = config.audio.mic_device.iter().map(String::as_str).collect();
        mics.extend(config.audio.extras.iter().filter_map(|e| match &e.kind {
            ExtraAudioKind::Device { device } => Some(device.as_str()),
            ExtraAudioKind::App { .. } => None,
        }));
        let kinds = || config.scenes.iter().flat_map(|s| &s.sources).map(|s| &s.kind);
        let camera = |id: &str| kinds().any(|k| matches!(k, SourceKind::Camera { device_id } if device_id == id));
        let display = |screen: &Screen| {
            kinds().any(|k| match k {
                SourceKind::Display { display_id, uuid, .. } => {
                    uuid.as_ref().map_or(*display_id == screen.id, |uuid| uuid.eq_ignore_ascii_case(&screen.uuid))
                }
                _ => false,
            })
        };
        Self {
            cameras: self.cameras.iter().filter(|d| camera(&d.id)).cloned().collect(),
            microphones: self.microphones.iter().filter(|d| mics.contains(d.id.as_str())).cloned().collect(),
            displays: self.displays.iter().filter(|d| display(d)).cloned().collect(),
        }
    }
}

// ---------- Rutas de la configuración ----------

#[derive(Clone, Copy, PartialEq, Eq)]
enum Asset {
    File,
    Page,
}

/// Todas las rutas de archivos de la configuración, con el nombre de lo que las usa.
fn for_each_asset(config: &mut Config, mut f: impl FnMut(Asset, &str, &mut String) -> Result<()>) -> Result<()> {
    for source in config.scenes.iter_mut().flat_map(|s| s.sources.iter_mut()) {
        match &mut source.kind {
            SourceKind::Image { path } | SourceKind::Video { path, .. } => f(Asset::File, &source.name, path)?,
            SourceKind::Browser(browser) => f(Asset::Page, &source.name, &mut browser.url)?,
            _ => {}
        }
    }
    for sound in &mut config.audio.sounds {
        f(Asset::File, &sound.name, &mut sound.path)?;
    }
    Ok(())
}

/// Página local de una URL de navegador: su archivo y lo que la sigue (`?…`, `#…`).
fn local_page(url: &str) -> Option<(PathBuf, String)> {
    let resolved = crate::config::BrowserSource { url: url.into(), ..Default::default() }.resolved_url()?;
    let path = resolved.strip_prefix("file:///")?;
    let (path, suffix) = path.split_at(path.find(['?', '#']).unwrap_or(path.len()));
    let exact = PathBuf::from(path);
    let path = if exact.is_file() { exact } else { PathBuf::from(percent_decoded(path)) };
    Some((path, suffix.to_string()))
}

fn percent_decoded(text: &str) -> String {
    let bytes = text.as_bytes();
    let (mut out, mut i) = (Vec::with_capacity(bytes.len()), 0);
    while i < bytes.len() {
        let hex = bytes.get(i + 1..i + 3).filter(|_| bytes[i] == b'%').and_then(|h| std::str::from_utf8(h).ok());
        match hex.and_then(|h| u8::from_str_radix(h, 16).ok()) {
            Some(byte) => {
                out.push(byte);
                i += 3;
            }
            None => {
                out.push(bytes[i]);
                i += 1;
            }
        }
    }
    String::from_utf8(out).unwrap_or_else(|_| text.to_string())
}

/// Nombre de una entrada que se puede crear en Windows sin salir de su carpeta.
fn safe_name(name: &str) -> bool {
    let reserved = |part: &str| {
        let stem = part.split('.').next().unwrap_or_default().trim_end().to_ascii_uppercase();
        let port = stem.strip_prefix("COM").or_else(|| stem.strip_prefix("LPT"));
        matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$")
            || port.is_some_and(|n| n.chars().count() == 1 && n.chars().all(|c| c.is_ascii_digit() || "¹²³".contains(c)))
    };
    !name.is_empty()
        && name.len() <= 1024
        && name.split('/').all(|part| {
            !part.is_empty()
                && part.len() <= 240
                && !part.ends_with(['.', ' '])
                && !part.chars().any(|c| c.is_control() || r#"\:*?"<>|"#.contains(c))
                && !reserved(part)
        })
}

/// El nombre de un archivo, sin nada que dé problemas dentro del ZIP.
fn tidy_name(path: &Path) -> String {
    let clean = |text: &str, max| -> String {
        text.chars().map(|c| if c.is_alphanumeric() || "-_".contains(c) { c } else { '-' }).take(max).collect()
    };
    let part = |part: Option<&std::ffi::OsStr>| part.unwrap_or_default().to_string_lossy().into_owned();
    let (stem, ext) = (clean(&part(path.file_stem()), 60), clean(&part(path.extension()), 10));
    if ext.is_empty() { stem } else { format!("{stem}.{ext}") }
}

// ---------- Exportar ----------

/// Resultado de una exportación.
#[derive(Debug)]
pub struct Exported {
    pub files: usize,
    pub bytes: u64,
    pub notes: Vec<String>,
}

/// Guarda `config` y sus archivos en `path`. Con contraseña van también las claves
/// y las sesiones, y toda la configuración cifrada; sin ella, se quedan fuera.
pub fn export(config: &Config, password: Option<&str>, devices: &Devices, path: &Path) -> Result<Exported> {
    let dir = path.parent().context("sin carpeta")?;
    // Al lado y con otro nombre: a medias no se queda nada en el sitio definitivo.
    let partial = tempfile::Builder::new().prefix(".signalframe-").suffix(".tmp").tempfile_in(dir)?;
    let mut writer = PackWriter { zip: ZipWriter::new(partial.reopen()?), seen: HashMap::new(), files: 0, notes: Vec::new() };

    let mut config = config.clone();
    for_each_asset(&mut config, |asset, name, value| writer.pack(asset, name, value))?;
    let contents = Contents { config: config_value(&config, password.is_some())?, devices: devices.used_by(&config) };
    let contents = serde_json::to_vec(&contents)?;
    let manifest = Manifest {
        format: FORMAT,
        app: env!("CARGO_PKG_VERSION").into(),
        created: chrono::Local::now().format("%Y-%m-%d %H:%M").to_string(),
        locked: password.is_some(),
    };
    let text = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    writer.zip.start_file(MANIFEST, text)?;
    writer.zip.write_all(&serde_json::to_vec_pretty(&manifest)?)?;
    match password {
        Some(password) => {
            writer.zip.start_file(LOCKED_CONFIG, stored())?;
            writer.zip.write_all(&lock(&contents, password)?)?;
        }
        None => {
            writer.zip.start_file(CONFIG, text)?;
            writer.zip.write_all(&contents)?;
        }
    }
    let PackWriter { zip, files, notes, .. } = writer;
    zip.finish()?;
    partial.as_file().sync_all()?;
    let bytes = partial.as_file().metadata()?.len();
    partial.persist(path)?;
    Ok(Exported { files, bytes, notes })
}

/// Los archivos van sin comprimir: casi todos ya lo están, y así al importar se
/// sabe que no ocupan más que el propio paquete.
fn stored() -> SimpleFileOptions {
    SimpleFileOptions::default().compression_method(CompressionMethod::Stored).large_file(true)
}

struct PackWriter {
    zip: ZipWriter<std::fs::File>,
    /// Archivos ya guardados y su nombre en el paquete.
    seen: HashMap<PathBuf, String>,
    files: usize,
    notes: Vec<String>,
}

impl PackWriter {
    /// Mete en el paquete lo que hay en la ruta `value` y la cambia por la de dentro.
    fn pack(&mut self, asset: Asset, name: &str, value: &mut String) -> Result<()> {
        let (path, suffix) = match asset {
            Asset::File => (PathBuf::from(value.trim()), String::new()),
            Asset::Page => match local_page(value) {
                Some(page) => page,
                None => return Ok(()),
            },
        };
        if value.trim().is_empty() {
            return Ok(());
        }
        let Some(path) = std::fs::canonicalize(&path).ok().filter(|p| p.is_file()) else {
            self.notes.push(trf!("«{name}»: no se encuentra {}", "“{name}”: {} not found", path.display()));
            return Ok(());
        };
        let entry = match self.seen.get(&path) {
            Some(entry) => entry.clone(),
            None => {
                let number = self.seen.len() + 1;
                let entry = match asset {
                    Asset::File => {
                        let entry = format!("files/{number:04}-{}", tidy_name(&path));
                        self.add(&path, &entry)?;
                        entry
                    }
                    Asset::Page => self.add_page(&path, number, name)?,
                };
                self.seen.insert(path, entry.clone());
                entry
            }
        };
        *value = format!("{SCHEME}{entry}{suffix}");
        Ok(())
    }

    fn add(&mut self, path: &Path, entry: &str) -> Result<()> {
        let mut file = std::fs::File::open(path).with_context(|| path.display().to_string())?;
        self.zip.start_file(entry, stored())?;
        std::io::copy(&mut file, &mut self.zip).with_context(|| path.display().to_string())?;
        self.files += 1;
        Ok(())
    }

    /// Una página y los archivos de su carpeta que nombra (y los que nombran esos).
    /// No se mete la carpeta entera: podría ser la de Descargas.
    fn add_page(&mut self, page: &Path, number: usize, name: &str) -> Result<String> {
        let root = page.parent().context("página sin carpeta")?;
        let inside = |path: &Path| {
            let parts: Option<Vec<&str>> = path.strip_prefix(root).ok()?.iter().map(|p| p.to_str()).collect();
            parts.map(|p| p.join("/")).filter(|p| safe_name(p))
        };
        let entry = inside(page).with_context(|| page.display().to_string())?;
        let (mut pending, mut found) = (vec![page.to_path_buf()], BTreeSet::from([page.to_path_buf()]));
        while let Some(path) = pending.pop() {
            let Some(relative) = inside(&path) else { continue };
            self.add(&path, &format!("pages/{number}/{relative}"))?;
            for other in referenced(&path, root) {
                if inside(&other).is_none() || found.contains(&other) {
                    continue;
                }
                if found.len() >= MAX_PAGE_FILES {
                    self.notes.push(trf!("«{name}»: la página usa demasiados archivos", "“{name}”: the page uses too many files"));
                    pending.clear();
                    break;
                }
                found.insert(other.clone());
                pending.push(other);
            }
        }
        self.notes.push(trf!(
            "«{name}»: comprueba la página en el otro PC; sólo van los archivos que nombra",
            "“{name}”: check the page on the other PC; only the files it names are included"
        ));
        Ok(format!("pages/{number}/{entry}"))
    }
}

/// Archivos dentro de `root` que nombra un archivo de texto de una página.
fn referenced(path: &Path, root: &Path) -> Vec<PathBuf> {
    let ext = path.extension().unwrap_or_default().to_string_lossy().to_ascii_lowercase();
    if !matches!(ext.as_str(), "html" | "htm" | "css" | "js" | "mjs" | "json" | "svg") {
        return Vec::new();
    }
    let mut bytes = Vec::new();
    let read = std::fs::File::open(path).and_then(|f| f.take(MAX_PAGE_TEXT).read_to_end(&mut bytes));
    if read.is_err() {
        return Vec::new();
    }
    let text = String::from_utf8_lossy(&bytes);
    let folder = path.parent().unwrap_or(root);
    let mut out = BTreeSet::new();
    // Entre comillas o paréntesis va la ruta entera, con sus espacios; suelta (CSS, srcset), sin ellos.
    let quoted = text.split(['"', '\'', '`', '(', ')', '\n']);
    let loose = text.split(|c: char| c.is_whitespace() || "\"'`(),;=<>".contains(c));
    for token in quoted.chain(loose) {
        let token = token.trim().split(['?', '#']).next().unwrap_or_default();
        // Las absolutas y las que llevan esquema (`https:`, `C:`) no son de su carpeta.
        if token.is_empty() || token.len() > 400 || token.contains(':') || token.starts_with(['/', '\\']) || !token.contains('.') {
            continue;
        }
        for base in [folder, root] {
            let candidate = base.join(percent_decoded(token));
            // Canónica: un enlace que salga de la carpeta tampoco entra.
            if let Some(file) = std::fs::canonicalize(candidate).ok().filter(|p| p.is_file() && p.starts_with(root)) {
                out.insert(file);
                break;
            }
        }
    }
    out.into_iter().collect()
}

/// La configuración como JSON, sin el cifrado de Windows (sólo vale en este
/// equipo). Sin `secrets`, sin claves ni sesiones.
fn config_value(config: &Config, secrets: bool) -> Result<Value> {
    fn walk(value: &mut Value, secrets: bool) {
        match value {
            Value::String(text) if text.starts_with("dpapi:") => {
                *text = if secrets { platform::secret::reveal(text).unwrap_or_default() } else { String::new() };
            }
            Value::Array(items) => items.iter_mut().for_each(|v| walk(v, secrets)),
            Value::Object(fields) => fields.values_mut().for_each(|v| walk(v, secrets)),
            _ => {}
        }
    }
    let mut value = serde_json::to_value(config)?;
    walk(&mut value, secrets);
    if !secrets {
        value["twitch"] = Value::Null;
        value["youtube"] = Value::Null;
    }
    Ok(value)
}

// ---------- Contraseña ----------

fn cipher(password: &str, salt: &[u8]) -> Result<XChaCha20Poly1305> {
    use argon2::{Algorithm, Argon2, Params, Version};
    // 64 MB y 3 pasadas: menos de un segundo aquí y caro de probar en masa.
    let params = Params::new(64 * 1024, 3, 1, Some(32)).map_err(|e| anyhow::anyhow!("{e}"))?;
    let mut key = [0u8; 32];
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
        .hash_password_into(password.as_bytes(), salt, &mut key)
        .map_err(|e| anyhow::anyhow!("{e}"))?;
    Ok(XChaCha20Poly1305::new(&key.into()))
}

/// Sal, nonce y `data` cifrado.
fn lock(data: &[u8], password: &str) -> Result<Vec<u8>> {
    let (mut salt, mut nonce) = ([0u8; SALT], [0u8; NONCE]);
    getrandom::fill(&mut salt).map_err(|e| anyhow::anyhow!("{e}"))?;
    getrandom::fill(&mut nonce).map_err(|e| anyhow::anyhow!("{e}"))?;
    let sealed = cipher(password, &salt)?
        .encrypt(&XNonce::from(nonce), Payload { msg: data, aad: AAD })
        .map_err(|_| anyhow::anyhow!("no se pudo cifrar"))?;
    Ok([salt.as_slice(), &nonce, &sealed].concat())
}

fn unlock(data: &[u8], password: &str) -> Result<Vec<u8>> {
    let (salt, rest) = data.split_at_checked(SALT).context(DAMAGED)?;
    let (nonce, sealed) = rest.split_first_chunk::<NONCE>().context(DAMAGED)?;
    cipher(password, salt)?
        .decrypt(&XNonce::from(*nonce), Payload { msg: sealed, aad: AAD })
        .map_err(|_| anyhow::anyhow!(tr("La contraseña no es correcta.", "The password is wrong.")))
}

const DAMAGED: &str = "paquete dañado";

// ---------- Importar ----------

/// Paquete abierto; todavía no ha cambiado nada en el equipo.
pub struct Package {
    zip: ZipArchive<std::fs::File>,
    /// Tamaño del `.sfpack`.
    pub bytes: u64,
    pub created: String,
    /// Hace falta la contraseña.
    pub locked: bool,
}

/// Paquete leído, a falta de aceptarlo.
pub struct Import {
    zip: ZipArchive<std::fs::File>,
    bytes: u64,
    config: Config,
    devices: Devices,
}

/// Lo que se enseña antes de aceptar.
#[derive(Debug, Default, PartialEq)]
pub struct Summary {
    pub scenes: usize,
    pub sources: usize,
    pub sounds: usize,
    pub files: usize,
    pub destinations: usize,
    /// Sitios web que se abrirán.
    pub sites: Vec<String>,
    /// Páginas que vienen dentro.
    pub pages: usize,
}

impl Package {
    pub fn open(path: &Path) -> Result<Self> {
        let file = std::fs::File::open(path)?;
        let bytes = file.metadata()?.len();
        let not_ours = || tr("El archivo no es un paquete de SignalFrame.", "The file is not a SignalFrame package.");
        let mut zip = ZipArchive::new(file).with_context(not_ours)?;
        if zip.len() > MAX_ENTRIES {
            bail!(not_ours());
        }
        let manifest: Manifest = serde_json::from_slice(&read_entry(&mut zip, MANIFEST).with_context(not_ours)?).with_context(not_ours)?;
        if manifest.format == 0 {
            bail!(not_ours());
        }
        if manifest.format > FORMAT {
            bail!(tr(
                "El paquete es de una versión más nueva de SignalFrame: actualízala antes.",
                "The package was made by a newer SignalFrame: update first.",
            ));
        }
        let created = manifest.created.chars().filter(|c| !c.is_control()).take(40).collect();
        Ok(Self { zip, bytes, created, locked: manifest.locked })
    }

    /// Lee la configuración. Con contraseña tarda un momento.
    pub fn read(mut self, password: &str) -> Result<Import> {
        let data = if self.locked {
            unlock(&read_entry(&mut self.zip, LOCKED_CONFIG)?, password)?
        } else {
            read_entry(&mut self.zip, CONFIG)?
        };
        let contents: Contents = serde_json::from_slice(&data).context(DAMAGED)?;
        let mut config: Config = serde_json::from_value(contents.config).context(DAMAGED)?;
        config.normalize();
        Ok(Import { zip: self.zip, bytes: self.bytes, config, devices: contents.devices })
    }
}

fn read_entry(zip: &mut ZipArchive<std::fs::File>, name: &str) -> Result<Vec<u8>> {
    let mut data = Vec::new();
    zip.by_name(name)?.take(MAX_CONFIG + 1).read_to_end(&mut data)?;
    if data.len() as u64 > MAX_CONFIG {
        bail!(DAMAGED);
    }
    Ok(data)
}

impl Import {
    pub fn summary(&mut self) -> Summary {
        let config = &mut self.config;
        let mut out = Summary {
            scenes: config.scenes.len(),
            sources: config.scenes.iter().map(|s| s.sources.len()).sum(),
            sounds: config.audio.sounds.len(),
            destinations: config.destinations.len(),
            ..Default::default()
        };
        let mut sites = BTreeSet::new();
        let _ = for_each_asset(config, |asset, _, value| {
            if value.starts_with(SCHEME) {
                match asset {
                    Asset::File => out.files += 1,
                    Asset::Page => out.pages += 1,
                }
            } else if asset == Asset::Page && !value.trim().is_empty() {
                sites.insert(site(value));
            }
            Ok(())
        });
        out.sites = sites.into_iter().collect();
        out
    }

    /// Extrae los archivos en una carpeta nueva dentro de `dir` y da la
    /// configuración lista para este equipo, con lo que haya que revisar.
    /// `base` es la actual. Si algo falla no queda nada extraído.
    pub fn install(mut self, dir: &Path, base: &Config, present: &Devices) -> Result<(Config, Vec<String>)> {
        let mut notes = Vec::new();
        let mut config = std::mem::take(&mut self.config);
        let mut wanted = BTreeSet::new();
        for_each_asset(&mut config, |asset, name, value| {
            if let Some(entry) = value.strip_prefix(SCHEME) {
                let entry = if asset == Asset::Page { entry.split(['?', '#']).next().unwrap_or_default() } else { entry };
                if !safe_name(entry) {
                    bail!(DAMAGED);
                }
                wanted.insert(entry.to_string());
            } else if remote_path(value) {
                // Abrir una ruta de red de un paquete ajeno mandaría a ese
                // servidor las credenciales de Windows.
                notes.push(trf!("«{name}»: se ha quitado una ruta de red", "“{name}”: a network path was removed"));
                value.clear();
            } else if asset == Asset::File && !value.trim().is_empty() && !Path::new(value.trim()).is_file() {
                notes.push(trf!("«{name}»: falta su archivo", "“{name}”: its file is missing"));
            }
            Ok(())
        })?;

        if !wanted.is_empty() {
            std::fs::create_dir_all(dir)?;
            let temp = tempfile::Builder::new().prefix("import-").tempdir_in(dir)?;
            let extracted = self.extract(&wanted, temp.path())?;
            let folder = temp.keep();
            for_each_asset(&mut config, |_, name, value| {
                let Some(entry) = value.strip_prefix(SCHEME) else { return Ok(()) };
                let (path, suffix) = entry.split_at(entry.find(['?', '#']).unwrap_or(entry.len()));
                if extracted.contains(path) {
                    *value = format!("{}{suffix}", folder.join(path.replace('/', "\\")).display());
                } else {
                    notes.push(trf!("«{name}»: su archivo no viene en el paquete", "“{name}”: its file is not in the package"));
                    value.clear();
                }
                Ok(())
            })?;
        }
        self.devices.adapt(&mut config, present, &mut notes);
        keep_local(&mut config, base);
        config.normalize();
        Ok((config, notes))
    }

    /// Extrae en `dir` los archivos pedidos y todo lo de sus páginas.
    fn extract(&mut self, wanted: &BTreeSet<String>, dir: &Path) -> Result<BTreeSet<String>> {
        // `pages/3/index.html` necesita todo `pages/3/`.
        let folders: BTreeSet<String> = wanted
            .iter()
            .filter_map(|name| {
                let (number, _) = name.strip_prefix("pages/")?.split_once('/')?;
                Some(format!("pages/{number}/"))
            })
            .collect();
        let mut done = BTreeSet::new();
        // Guardados sin comprimir, no pueden sumar más que el paquete.
        let mut left = self.bytes;
        for index in 0..self.zip.len() {
            let mut entry = self.zip.by_index(index)?;
            let name = entry.name()?.into_owned();
            if !wanted.contains(&name) && !folders.iter().any(|folder| name.starts_with(folder)) {
                continue;
            }
            if !safe_name(&name) || !entry.is_file() || entry.compression() != CompressionMethod::Stored {
                bail!(DAMAGED);
            }
            let path = dir.join(name.replace('/', "\\"));
            std::fs::create_dir_all(path.parent().context(DAMAGED)?)?;
            let mut file = std::fs::File::create_new(&path)?;
            let copied = std::io::copy(&mut (&mut entry).take(left + 1), &mut file)?;
            left = left.checked_sub(copied).context(DAMAGED)?;
            done.insert(name);
        }
        Ok(done)
    }
}

/// Ruta que sale a la red: `\\servidor\…` o `file://servidor/…`.
fn remote_path(value: &str) -> bool {
    let value = value.trim().replace('\\', "/").to_ascii_lowercase();
    match value.strip_prefix("file:") {
        Some(rest) => {
            let path = rest.trim_start_matches('/');
            // Local sólo `file:///C:/…`.
            !(rest.starts_with("///") && path.as_bytes().get(1) == Some(&b':'))
        }
        None => value.starts_with("//"),
    }
}

/// El sitio de una URL, sin lo que lleve detrás: puede ser un token.
fn site(url: &str) -> String {
    let rest = url.trim().split_once("://").map_or(url.trim(), |(_, rest)| rest);
    let host = rest.split(['/', '?', '#', '\\']).next().unwrap_or_default();
    let host = host.rsplit('@').next().unwrap_or_default();
    host.chars().filter(|c| !c.is_control()).take(80).collect()
}

/// Lo que es de este equipo y no del paquete.
fn keep_local(config: &mut Config, base: &Config) {
    config.last_version = base.last_version.clone();
    if remote_path(&config.output.record_dir) || !Path::new(&config.output.record_dir).is_dir() {
        config.output.record_dir = base.output.record_dir.clone();
    }
    // Sin contraseña no vienen claves: valen las que ya hubiera para el mismo destino.
    for dest in config.destinations.iter_mut().filter(|d| d.key.is_empty()) {
        let same = base.destinations.iter().find(|b| b.id == dest.id && b.platform == dest.platform && b.server == dest.server);
        if let Some(same) = same {
            dest.key = same.key.clone();
        }
    }
    if config.youtube_client.secret.is_empty() && config.youtube_client.id == base.youtube_client.id {
        config.youtube_client.secret = base.youtube_client.secret.clone();
    }
}

impl Devices {
    /// Cambia los dispositivos de `config`, que son los de otro equipo, por los
    /// que se llaman igual en este (`present`).
    fn adapt(&self, config: &mut Config, present: &Devices, notes: &mut Vec<String>) {
        fn matching(id: &str, theirs: &[Named], ours: &[Named]) -> Result<Option<String>, String> {
            if id.is_empty() || ours.iter().any(|d| d.id == id) {
                return Ok(None);
            }
            let name = theirs.iter().find(|d| d.id == id).map(|d| d.name.clone()).unwrap_or_default();
            match ours.iter().find(|d| !name.is_empty() && d.name.eq_ignore_ascii_case(&name)) {
                Some(d) => Ok(Some(d.id.clone())),
                None => Err(name),
            }
        }
        let mut choose = |what: &str, name: &str| {
            let name: String = name.chars().filter(|c| !c.is_control()).take(80).collect();
            let name = if name.is_empty() { String::new() } else { format!(" ({name})") };
            notes.push(trf!("«{what}»: elige el dispositivo{name}", "“{what}”: choose the device{name}"));
        };
        if let Some(id) = config.audio.mic_device.clone() {
            match matching(&id, &self.microphones, &present.microphones) {
                Ok(Some(id)) => config.audio.mic_device = Some(id),
                Ok(None) => {}
                Err(name) => {
                    // Mejor el del sistema que ninguno.
                    config.audio.mic_device = None;
                    choose(tr("Micrófono", "Microphone"), &name);
                }
            }
        }
        for extra in &mut config.audio.extras {
            let ExtraAudioKind::Device { device } = &mut extra.kind else { continue };
            match matching(device, &self.microphones, &present.microphones) {
                Ok(Some(id)) => *device = id,
                Ok(None) => {}
                Err(name) => choose(&extra.name, &name),
            }
        }
        for source in config.scenes.iter_mut().flat_map(|s| s.sources.iter_mut()) {
            match &mut source.kind {
                SourceKind::Camera { device_id } => match matching(device_id, &self.cameras, &present.cameras) {
                    Ok(Some(id)) => *device_id = id,
                    Ok(None) => {}
                    Err(name) => choose(&source.name, &name),
                },
                SourceKind::Display { display_id, uuid, .. } => {
                    let known = uuid.as_ref().and_then(|u| present.displays.iter().find(|d| d.uuid.eq_ignore_ascii_case(u)));
                    let theirs = self.displays.iter().find(|d| match uuid {
                        Some(uuid) => d.uuid.eq_ignore_ascii_case(uuid),
                        None => d.id == *display_id,
                    });
                    let alike = theirs.and_then(|t| present.displays.iter().find(|d| (d.width, d.height) == (t.width, t.height)));
                    // Sin una igual, la principal.
                    if let Some(display) = known.or(alike).or(present.displays.first()) {
                        if known.is_none() {
                            choose(&source.name, &format!("{}×{}", display.width, display.height));
                        }
                        *display_id = display.id;
                        *uuid = (!display.uuid.is_empty()).then(|| display.uuid.clone());
                    }
                }
                _ => {}
            }
        }
    }
}

#[cfg(test)]
mod tests;
