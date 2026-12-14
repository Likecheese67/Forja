//! Forja: backend de la app de escritorio.
//!
//! Reglas de seguridad que sigue todo este archivo:
//! - La interfaz solo puede llamar a los comandos registrados abajo; nada de shell ni rutas libres.
//! - Los servidores se identifican por un id corto ([a-z0-9-]) que siempre se resuelve dentro de
//!   Documentos\Forja. Nunca se acepta una ruta desde la interfaz.
//! - Las descargas solo van a hosts de una lista fija y se comprueba su huella (SHA-256 o SHA-512)
//!   antes de usarlas. Tienen un tamaño máximo.
//! - La EULA de Minecraft solo se escribe como aceptada si la persona marcó la casilla.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256, Sha512};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use sysinfo::{Pid, ProcessesToUpdate, System};
use tauri::{AppHandle, Emitter, Manager, RunEvent};

#[cfg(windows)]
use std::os::windows::process::CommandExt;
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const UA: &str = "Forja/0.1 (servidores de Minecraft en tu PC)";
const MAX_DOWNLOAD: u64 = 200 * 1024 * 1024;
const ALLOWED_HOSTS: [&str; 4] = [
    "fill.papermc.io",
    "fill-data.papermc.io",
    "api.modrinth.com",
    "cdn.modrinth.com",
];
const KINDS: [&str; 2] = ["paper", "folia"];
const VERSIONS: [&str; 3] = ["26.4", "26.3", "26.2"];
const GB: f64 = 1024.0 * 1024.0 * 1024.0;

/// Plugins que vienen dentro del instalador: id que usa la interfaz -> archivo en resources/plugins.
const BUNDLED: [(&str, &str); 10] = [
    ("geyser", "Geyser.jar"),
    ("floodgate", "Floodgate.jar"),
    ("huskhomes", "HuskHomes.jar"),
    ("chunky", "Chunky.jar"),
    ("luckperms", "LuckPerms.jar"),
    ("viaversion", "ViaVersion.jar"),
    ("viabackwards", "ViaBackwards.jar"),
    ("authme", "AuthMe.jar"),
    ("skins", "SkinsRestorer.jar"),
    ("grim", "Grim.jar"),
];

// Flags de Aikar (G1GC), la recomendación habitual de PaperMC para servidores.
// Sin G1RSetUpdatingPauseIntervalPercent: Java 25 ya no la reconoce y se niega a arrancar.
const JVM_FLAGS: [&str; 17] = [
    "-XX:+UseG1GC",
    "-XX:+ParallelRefProcEnabled",
    "-XX:MaxGCPauseMillis=200",
    "-XX:+UnlockExperimentalVMOptions",
    "-XX:+DisableExplicitGC",
    "-XX:+AlwaysPreTouch",
    "-XX:G1NewSizePercent=30",
    "-XX:G1MaxNewSizePercent=40",
    "-XX:G1HeapRegionSize=8M",
    "-XX:G1ReservePercent=20",
    "-XX:G1HeapWastePercent=5",
    "-XX:G1MixedGCCountTarget=4",
    "-XX:InitiatingHeapOccupancyPercent=15",
    "-XX:G1MixedGCLiveThresholdPercent=90",
    "-XX:SurvivorRatio=32",
    "-XX:+PerfDisableSharedMem",
    "-XX:MaxTenuringThreshold=1",
];

type R<T> = Result<T, String>;

fn err<E: std::fmt::Display>(ctx: &str) -> impl FnOnce(E) -> String + '_ {
    move |e| format!("{ctx}: {e}")
}

// ---------------------------------------------------------------- estado

struct Running {
    child: Child,
    stdin: ChildStdin,
    started: Instant,
    pid: u32,
    gen: u64,
    players: Arc<Mutex<Vec<String>>>,
}

#[derive(Default)]
struct AppState {
    running: Mutex<HashMap<String, Running>>,
    sys: Mutex<Option<System>>,
}

// ---------------------------------------------------------------- tipos

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct NewServer {
    name: String,
    version: String,
    kind: String,
    players: u32,
    ram_gb: f64,
    bedrock: bool,
    online: bool,
    voice: bool,
    whitelist: bool,
    plugins: Vec<String>,
    eula: bool,
    #[serde(default)]
    seed: String,
    #[serde(default = "def_gamemode")]
    gamemode: String,
    #[serde(default = "def_difficulty")]
    difficulty: String,
    #[serde(default)]
    cheats: bool,
}

