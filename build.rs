/// Ajustes que se incrustan al compilar (los leen `option_env!`). No van en el
/// código: cada build usa los suyos, del entorno o de `.env.local` (ignorado por git).
const BUILD_SETTINGS: [&str; 3] =
    ["SIGNALFRAME_TWITCH_CLIENT_ID", "SIGNALFRAME_YOUTUBE_CLIENT_ID", "SIGNALFRAME_YOUTUBE_CLIENT_SECRET"];

fn main() {
    let root = std::path::PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());

    // Icono y versión del .exe (el manifiesto, con PPP por monitor, lo incrusta GPUI).
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let version = std::env::var("CARGO_PKG_VERSION").unwrap();
        let mut parts: Vec<&str> = version.split(['.', '-']).take(3).collect();
        parts.resize(4, "0");
        let commas = parts.iter().map(|p| p.parse::<u16>().unwrap_or(0).to_string()).collect::<Vec<_>>().join(",");
        let dir = root.join("resources/windows");
        for file in ["signalframe.rc", "signalframe.ico"] {
            println!("cargo:rerun-if-changed={}", dir.join(file).display());
        }
        // El .rc con la versión y las rutas ya resueltas (sin macros con comillas).
        let path = |file: &str| dir.join(file).display().to_string().replace('\\', "/");
        let template = std::fs::read_to_string(dir.join("signalframe.rc")).expect("signalframe.rc");
        let rc = template
            .replace("\"signalframe.ico\"", &format!("\"{}\"", path("signalframe.ico")))
            .replace("SIGNALFRAME_VERSION_COMMAS", &commas)
            .replace("SIGNALFRAME_VERSION", &format!("\"{version}\""));
        let out = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("signalframe.rc");
        std::fs::write(&out, rc).expect("escribir signalframe.rc");
        embed_resource::compile(out, embed_resource::NONE).manifest_optional().expect("recursos de Windows");
    }

    // Lo que ya viene en el entorno manda sobre `.env.local`. Si el archivo no
    // existe no se vigila (Cargo recompilaría siempre): tras crearlo, `touch build.rs`.
    for key in BUILD_SETTINGS {
        println!("cargo:rerun-if-env-changed={key}");
    }
    let env_file = root.join(".env.local");
    let Ok(text) = std::fs::read_to_string(&env_file) else { return };
    println!("cargo:rerun-if-changed={}", env_file.display());
    for line in text.lines().map(str::trim).filter(|l| !l.starts_with('#')) {
        let Some((key, value)) = line.split_once('=') else { continue };
        let (key, value) = (key.trim(), value.trim().trim_matches('"'));
        if BUILD_SETTINGS.contains(&key) && !value.is_empty() && std::env::var_os(key).is_none() {
            println!("cargo:rustc-env={key}={value}");
        }
    }
}
