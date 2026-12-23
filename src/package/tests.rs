use super::*;
use crate::config::{BrowserSource, Destination, ExtraAudio, Platform, Scene, Sound, Source, TwitchAccount};

const PASSWORD: &str = "una contraseña larga";
const KEY: &str = "live_clave-de-emision";
const TOKEN: &str = "token-de-acceso";

struct Fixture {
    _dir: tempfile::TempDir,
    root: PathBuf,
    config: Config,
    devices: Devices,
}

fn named(id: &str, name: &str) -> Named {
    Named { id: id.into(), name: name.into() }
}

/// Un perfil con un archivo de cada clase.
fn fixture() -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().to_path_buf();
    let write = |name: &str, data: &[u8]| {
        let path = root.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, data).unwrap();
        path.to_string_lossy().into_owned()
    };
    let logo = write("logo ñ (1).png", b"logo");
    let sound = write("risa.mp3", b"risa");
    let page = write("web/index.html", br#"<link href="css/a.css"><img src='img/con espacio.png?v=2'><script src="https://x.dev/a.js"></script><img src="../secreto.txt">"#);
    write("web/css/a.css", b"body { background: url(../img/fondo.png) }");
    write("web/img/fondo.png", b"fondo");
    write("web/img/con espacio.png", b"espacio");
    write("web/privado.pdf", b"privado");
    write("secreto.txt", b"contenido-ajeno");

    let mut config = Config::default();
    let source = |name: &str, kind| Source::new(name, kind, (1920, 1080));
    let mut scene = Scene::new("Juego");
    scene.sources = vec![
        source("Logo", SourceKind::Image { path: logo.clone() }),
        source("Otra vez", SourceKind::Image { path: logo }),
        source("Perdida", SourceKind::Image { path: r"C:\no\existe.png".into() }),
        source("Página", SourceKind::Browser(BrowserSource { url: format!("{page}?tema=oscuro"), ..Default::default() })),
        source("Alertas", SourceKind::Browser(BrowserSource { url: "https://alertas.example/w?token=abc".into(), ..Default::default() })),
        source("Cámara", SourceKind::Camera { device_id: "cam-1".into() }),
        source("Pantalla", SourceKind::Display { display_id: 1, show_cursor: true, uuid: Some("U-1".into()) }),
    ];
    config.active_scene = scene.id;
    config.scenes = vec![scene];
    config.audio.sounds = vec![Sound::new(Path::new(&sound))];
    config.audio.mic_device = Some("mic-1".into());
    config.audio.extras = vec![ExtraAudio::new("Invitado", ExtraAudioKind::Device { device: "mic-2".into() })];
    let mut dest = Destination::new(Platform::Twitch);
    dest.key = KEY.into();
    config.destinations = vec![dest];
    config.twitch = Some(TwitchAccount {
        user_id: "1".into(),
        login: "ana".into(),
        display_name: "Ana".into(),
        access_token: TOKEN.into(),
        refresh_token: "token-de-renovar".into(),
    });
    config.normalize();
    let devices = Devices {
        cameras: vec![named("cam-1", "C920"), named("cam-9", "Sin usar")],
        microphones: vec![named("mic-1", "Rode"), named("mic-2", "Shure")],
        displays: vec![Screen { id: 1, uuid: "U-1".into(), width: 2560, height: 1440 }],
    };
    Fixture { _dir: dir, root, config, devices }
}

/// Otro PC: los mismos nombres con otros ids, menos el segundo micro.
fn other_pc() -> Devices {
    Devices {
        cameras: vec![named("cam-B", "c920")],
        microphones: vec![named("mic-B", "Rode")],
        displays: vec![
            Screen { id: 7, uuid: "U-7".into(), width: 1920, height: 1080 },
            Screen { id: 8, uuid: "U-8".into(), width: 2560, height: 1440 },
        ],
    }
}

fn contains(path: &Path, text: &str) -> bool {
    std::fs::read(path).unwrap().windows(text.len()).any(|w| w == text.as_bytes())
}

fn paths(config: &Config) -> Vec<String> {
    let mut out = Vec::new();
    for_each_asset(&mut config.clone(), |_, _, value| {
        out.push(value.clone());
        Ok(())
    })
    .unwrap();
    out
}