fn def_gamemode() -> String {
    "survival".into()
}
fn def_difficulty() -> String {
    "normal".into()
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct ServerMeta {
    id: String,
    name: String,
    version: String,
    kind: String,
    build: String,
    players: u32,
    ram_gb: f64,
    bedrock: bool,
    online: bool,
    voice: bool,
    whitelist: bool,
    plugins: Vec<String>,
    created: String,
    #[serde(default)]
    seed: String,
    #[serde(default = "def_gamemode")]
    gamemode: String,
    #[serde(default = "def_difficulty")]
    difficulty: String,
    #[serde(default)]
    cheats: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ServerItem {
    #[serde(flatten)]
    meta: ServerMeta,
    running: bool,
}

#[derive(Serialize, Clone)]
struct AppUse {
    name: String,
    gb: f64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SysInfo {
    total_gb: f64,
    used_gb: f64,
    apps: Vec<AppUse>,
    threads: usize,
    java: JavaInfo,
}

#[derive(Serialize, Clone)]
struct JavaInfo {
    found: bool,
    major: u32,
    version: String,
}

#[derive(Serialize, Clone)]
struct ConsoleLine {
    id: String,
    line: String,
}

#[derive(Serialize, Clone)]
struct Progress {
    pct: u32,
    msg: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Stats {
    running: bool,
    ram_used_gb: f64,
    ram_max_gb: f64,
    uptime_secs: u64,
    players: Vec<String>,
    max_players: u32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Addresses {
    local_ip: String,
    java_port: u16,
    bedrock_port: Option<u16>,
    voice_port: Option<u16>,
}

// ---------------------------------------------------------------- rutas y validación

fn root(app: &AppHandle) -> R<PathBuf> {
    let docs = app.path().document_dir().map_err(err("No encuentro Documentos"))?;
    let dir = docs.join("Forja");
    std::fs::create_dir_all(&dir).map_err(err("No puedo crear Documentos\\Forja"))?;
    Ok(dir)
}

fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 40 && id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// Resuelve un id a su carpeta, siempre dentro de Documentos\Forja.
fn server_dir(app: &AppHandle, id: &str) -> R<PathBuf> {
    if !valid_id(id) {
        return Err("Servidor no válido".into());
    }
    let dir = root(app)?.join(id);
    if !dir.join("forja.json").is_file() {
        return Err("Ese servidor no existe".into());
    }
    Ok(dir)
}

fn valid_name(name: &str) -> bool {
    let n = name.trim();
    let len = n.chars().count();
    (1..=32).contains(&len) && n.chars().all(|c| c.is_alphanumeric() || c == ' ' || c == '-' || c == '_')
}

fn slug(name: &str) -> String {
    let mut s = String::new();
    for c in name.trim().to_lowercase().chars() {
        let c = match c {
            'á' | 'à' | 'ä' | 'â' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            'ñ' => 'n',
            c => c,
        };
        if c.is_ascii_alphanumeric() {
            s.push(c);
        } else if !s.ends_with('-') && !s.is_empty() {
            s.push('-');
        }
    }
    let s = s.trim_matches('-').chars().take(32).collect::<String>();
    // Nombres reservados de Windows (dispositivos)
    const RESERVED: [&str; 22] = [
        "con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8", "com9",
        "lpt1", "lpt2", "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9",
    ];
    if s.is_empty() {
        "servidor".into()
    } else if RESERVED.contains(&s.as_str()) {
        format!("{s}-srv")
    } else {
        s
    }
}

fn read_meta(dir: &Path) -> R<ServerMeta> {
    let txt = std::fs::read_to_string(dir.join("forja.json")).map_err(err("No puedo leer forja.json"))?;
    serde_json::from_str(&txt).map_err(err("forja.json dañado"))
}

/// Escapa texto para server.properties (ISO-8859-1 con escapes \uXXXX).
fn prop_escape(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '=' | ':' | '#' | '!' => {
                out.push('\\');
                out.push(c)
            }
            c if (' '..='~').contains(&c) => out.push(c),
            c => {
                let mut buf = [0u16; 2];
                for u in c.encode_utf16(&mut buf) {
                    out.push_str(&format!("\\u{:04x}", u));
                }
            }
        }
    }
    out
}

fn hidden(cmd: &mut Command) -> &mut Command {
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd
}

// ---------------------------------------------------------------- sistema

fn java_info() -> JavaInfo {
    let out = hidden(Command::new("java").arg("-version")).output();
    let Ok(out) = out else {
        return JavaInfo { found: false, major: 0, version: String::new() };
    };
    let text = String::from_utf8_lossy(&out.stderr).to_string() + &String::from_utf8_lossy(&out.stdout);
    let version = text
        .split('"')
        .nth(1)
        .unwrap_or("")
        .to_string();
    let major = version.split('.').next().and_then(|m| m.parse().ok()).unwrap_or(0);
    JavaInfo { found: major > 0, major, version }
}

fn friendly(name: &str) -> String {
    let base = name.trim_end_matches(".exe").trim_end_matches(".EXE");
    let low = base.to_lowercase();
    let windows = [
        "svchost", "system", "registry", "memory compression", "dwm", "explorer", "searchhost",
        "msmpeng", "lsass", "csrss", "wininit", "services", "runtimebroker", "smss", "fontdrvhost",
        "ctfmon", "sihost", "taskhostw", "startmenuexperiencehost", "textinputhost", "shellexperiencehost",
        "widgets", "phoneexperiencehost", "audiodg", "spoolsv", "winlogon", "searchindexer",
    ];
    if windows.contains(&low.as_str()) {
        return "Windows".into();
    }
    match low.as_str() {
        "chrome" => "Chrome".into(),
        "msedge" | "msedgewebview2" => "Edge".into(),
        "firefox" => "Firefox".into(),
        "discord" => "Discord".into(),
        "spotify" => "Spotify".into(),
        "java" | "javaw" => "Java".into(),
        "minecraft" => "Minecraft".into(),
        "code" => "VS Code".into(),
        "forja" => "Forja".into(),
        _ => {
            let mut c = base.chars();
            match c.next() {
                Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
                None => base.to_string(),
            }
        }
    }
}

#[tauri::command]
fn system_info(app: AppHandle) -> R<SysInfo> {
    let state = app.state::<AppState>();
    let mut guard = state.sys.lock().map_err(err("estado"))?;
    let sys = guard.get_or_insert_with(System::new);
    sys.refresh_memory();
    sys.refresh_processes(ProcessesToUpdate::All, true);
    let total = sys.total_memory() as f64 / GB;
    let used = sys.used_memory() as f64 / GB;
    let mut groups: HashMap<String, u64> = HashMap::new();
    for p in sys.processes().values() {
        let name = friendly(&p.name().to_string_lossy());
        *groups.entry(name).or_default() += p.memory();
    }
    let mut apps: Vec<AppUse> = groups
        .into_iter()
        .map(|(name, b)| AppUse { name, gb: (b as f64 / GB * 10.0).round() / 10.0 })
        .filter(|a| a.gb >= 0.1)
        .collect();
    apps.sort_by(|a, b| b.gb.partial_cmp(&a.gb).unwrap_or(std::cmp::Ordering::Equal));
    apps.truncate(5);
    Ok(SysInfo {
        total_gb: (total * 10.0).round() / 10.0,
        used_gb: (used * 10.0).round() / 10.0,
        apps,
        threads: std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4),
        java: java_info(),
    })
}

// ---------------------------------------------------------------- listar

#[tauri::command]
fn list_servers(app: AppHandle) -> R<Vec<ServerItem>> {
    let dir = root(&app)?;
    let running: Vec<String> = app.state::<AppState>().running.lock().map_err(err("estado"))?.keys().cloned().collect();
    let mut out = vec![];
    for e in std::fs::read_dir(&dir).map_err(err("No puedo leer Documentos\\Forja"))?.flatten() {
        let p = e.path();
        if p.join("forja.json").is_file() {
            if let Ok(meta) = read_meta(&p) {
                if valid_id(&meta.id) {
                    let r = running.contains(&meta.id);
                    out.push(ServerItem { meta, running: r });
                }
            }
        }
    }
    out.sort_by(|a, b| b.meta.created.cmp(&a.meta.created));
    Ok(out)
}

#[tauri::command]
fn bundled_plugins(app: AppHandle) -> R<serde_json::Value> {
    let p = app.path().resource_dir().map_err(err("recursos"))?.join("plugins").join("plugins.json");
    let txt = std::fs::read_to_string(p).map_err(err("No encuentro la lista de plugins"))?;
    serde_json::from_str(&txt).map_err(err("Lista de plugins dañada"))
}

// ---------------------------------------------------------------- descargas

fn host_allowed(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else { return false };
    let host = rest.split(['/', ':', '?']).next().unwrap_or("");
    ALLOWED_HOSTS.contains(&host)
}

fn client() -> R<reqwest::Client> {
    reqwest::Client::builder()
        .user_agent(UA)
        .https_only(true)
        .redirect(reqwest::redirect::Policy::custom(|a| {
            if a.previous().len() < 3 && host_allowed(a.url().as_str()) {
                a.follow()
            } else {
                a.stop()
            }
        }))
        .timeout(Duration::from_secs(600))
        .build()
        .map_err(err("red"))
}

enum Hash {
    Sha256(String),
    Sha512(String),
}

/// Descarga a un archivo temporal, comprueba la huella y lo mueve a su sitio.
async fn download(app: &AppHandle, url: &str, dest: &Path, hash: Hash, label: &str, from: u32, to: u32) -> R<()> {
    if !host_allowed(url) {
        return Err("Descarga bloqueada: origen no permitido".into());
    }
    let mut resp = client()?.get(url).send().await.map_err(err("No se pudo descargar"))?;
    if !resp.status().is_success() {
        return Err(format!("La descarga falló ({})", resp.status()));
    }
    if !host_allowed(resp.url().as_str()) {
        return Err("Descarga bloqueada: redirección a un origen no permitido".into());
    }
    let total = resp.content_length().unwrap_or(0);
    if total > MAX_DOWNLOAD {
        return Err("Archivo demasiado grande".into());
    }
    let tmp = dest.with_extension("part");
    let mut file = std::fs::File::create(&tmp).map_err(err("No puedo escribir"))?;
    let mut s256 = Sha256::new();
    let mut s512 = Sha512::new();
    let mut got: u64 = 0;
    let mut last = 0u32;
    while let Some(chunk) = resp.chunk().await.map_err(err("Se cortó la descarga"))? {
        got += chunk.len() as u64;
        if got > MAX_DOWNLOAD {
            let _ = std::fs::remove_file(&tmp);
            return Err("Archivo demasiado grande".into());
        }
        s256.update(&chunk);
        s512.update(&chunk);
        file.write_all(&chunk).map_err(err("No puedo escribir"))?;
        if total > 0 {
            let pct = from + ((got as f64 / total as f64) * (to - from) as f64) as u32;
            if pct != last {
                last = pct;
                let _ = app.emit("create-progress", Progress {
                    pct,
                    msg: format!("{label} · {:.0} de {:.0} MB", got as f64 / 1048576.0, total as f64 / 1048576.0),
                });
            }
        }
    }
    drop(file);
    let ok = match &hash {
        Hash::Sha256(h) => hex::encode(s256.finalize()).eq_ignore_ascii_case(h),
        Hash::Sha512(h) => hex::encode(s512.finalize()).eq_ignore_ascii_case(h),
    };
    if !ok {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("{label}: la huella no coincide, archivo descartado"));
    }
    std::fs::rename(&tmp, dest).map_err(err("No puedo guardar"))?;
    Ok(())
}

// ---------------------------------------------------------------- crear

#[tauri::command]
async fn create_server(app: AppHandle, opts: NewServer) -> R<ServerMeta> {
    // Validación en el backend: nunca se confía en lo que manda la interfaz.
    if !valid_name(&opts.name) {
        return Err("El nombre solo puede tener letras, números, espacios, guiones y hasta 32 caracteres.".into());
    }
    if !KINDS.contains(&opts.kind.as_str()) || !VERSIONS.contains(&opts.version.as_str()) {
        return Err("Versión o motor no válidos.".into());
    }
    if !opts.eula {
        return Err("Tienes que aceptar la EULA de Minecraft para crear el servidor.".into());
    }
    if !(1..=200).contains(&opts.players) {
        return Err("Jugadores fuera de rango.".into());
    }
    let total = {
        let mut s = System::new();
        s.refresh_memory();
        s.total_memory() as f64 / GB
    };
    if !(1.0..=(total - 2.0).max(1.0)).contains(&opts.ram_gb) {
        return Err("RAM fuera de rango para este PC.".into());
    }
    if !["survival", "creative", "adventure"].contains(&opts.gamemode.as_str())
        || !["peaceful", "easy", "normal", "hard"].contains(&opts.difficulty.as_str())
    {
        return Err("Modo de juego o dificultad no válidos.".into());
    }
    if opts.seed.chars().count() > 32 || !opts.seed.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
        return Err("La semilla solo puede tener letras, números y guiones (máx. 32).".into());
    }
    let allowed: Vec<&str> = BUNDLED.iter().map(|(id, _)| *id).collect();
    if opts.plugins.iter().any(|p| !allowed.contains(&p.as_str())) {
        return Err("Plugin desconocido.".into());
    }

    let base = root(&app)?;
    // create_dir es atómico: si dos creaciones chocan, una recibe AlreadyExists y prueba otro nombre.
    let mut id = slug(&opts.name);
    let mut n = 2;
    loop {
        match std::fs::create_dir(base.join(&id)) {
            Ok(_) => break,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists && n < 1000 => {
                id = format!("{}-{}", slug(&opts.name), n);
                n += 1;
            }
            Err(e) => return Err(format!("No puedo crear la carpeta: {e}")),
        }
    }
    let dir = base.join(&id);
    std::fs::create_dir_all(dir.join("plugins")).map_err(err("No puedo crear la carpeta"))?;

    let res = build_server(&app, &opts, &id, &dir).await;
    if res.is_err() {
        // Si algo falla, no dejamos un servidor a medias.
        let _ = std::fs::remove_dir_all(&dir);
    }
    res
}