#[test]
fn everything_comes_back_on_another_pc() {
    let f = fixture();
    let pack = f.root.join("todo.sfpack");
    let exported = export(&f.config, Some(PASSWORD), &f.devices, &pack).unwrap();
    assert_eq!(exported.files, 6, "logo (una vez), sonido y cuatro de la página");
    assert!(exported.notes.iter().any(|n| n.contains("Perdida")), "{:?}", exported.notes);
    // Nada delicado se lee sin la contraseña, tampoco los tokens de las URL.
    for secret in [KEY, TOKEN, "token=abc", "dpapi:"] {
        assert!(!contains(&pack, secret), "{secret} a la vista");
    }

    let package = Package::open(&pack).unwrap();
    assert!(package.locked);
    let error = package.read("otra").err().unwrap();
    assert!(format!("{error:#}").contains(tr("contraseña", "password")), "{error:#}");
    let mut import = Package::open(&pack).unwrap().read(PASSWORD).unwrap();
    let summary = import.summary();
    assert_eq!((summary.scenes, summary.sources, summary.sounds, summary.files, summary.pages), (1, 7, 1, 3, 1));
    assert_eq!(summary.sites, ["alertas.example"], "sin el token");

    let dir = f.root.join("otro");
    let base = Config::default();
    let (config, notes) = import.install(&dir, &base, &other_pc()).unwrap();
    let [logo, again, lost, page, alerts, sound] = &paths(&config)[..] else { panic!() };
    assert_eq!(std::fs::read(logo).unwrap(), b"logo");
    assert_eq!(logo, again);
    assert_eq!(lost, r"C:\no\existe.png");
    assert_eq!(std::fs::read(sound).unwrap(), b"risa");
    assert_eq!(alerts, "https://alertas.example/w?token=abc");
    let page = Path::new(page.strip_suffix("?tema=oscuro").expect("conserva lo que sigue a la página"));
    let folder = page.parent().unwrap();
    for file in ["index.html", "css/a.css", "img/fondo.png", "img/con espacio.png"] {
        assert!(folder.join(file).is_file(), "{file}");
    }
    assert!(!folder.join("privado.pdf").exists(), "lo que la página no nombra no viaja");
    assert!(!contains(&pack, "contenido-ajeno"), "ni lo de fuera de su carpeta");

    // Todo lo demás, idéntico.
    assert_eq!(config.destinations, f.config.destinations);
    assert_eq!(config.twitch, f.config.twitch);
    assert_eq!(config.ui, f.config.ui);
    let names = |c: &Config| c.scenes[0].sources.iter().map(|s| (s.id, s.name.clone())).collect::<Vec<_>>();
    assert_eq!(names(&config), names(&f.config));
    // Los dispositivos, por su nombre; lo que no se encuentra, en los avisos.
    assert_eq!(config.audio.mic_device.as_deref(), Some("mic-B"));
    let kinds: Vec<_> = config.scenes[0].sources.iter().map(|s| &s.kind).collect();
    assert!(matches!(kinds[5], SourceKind::Camera { device_id } if device_id == "cam-B"));
    assert!(matches!(kinds[6], SourceKind::Display { display_id: 8, uuid: Some(u), .. } if u == "U-8"), "{:?}", kinds[6]);
    assert!(notes.iter().any(|n| n.contains("Invitado") && n.contains("Shure")), "{notes:?}");
}

#[test]
fn without_a_password_no_secret_leaves() {
    let f = fixture();
    let pack = f.root.join("sin.sfpack");
    export(&f.config, None, &f.devices, &pack).unwrap();
    let mut zip = ZipArchive::new(std::fs::File::open(&pack).unwrap()).unwrap();
    let text = String::from_utf8(read_entry(&mut zip, CONFIG).unwrap()).unwrap();
    for secret in [KEY, TOKEN, "token-de-renovar", "dpapi:", "Sin usar"] {
        assert!(!text.contains(secret), "{secret} en el paquete");
    }
    assert!(text.contains("token=abc"), "las URL sí van: el diálogo lo avisa");

    let read = || Package::open(&pack).unwrap().read("").unwrap();
    let (config, _) = read().install(&f.root.join("a"), &Config::default(), &other_pc()).unwrap();
    assert!(config.twitch.is_none() && config.destinations[0].key.is_empty());
    // En un PC que ya tiene la clave de ese destino, se conserva; en otro servidor, no.
    let (config, _) = read().install(&f.root.join("b"), &f.config, &f.devices).unwrap();
    assert_eq!(config.destinations[0].key, KEY);
    let mut moved = f.config.clone();
    moved.destinations[0].server = "rtmp://otro.example/app".into();
    let (config, _) = read().install(&f.root.join("c"), &moved, &f.devices).unwrap();
    assert!(config.destinations[0].key.is_empty());
}