async fn build_server(app: &AppHandle, o: &NewServer, id: &str, dir: &Path) -> R<ServerMeta> {
    let emit = |pct: u32, msg: &str| {
        let _ = app.emit("create-progress", Progress { pct, msg: msg.to_string() });
    };
    emit(2, &format!("Buscando la última versión de {} {}", o.kind, o.version));
    let info: serde_json::Value = client()?
        .get(format!("https://fill.papermc.io/v3/projects/{}/versions/{}/builds/latest", o.kind, o.version))
        .send()
        .await
        .map_err(err("PaperMC no responde"))?
        .error_for_status()
        .map_err(|_| format!("{} todavía no tiene versión {}", o.kind, o.version))?
        .json()
        .await
        .map_err(err("Respuesta de PaperMC no válida"))?;
    let dl = &info["downloads"]["server:default"];
    let url = dl["url"].as_str().ok_or("PaperMC no dio la descarga")?;
    let sha = dl["checksums"]["sha256"].as_str().ok_or("PaperMC no dio la huella")?;
    let build = info["id"].as_u64().unwrap_or(0).to_string();
    download(app, url, &dir.join("server.jar"), Hash::Sha256(sha.into()), &format!("Descargando {} {}", o.kind, o.version), 5, 80).await?;

    // Plugins incluidos
    emit(82, "Copiando plugins incluidos");
    let res = app.path().resource_dir().map_err(err("recursos"))?.join("plugins");
    let mut wanted: Vec<String> = o.plugins.clone();
    if o.bedrock {
        wanted.extend(["geyser".into(), "floodgate".into()]);
    }
    if !o.online {
        wanted.extend(["authme".into(), "skins".into()]);
    }
    wanted.sort();
    wanted.dedup();
    let manifest: serde_json::Value = std::fs::read_to_string(res.join("plugins.json"))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .ok_or("Falta la lista de plugins del instalador")?;
    for (pid, file) in BUNDLED.iter() {
        if wanted.iter().any(|w| w == pid) {
            // Se comprueba la huella de cada plugin incluido antes de copiarlo.
            let data = std::fs::read(res.join(file)).map_err(err(&format!("No encuentro {file}")))?;
            let entry = manifest.as_array().and_then(|a| a.iter().find(|p| p["file"] == *file)).ok_or(format!("{file} no está en la lista"))?;
            let ok = if let Some(h) = entry["sha512"].as_str() {
                hex::encode(Sha512::digest(&data)).eq_ignore_ascii_case(h)
            } else if let Some(h) = entry["sha256"].as_str() {
                hex::encode(Sha256::digest(&data)).eq_ignore_ascii_case(h)
            } else {
                false
            };
            if !ok {
                return Err(format!("{file} está dañado o modificado. Reinstala Forja."));
            }
            std::fs::write(dir.join("plugins").join(file), &data).map_err(err(&format!("No puedo copiar {file}")))?;
        }
    }
    // bStats: Paper y varios plugins envían estadísticas anónimas a bstats.org. Se desactiva por privacidad.
    std::fs::create_dir_all(dir.join("plugins").join("bStats")).map_err(err("bStats"))?;
    std::fs::write(
        dir.join("plugins").join("bStats").join("config.yml"),
        "# Desactivado por Forja (privacidad)\nenabled: false\nlogFailedRequests: false\nlogSentData: false\nlogResponseStatusText: false\n",
    )
    .map_err(err("bStats"))?;

    // Chat de voz: Simple Voice Chat no se puede redistribuir, se baja de Modrinth al activarlo.
    if o.voice {
        emit(85, "Buscando Simple Voice Chat en Modrinth");
        let q = format!(
            "https://api.modrinth.com/v2/project/simple-voice-chat/version?loaders=%5B%22bukkit%22%2C%22paper%22%5D&game_versions=%5B%22{}%22%5D",
            o.version
        );
        let vers: serde_json::Value = client()?.get(q).send().await.map_err(err("Modrinth no responde"))?.json().await.map_err(err("Modrinth"))?;
        let v = vers.get(0).ok_or("Simple Voice Chat aún no tiene versión para esta versión de Minecraft")?;
        let files = v["files"].as_array().ok_or("Modrinth sin archivos")?;
        let f = files.iter().find(|f| f["primary"].as_bool() == Some(true)).or(files.first()).ok_or("Modrinth sin archivos")?;
        let url = f["url"].as_str().ok_or("Modrinth sin URL")?;
        let sha = f["hashes"]["sha512"].as_str().ok_or("Modrinth sin huella")?;
        download(app, url, &dir.join("plugins").join("voicechat.jar"), Hash::Sha512(sha.into()), "Descargando Simple Voice Chat", 86, 95).await?;
    }

    emit(96, "Escribiendo la configuración");
    let props = format!(
        "# Generado por Forja\nmotd={motd}\nserver-port=25565\nmax-players={players}\nonline-mode={online}\nwhite-list={wl}\nenforce-whitelist={wl}\nlevel-seed={seed}\ngamemode={gm}\ndifficulty={diff}\nallow-flight={cheats}\nenable-command-block={cheats}\nview-distance=8\nsimulation-distance=6\nspawn-protection=0\nsync-chunk-writes=false\n",
        motd = prop_escape(o.name.trim()),
        players = o.players,
        online = o.online,
        wl = o.whitelist,
        seed = o.seed,
        gm = o.gamemode,
        diff = o.difficulty,
        cheats = o.cheats,
    );
    std::fs::write(dir.join("server.properties"), props).map_err(err("server.properties"))?;
    // La persona aceptó la EULA en la app (casilla sin marcar por defecto).
    std::fs::write(
        dir.join("eula.txt"),
        format!("# Aceptada en Forja el {} (https://aka.ms/MinecraftEULA)\neula=true\n", chrono::Local::now().format("%Y-%m-%d %H:%M")),
    )
    .map_err(err("eula.txt"))?;

    let meta = ServerMeta {
        id: id.into(),
        name: o.name.trim().into(),
        version: o.version.clone(),
        kind: o.kind.clone(),
        build,
        players: o.players,
        ram_gb: (o.ram_gb * 2.0).round() / 2.0,
        bedrock: o.bedrock,
        online: o.online,
        voice: o.voice,
        whitelist: o.whitelist,
        plugins: wanted,
        created: chrono::Local::now().to_rfc3339(),
        seed: o.seed.clone(),
        gamemode: o.gamemode.clone(),
        difficulty: o.difficulty.clone(),
        cheats: o.cheats,
    };
    std::fs::write(dir.join("forja.json"), serde_json::to_string_pretty(&meta).map_err(err("json"))?).map_err(err("forja.json"))?;
    emit(100, "Listo");
    Ok(meta)
}