/// Escribe un paquete a mano, con una imagen en `path` y las entradas dadas.
fn hostile(root: &Path, path: &str, entries: &[(&str, &[u8], CompressionMethod)]) -> PathBuf {
    let mut config = Config::default();
    config.scenes[0].sources = vec![Source::new("Foto", SourceKind::Image { path: path.into() }, (1920, 1080))];
    let contents = Contents { config: config_value(&config, false).unwrap(), devices: Devices::default() };
    let file = root.join("malo.sfpack");
    let mut zip = ZipWriter::new(std::fs::File::create(&file).unwrap());
    let manifest = serde_json::to_vec(&Manifest { format: FORMAT, ..Default::default() }).unwrap();
    let contents = serde_json::to_vec(&contents).unwrap();
    let own = [(MANIFEST, manifest.as_slice(), CompressionMethod::Stored), (CONFIG, &contents, CompressionMethod::Stored)];
    for (name, data, method) in own.iter().chain(entries) {
        zip.start_file(*name, SimpleFileOptions::default().compression_method(*method)).unwrap();
        zip.write_all(data).unwrap();
    }
    zip.finish().unwrap();
    file
}

#[test]
fn hostile_packages_write_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("dentro");
    let install = |pack: PathBuf| Package::open(&pack).unwrap().read("").unwrap().install(&out, &Config::default(), &Devices::default());
    let zeros = vec![0u8; 4 << 20];
    let cases: [(&str, &[u8], CompressionMethod); 5] = [
        ("../fuera.png", b"x", CompressionMethod::Stored),
        ("files/../../fuera.png", b"x", CompressionMethod::Stored),
        ("C:/fuera.png", b"x", CompressionMethod::Stored),
        ("files/NUL.png", b"x", CompressionMethod::Stored),
        // Una bomba: ocupa mucho más de lo que pesa.
        ("files/bomba.png", &zeros, CompressionMethod::Deflated),
    ];
    for case in cases {
        assert!(install(hostile(dir.path(), &format!("pack:{}", case.0), &[case])).is_err(), "{}", case.0);
        assert!(!dir.path().join("fuera.png").exists());
        let left = std::fs::read_dir(&out).map_or(0, |d| d.count());
        assert_eq!(left, 0, "{} deja restos", case.0);
    }
    // Una página arrastra su carpeta: tampoco puede salir de ella.
    let mut page = Config::default();
    page.scenes[0].sources = Vec::new();
    let escape = ("pages/1/../../fuera.png", b"x".as_slice(), CompressionMethod::Stored);
    assert!(install(hostile(dir.path(), "pack:pages/1/index.html", &[("pages/1/index.html", b"x", CompressionMethod::Stored), escape])).is_err());
    assert!(!dir.path().join("fuera.png").exists());

    // Una ruta de red se quita sin tocarla y lo que falta se avisa.
    for path in [r"\\servidor\foto.png", "//servidor/foto.png", "file://servidor/foto.png", "pack:files/no-esta.png"] {
        let (config, notes) = install(hostile(dir.path(), path, &[])).unwrap();
        assert_eq!(paths(&config), [""], "{path}");
        assert_eq!(notes.len(), 1, "{path}: {notes:?}");
    }
    // Lo que no es un paquete.
    let text = dir.path().join("nota.sfpack");
    std::fs::write(&text, "hola").unwrap();
    assert!(Package::open(&text).is_err());
}

#[test]
fn names_that_leave_the_folder_are_refused() {
    for good in ["files/0001-logo.png", "pages/1/img/con espacio.png", "files/ñ.png", "files/.oculto"] {
        assert!(safe_name(good), "{good}");
    }
    for bad in ["", "/a", "a//b", "..", "a/..", "a\\b", "C:/a", "a/con", "a/COM1.txt", "a/nul.png", "a/b.", "a/b ", "a/b:c", "a/\u{0}"] {
        assert!(!safe_name(bad), "{bad:?}");
    }
    assert!(!remote_path(r"C:\a.png") && !remote_path("file:///C:/a.html") && !remote_path("https://a.dev/b"));
}