// ---------------------------------------------------------------- arrancar y parar

/// Lee "[12:00:01 INFO]: Steve joined the game" y devuelve "Steve".
/// Anclado al formato exacto del log para que nadie pueda falsificarlo escribiendo en el chat
/// (un mensaje de chat lleva "<Nombre>" y espacios, así que no pasa la validación del nombre).
fn parse_player(line: &str, suffix: &str) -> Option<String> {
    let rest = line.strip_suffix(suffix)?;
    if !rest.starts_with('[') {
        return None;
    }
    let (head, name) = rest.split_once("]: ")?;
    if !head.ends_with(" INFO") || head.len() > 20 {
        return None;
    }
    let bare = name.strip_prefix('.').unwrap_or(name);
    let ok = (1..=16).contains(&bare.len()) && bare.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    ok.then(|| name.to_string())
}

/// Lee líneas con un tope de tamaño para que una salida enorme no llene la memoria.
fn read_lines<R: std::io::Read>(r: R, mut f: impl FnMut(String)) {
    let mut reader = BufReader::new(r);
    let mut buf = Vec::with_capacity(512);
    loop {
        buf.clear();
        match reader.read_until(b'\n', &mut buf) {
            Ok(0) | Err(_) => break,
            Ok(_) => {
                buf.truncate(2000);
                let s = String::from_utf8_lossy(&buf).trim_end_matches(['\r', '\n']).to_string();
                f(s);
            }
        }
    }
}

static GENERATION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

// Job Object de Windows: si Forja se cierra de golpe, Windows apaga también los servidores
// (así no quedan procesos java ocultos ocupando el puerto).
#[cfg(windows)]
struct Job(windows_sys::Win32::Foundation::HANDLE);
#[cfg(windows)]
unsafe impl Send for Job {}
#[cfg(windows)]
unsafe impl Sync for Job {}

#[cfg(windows)]
fn job() -> Option<&'static Job> {
    use windows_sys::Win32::System::JobObjects::*;
    static JOB: std::sync::OnceLock<Option<Job>> = std::sync::OnceLock::new();
    JOB.get_or_init(|| unsafe {
        let h = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        if h.is_null() {
            return None;
        }
        let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        let ok = SetInformationJobObject(
            h,
            JobObjectExtendedLimitInformation,
            &info as *const _ as *const core::ffi::c_void,
            std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
        );
        (ok != 0).then_some(Job(h))
    })
    .as_ref()
}

#[cfg(windows)]
fn attach_to_job(child: &Child) {
    use std::os::windows::io::AsRawHandle;
    if let Some(j) = job() {
        unsafe {
            windows_sys::Win32::System::JobObjects::AssignProcessToJobObject(j.0, child.as_raw_handle() as _);
        }
    }
}

#[tauri::command]
fn start_server(app: AppHandle, id: String) -> R<()> {
    let dir = server_dir(&app, &id)?;
    let meta = read_meta(&dir)?;
    let state = app.state::<AppState>();
    {
        let map = state.running.lock().map_err(err("estado"))?;
        if map.contains_key(&id) {
            return Err("Ya está encendido".into());
        }
        if !map.is_empty() {
            return Err("Ya hay otro servidor encendido. Apágalo primero: usan el mismo puerto.".into());
        }
    }
    let java = java_info();
    if !java.found {
        return Err("No encuentro Java. Instala Java 25 (Temurin) y vuelve a intentarlo.".into());
    }
    if java.major < 25 {
        return Err(format!("Tienes Java {}. Minecraft 26 necesita Java 25 o superior.", java.major));
    }
    let mb = ((meta.ram_gb * 1024.0) as u64).max(1024);
    let mut cmd = Command::new("java");
    cmd.current_dir(&dir)
        .arg(format!("-Xms{mb}M"))
        .arg(format!("-Xmx{mb}M"))
        .args(JVM_FLAGS)
        .arg("-Dfile.encoding=UTF-8")
        .args(["-jar", "server.jar", "--nogui"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    hidden(&mut cmd);
    let mut child = cmd.spawn().map_err(err("No pude arrancar Java"))?;
    #[cfg(windows)]
    attach_to_job(&child);
    let stdin = child.stdin.take().ok_or("sin stdin")?;
    let stdout = child.stdout.take().ok_or("sin stdout")?;
    let stderr = child.stderr.take().ok_or("sin stderr")?;
    let pid = child.id();
    let gen = GENERATION.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let players = Arc::new(Mutex::new(Vec::<String>::new()));

    // Se registra ANTES de lanzar los lectores, para que un cierre inmediato no deje una entrada fantasma.
    state
        .running
        .lock()
        .map_err(err("estado"))?
        .insert(id.clone(), Running { child, stdin, started: Instant::now(), pid, gen, players: players.clone() });

    // Lector de la salida: manda cada línea a la interfaz y lleva la lista de jugadores.
    {
        let app = app.clone();
        let id = id.clone();
        let players = players.clone();
        std::thread::spawn(move || {
            read_lines(stdout, |line| {
                if let Some(p) = parse_player(&line, " joined the game") {
                    if let Ok(mut v) = players.lock() {
                        if !v.contains(&p) {
                            v.push(p);
                        }
                    }
                } else if let Some(p) = parse_player(&line, " left the game") {
                    if let Ok(mut v) = players.lock() {
                        v.retain(|x| x != &p);
                    }
                }
                let _ = app.emit("console", ConsoleLine { id: id.clone(), line });
            });
            // El proceso terminó: solo se quita la entrada de ESTE arranque.
            let st = app.state::<AppState>();
            let removed = st.running.lock().ok().and_then(|mut m| {
                if m.get(&id).map(|r| r.gen) == Some(gen) { m.remove(&id) } else { None }
            });
            if let Some(mut r) = removed {
                let _ = r.child.wait();
            }
            let _ = app.emit("server-exit", ConsoleLine { id: id.clone(), line: "El servidor se ha apagado.".into() });
        });
    }
    {
        let app = app.clone();
        let id = id.clone();
        std::thread::spawn(move || {
            read_lines(stderr, |line| {
                let _ = app.emit("console", ConsoleLine { id: id.clone(), line });
            });
        });
    }
    Ok(())
}

fn valid_command(cmd: &str) -> bool {
    let c = cmd.trim();
    !c.is_empty() && c.chars().count() <= 256 && !c.chars().any(|ch| ch.is_control())
}

fn write_cmd(app: &AppHandle, id: &str, cmd: &str) -> R<()> {
    let state = app.state::<AppState>();
    let mut map = state.running.lock().map_err(err("estado"))?;
    let r = map.get_mut(id).ok_or("El servidor está apagado")?;
    r.stdin.write_all(format!("{}\n", cmd.trim().trim_start_matches('/')).as_bytes()).map_err(err("No pude enviar el comando"))?;
    r.stdin.flush().map_err(err("No pude enviar el comando"))
}

#[tauri::command]
fn send_command(app: AppHandle, id: String, cmd: String) -> R<()> {
    if !valid_id(&id) || !valid_command(&cmd) {
        return Err("Comando no válido (máx. 256 caracteres, una línea).".into());
    }
    write_cmd(&app, &id, &cmd)
}

fn valid_player(p: &str) -> bool {
    let n = p.chars().count();
    (1..=32).contains(&n) && p.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.' || c == '*')
}

/// Acciones de un clic sobre un jugador. La interfaz nunca manda el comando: solo la acción y el nombre.
#[tauri::command]
fn player_action(app: AppHandle, id: String, player: String, action: String) -> R<()> {
    if !valid_id(&id) || !valid_player(&player) {
        return Err("Jugador no válido".into());
    }
    let cmd = match action.as_str() {
        "op" => format!("op {player}"),
        "deop" => format!("deop {player}"),
        "creative" => format!("gamemode creative {player}"),
        "survival" => format!("gamemode survival {player}"),
        "kick" => format!("kick {player} Expulsado desde Forja"),
        "ban" => format!("ban {player} Baneado desde Forja"),
        "whitelist" => format!("whitelist add {player}"),
        _ => return Err("Acción no válida".into()),
    };
    write_cmd(&app, &id, &cmd)
}

#[tauri::command]
fn stop_server(app: AppHandle, id: String) -> R<()> {
    if !valid_id(&id) {
        return Err("Servidor no válido".into());
    }
    write_cmd(&app, &id, "stop")?;
    // Si en 60 s no se ha apagado solo, se fuerza.
    let gen = app.state::<AppState>().running.lock().ok().and_then(|m| m.get(&id).map(|r| r.gen));
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(60));
        let st = app.state::<AppState>();
        if let Ok(mut m) = st.running.lock() {
            if let Some(r) = m.get_mut(&id) {
                if Some(r.gen) == gen {
                    let _ = r.child.kill();
                }
            }
        };
    });
    Ok(())
}

#[tauri::command]
fn server_stats(app: AppHandle, id: String) -> R<Stats> {
    let dir = server_dir(&app, &id)?;
    let meta = read_meta(&dir)?;
    let state = app.state::<AppState>();
    let (pid, up, players) = {
        let map = state.running.lock().map_err(err("estado"))?;
        match map.get(&id) {
            Some(r) => (Some(r.pid), r.started.elapsed().as_secs(), r.players.lock().map(|v| v.clone()).unwrap_or_default()),
            None => (None, 0, vec![]),
        }
    };
    let mut used = 0.0;
    if let Some(pid) = pid {
        let mut guard = state.sys.lock().map_err(err("estado"))?;
        let sys = guard.get_or_insert_with(System::new);
        let p = Pid::from_u32(pid);
        sys.refresh_processes(ProcessesToUpdate::Some(&[p]), true);
        if let Some(proc_) = sys.process(p) {
            used = proc_.memory() as f64 / GB;
        }
    }
    Ok(Stats {
        running: pid.is_some(),
        ram_used_gb: (used * 10.0).round() / 10.0,
        ram_max_gb: meta.ram_gb,
        uptime_secs: up,
        players,
        max_players: meta.players,
    })
}

// ---------------------------------------------------------------- copias y carpetas

#[tauri::command]
async fn backup_server(app: AppHandle, id: String) -> R<String> {
    let dir = server_dir(&app, &id)?;
    let running = app.state::<AppState>().running.lock().map_err(err("estado"))?.contains_key(&id);
    if running {
        write_cmd(&app, &id, "save-off")?;
        write_cmd(&app, &id, "save-all flush")?;
        tokio::time::sleep(Duration::from_secs(4)).await;
    }
    let d2 = dir.clone();
    let result = tauri::async_runtime::spawn_blocking(move || zip_worlds(&d2))
        .await
        .unwrap_or_else(|e| Err(format!("copia: {e}")));
    // Siempre se vuelve a activar el guardado automático, aunque la copia falle.
    if running {
        let _ = write_cmd(&app, &id, "save-on");
    }
    result
}

fn zip_worlds(dir: &Path) -> R<String> {
    let backups = dir.join("backups");
    std::fs::create_dir_all(&backups).map_err(err("backups"))?;
    let stamp = chrono::Local::now().format("%Y-%m-%d_%H-%M-%S").to_string();
    let mut name = format!("copia-{stamp}.zip");
    let mut n = 2;
    let file = loop {
        match std::fs::OpenOptions::new().write(true).create_new(true).open(backups.join(&name)) {
            Ok(f) => break f,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists && n < 100 => {
                name = format!("copia-{stamp}-{n}.zip");
                n += 1;
            }
            Err(e) => return Err(format!("No puedo crear la copia: {e}")),
        }
    };
    let mut zip = zip::ZipWriter::new(file);
    let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let mut count = 0;
    for world in ["world", "world_nether", "world_the_end"] {
        let wdir = dir.join(world);
        // No se siguen enlaces simbólicos ni uniones: la copia nunca sale de la carpeta del servidor.
        match std::fs::symlink_metadata(&wdir) {
            Ok(m) if m.is_dir() && !m.file_type().is_symlink() => {}
            _ => continue,
        }
        for e in walkdir::WalkDir::new(&wdir).follow_links(false).follow_root_links(false).into_iter().flatten() {
            let p = e.path();
            let rel = p.strip_prefix(dir).map_err(err("ruta"))?;
            let rel_s = rel.to_string_lossy().replace('\\', "/");
            if e.file_type().is_dir() {
                zip.add_directory(rel_s, opts).map_err(err("zip"))?;
            } else if e.file_type().is_file() {
                if p.file_name().and_then(|n| n.to_str()) == Some("session.lock") {
                    continue;
                }
                zip.start_file(rel_s, opts).map_err(err("zip"))?;
                let mut f = std::fs::File::open(p).map_err(err("leer"))?;
                std::io::copy(&mut f, &mut zip).map_err(err("zip"))?;
                count += 1;
            }
        }
    }
    zip.finish().map_err(err("zip"))?;
    if count == 0 {
        let _ = std::fs::remove_file(backups.join(&name));
        return Err("Todavía no hay mundo que copiar: enciende el servidor una vez.".into());
    }
    Ok(name)
}

#[tauri::command]
fn open_folder(app: AppHandle, id: Option<String>) -> R<()> {
    let dir = match id {
        Some(id) => server_dir(&app, &id)?,
        None => root(&app)?,
    };
    hidden(Command::new("explorer.exe").arg(&dir)).spawn().map_err(err("No pude abrir la carpeta"))?;
    Ok(())
}

#[tauri::command]
fn addresses(app: AppHandle, id: String) -> R<Addresses> {
    let meta = read_meta(&server_dir(&app, &id)?)?;
    let ip = local_ip_address::local_ip().map(|i| i.to_string()).unwrap_or_else(|_| "127.0.0.1".into());
    Ok(Addresses {
        local_ip: ip,
        java_port: 25565,
        bedrock_port: meta.bedrock.then_some(19132),
        voice_port: meta.voice.then_some(24454),
    })
}

/// Abre en el navegador solo enlaces de una lista fija (nunca una URL cualquiera de la interfaz).
#[tauri::command]
fn open_url(url: String) -> R<()> {
    const ALLOWED: [&str; 5] = [
        "https://aka.ms/MinecraftEULA",
        "https://modrinth.com/plugin/simple-voice-chat",
        "https://playit.gg/",
        "https://adoptium.net/",
        "https://github.com/theodoremeyer/simplevoicegeyser",
    ];
    if !ALLOWED.contains(&url.as_str()) {
        return Err("Enlace no permitido".into());
    }
    hidden(Command::new("explorer.exe").arg(&url)).spawn().map_err(err("No pude abrir el navegador"))?;
    Ok(())
}

/// Solo se llama cuando la persona pulsa "Ver mi IP pública". Consulta api.ipify.org.
#[tauri::command]
async fn public_ip() -> R<String> {
    let ip = reqwest::Client::builder()
        .user_agent(UA)
        .https_only(true)
        .timeout(Duration::from_secs(10))
        .build()
        .map_err(err("red"))?
        .get("https://api.ipify.org")
        .send()
        .await
        .map_err(err("Sin conexión"))?
        .text()
        .await
        .map_err(err("Sin respuesta"))?;
    let ip = ip.trim().to_string();
    if ip.len() > 45 || !ip.chars().all(|c| c.is_ascii_hexdigit() || c == '.' || c == ':') {
        return Err("Respuesta no válida".into());
    }
    Ok(ip)
}

// ---------------------------------------------------------------- arranque

fn stop_all(app: &AppHandle) {
    let state = app.state::<AppState>();
    let ids: Vec<String> = state.running.lock().map(|m| m.keys().cloned().collect()).unwrap_or_default();
    for id in &ids {
        let _ = write_cmd(app, id, "stop");
    }
    // Espera hasta 30 s a que guarden el mundo
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        let alive = state
            .running
            .lock()
            .map(|mut m| {
                m.retain(|_, r| matches!(r.child.try_wait(), Ok(None)));
                m.len()
            })
            .unwrap_or(0);
        if alive == 0 || Instant::now() > deadline {
            break;
        }
        std::thread::sleep(Duration::from_millis(300));
    }
    if let Ok(mut m) = state.running.lock() {
        for r in m.values_mut() {
            let _ = r.child.kill();
        }
    };
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(AppState::default())
        .invoke_handler(tauri::generate_handler![
            system_info,
            list_servers,
            bundled_plugins,
            create_server,
            start_server,
            send_command,
            player_action,
            stop_server,
            server_stats,
            backup_server,
            open_folder,
            addresses,
            public_ip,
            open_url
        ])
        .build(tauri::generate_context!())
        .expect("no se pudo iniciar Forja")
        .run(|app, event| {
            if let RunEvent::ExitRequested { .. } = event {
                stop_all(app);
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_y_nombres() {
        assert!(valid_id("los-pibes"));
        assert!(!valid_id("../etc"));
        assert!(!valid_id("A"));
        assert!(valid_name("Los Pibes SMP"));
        assert!(!valid_name("a/b"));
        assert!(!valid_name(""));
        assert_eq!(slug("Creativo con la Familia"), "creativo-con-la-familia");
        assert_eq!(slug("Año ñandú"), "ano-nandu");
        assert_eq!(slug("///"), "servidor");
    }

    #[test]
    fn comandos_y_hosts() {
        assert!(valid_command("say hola"));
        assert!(!valid_command("say a\nstop"));
        assert!(!valid_command(""));
        assert!(host_allowed("https://cdn.modrinth.com/data/x.jar"));
        assert!(!host_allowed("http://cdn.modrinth.com/x"));
        assert!(!host_allowed("https://cdn.modrinth.com.evil.example/x"));
    }

    #[test]
    fn jugadores() {
        assert_eq!(parse_player("[12:00:01 INFO]: Steve joined the game", " joined the game").as_deref(), Some("Steve"));
        assert_eq!(parse_player("[12:00:01 INFO]: .BedrockGuy joined the game", " joined the game").as_deref(), Some(".BedrockGuy"));
        // Falsificación desde el chat: no debe contar
        assert_eq!(parse_player("[12:00:01 INFO]: <Eve> x: Notch joined the game", " joined the game"), None);
        assert_eq!(parse_player("[12:00:01 INFO]: <Eve> Notch joined the game", " joined the game"), None);
        assert_eq!(parse_player("[12:00:01 INFO]: Steve joined the game!!", " joined the game"), None);
        assert_eq!(slug("NUL"), "nul-srv");
    }

    #[test]
    fn propiedades() {
        assert_eq!(prop_escape("Año = 1"), "A\\u00f1o \\= 1");
    }
}
