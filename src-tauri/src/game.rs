use crate::{auth, client, data, s, Instance};
use serde_json::Value;
use sha1::{Digest, Sha1};
use std::{fs, path::{Component, Path, PathBuf}, process::Command, sync::{atomic::{AtomicBool, Ordering}, Mutex}, thread, time::Duration};
use tauri::{Emitter, Manager};

pub struct File { pub url: String, pub path: PathBuf, pub sha1: Option<String>, pub size: Option<u64> }

fn json(url: &str) -> Result<Value, String> {
    client()?.get(url).send().and_then(|r| r.error_for_status()).map_err(s)?.json().map_err(s)
}
fn st(v: &Value) -> Result<&str, String> { v.as_str().ok_or_else(|| "Datos de versión incompletos".into()) }

pub fn safe(base: &Path, rel: &str) -> Result<PathBuf, String> {
    if Path::new(rel).components().all(|c| matches!(c, Component::Normal(_))) { Ok(base.join(rel)) } else { Err(format!("Ruta no válida: {rel}")) }
}

pub fn fetch(f: &File) -> Result<(), String> {
    let good = |b: &[u8]| f.sha1.as_ref().map_or(true, |h| format!("{:x}", Sha1::digest(b)) == *h);
    if let Ok(meta) = fs::metadata(&f.path) {
        let ok = match f.size { Some(n) => meta.len() == n, None => good(&fs::read(&f.path).map_err(s)?) };
        if ok { return Ok(()); }
    }
    let bytes = client()?.get(&f.url).send().and_then(|r| r.error_for_status()).and_then(|r| r.bytes()).map_err(s)?;
    if !good(&bytes) { return Err(format!("Descarga dañada: {}", f.url)); }
    fs::create_dir_all(f.path.parent().ok_or("Ruta sin carpeta")?).map_err(s)?;
    let tmp = f.path.with_extension("part");
    fs::write(&tmp, &bytes).map_err(s)?;
    fs::rename(tmp, &f.path).map_err(s)
}

fn download(files: Vec<File>, app: Option<&tauri::AppHandle>) -> Result<(), String> {
    let total = files.len().max(1);
    let done = std::sync::atomic::AtomicUsize::new(0);
    let queue = Mutex::new(files.into_iter());
    let error = Mutex::new(None);
    thread::scope(|sc| {
        for _ in 0..12 {
            sc.spawn(|| loop {
                let next = queue.lock().unwrap().next();
                let Some(f) = next else { break };
                if error.lock().unwrap().is_some() { break; }
                if let Err(e) = fetch(&f).or_else(|_| fetch(&f)).or_else(|_| fetch(&f)) { *error.lock().unwrap() = Some(e); }
                let n = done.fetch_add(1, Ordering::SeqCst) + 1;
                if n * 100 / total != (n - 1) * 100 / total {
                    if let Some(a) = app { let _ = a.emit("progress", format!("Descargando {}%", n * 100 / total)); }
                }
            });
        }
    });
    error.into_inner().unwrap().map_or(Ok(()), Err)
}

fn allowed(v: &Value) -> bool {
    let Some(rules) = v["rules"].as_array() else { return true };
    let mut ok = false;
    for r in rules {
        let os = &r["os"];
        let hit = r["features"].is_null() && os["name"].as_str().map_or(true, |n| n == "windows") && os["arch"].as_str().map_or(true, |a| a != "x86");
        if hit { ok = r["action"] == "allow"; }
    }
    ok
}

fn args(list: &Value, out: &mut Vec<String>) {
    for a in list.as_array().into_iter().flatten() {
        if let Some(x) = a.as_str() { out.push(x.into()); continue; }
        if !allowed(a) { continue; }
        match &a["value"] {
            Value::String(x) => out.push(x.clone()),
            v => out.extend(v.as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from))),
        }
    }
}

fn maven(name: &str) -> Result<String, String> {
    let p: Vec<&str> = name.split(':').collect();
    if p.len() < 3 { return Err(format!("Librería no válida: {name}")); }
    let extra = p.get(3).map(|c| format!("-{c}")).unwrap_or_default();
    Ok(format!("{}/{}/{}/{}-{}{extra}.jar", p[0].replace('.', "/"), p[1], p[2], p[1], p[2]))
}

pub fn performance_mods(mc: &str, dir: &Path) -> Result<(), String> {
    if dir.exists() { return Ok(()); }
    let mut files = Vec::new();
    for slug in ["sodium", "lithium", "ferrite-core"] {
        let list: Value = client()?.get(format!("https://api.modrinth.com/v2/project/{slug}/version"))
            .query(&[("game_versions", format!("[\"{mc}\"]")), ("loaders", "[\"fabric\"]".to_string())])
            .send().map_err(s)?.json().map_err(s)?;
        let Some(f) = list[0]["files"].as_array().and_then(|a| a.iter().find(|f| f["primary"] == true).or(a.first())) else { continue };
        files.push(File { url: st(&f["url"])?.into(), path: safe(dir, st(&f["filename"])?)?, sha1: f["hashes"]["sha1"].as_str().map(String::from), size: None });
    }
    download(files, None)?;
    fs::create_dir_all(dir).map_err(s)
}

#[derive(serde::Deserialize)]
pub struct Options { ram: u32, width: u32, height: u32, jvm: String, minimize: bool }

static STOP: AtomicBool = AtomicBool::new(false);

fn run(app: &tauri::AppHandle, inst: Instance, opt: Options) -> Result<u64, String> {
    let step = |t: &str| { let _ = app.emit("progress", t); };
    if inst.id.is_empty() || !inst.id.chars().all(|c| c.is_ascii_alphanumeric()) { return Err("Instancia no válida".into()); }
    let root = data(app)?;
    let libs = root.join("libraries");
    let game = root.join("instances").join(&inst.id);
    fs::create_dir_all(&game).map_err(s)?;

    step("Iniciando sesión…");
    let user = auth::session(app)?;

    step("Leyendo la versión…");
    let manifest = json("https://piston-meta.mojang.com/mc/game/version_manifest_v2.json")?;
    let entry = manifest["versions"].as_array().and_then(|a| a.iter().find(|v| v["id"] == inst.version.as_str())).ok_or("Esa versión de Minecraft no existe")?;
    let v = json(st(&entry["url"])?)?;
    let mut main = st(&v["mainClass"])?.to_string();
    let (mut jvm, mut play) = (Vec::new(), Vec::new());
    args(&v["arguments"]["jvm"], &mut jvm);
    args(&v["arguments"]["game"], &mut play);
    if jvm.is_empty() { return Err("Por ahora solo Minecraft 1.19 o más nuevo".into()); }

    let jar = root.join("versions").join(&inst.version).join("client.jar");
    let c = &v["downloads"]["client"];
    let mut files = vec![File { url: st(&c["url"])?.into(), path: jar.clone(), sha1: c["sha1"].as_str().map(String::from), size: c["size"].as_u64() }];
    let mut cp = Vec::new();
    for l in v["libraries"].as_array().into_iter().flatten().filter(|l| allowed(l)) {
        if !l["natives"].is_null() { return Err("Por ahora solo Minecraft 1.19 o más nuevo".into()); }
        let a = &l["downloads"]["artifact"];
        let path = safe(&libs, st(&a["path"])?)?;
        cp.push(path.clone());
        files.push(File { url: st(&a["url"])?.into(), path, sha1: a["sha1"].as_str().map(String::from), size: None });
    }

    let meta = match inst.loader.as_str() {
        "Fabric" => Some("https://meta.fabricmc.net/v2/versions/loader"),
        "Quilt" => Some("https://meta.quiltmc.org/v3/versions/loader"),
        "Vanilla" => None,
        _ => return Err("Ese loader llega en la próxima fase".into()),
    };
    if let Some(base) = meta {
        let list = json(&format!("{base}/{}", inst.version))?;
        let pick = list.as_array().and_then(|a| a.iter().find(|x| !st(&x["loader"]["version"]).unwrap_or("beta").contains("beta"))).ok_or("No hay loader para esa versión")?;
        let profile = json(&format!("{base}/{}/{}/profile/json", inst.version, st(&pick["loader"]["version"])?))?;
        main = st(&profile["mainClass"])?.into();
        args(&profile["arguments"]["jvm"], &mut jvm);
        args(&profile["arguments"]["game"], &mut play);
        for l in profile["libraries"].as_array().into_iter().flatten() {
            let rel = maven(st(&l["name"])?)?;
            let path = safe(&libs, &rel)?;
            cp.push(path.clone());
            files.push(File { url: format!("{}/{rel}", st(&l["url"])?.trim_end_matches('/')), path, sha1: l["sha1"].as_str().map(String::from), size: None });
        }
    }
    cp.push(jar);

    step("Preparando Java…");
    let component = v["javaVersion"]["component"].as_str().unwrap_or("java-runtime-delta");
    let all = json("https://launchermeta.mojang.com/v1/products/java-runtime/2ec0cc96c44e5a76b9c8b7c39df7210883d12871/all.json")?;
    let runtime = json(st(&all["windows-x64"][component][0]["manifest"]["url"])?)?;
    let java = root.join("java").join(component);
    for (rel, f) in runtime["files"].as_object().ok_or("Java sin archivos")? {
        if f["type"] != "file" { continue; }
        let raw = &f["downloads"]["raw"];
        files.push(File { url: st(&raw["url"])?.into(), path: safe(&java, rel)?, sha1: raw["sha1"].as_str().map(String::from), size: raw["size"].as_u64() });
    }

    step("Descargando archivos… (la primera vez tarda)");
    let assets = root.join("assets");
    let index_id = st(&v["assetIndex"]["id"])?;
    let index = File { url: st(&v["assetIndex"]["url"])?.into(), path: safe(&assets.join("indexes"), &format!("{index_id}.json"))?, sha1: v["assetIndex"]["sha1"].as_str().map(String::from), size: None };
    fetch(&index)?;
    let objects: Value = serde_json::from_slice(&fs::read(&index.path).map_err(s)?).map_err(s)?;
    let mut seen = std::collections::HashSet::new();
    for o in objects["objects"].as_object().ok_or("Índice vacío")?.values() {
        let h = st(&o["hash"])?;
        if h.len() != 40 || !seen.insert(h) { continue; }
        files.push(File { url: format!("https://resources.download.minecraft.net/{}/{h}", &h[..2]), path: assets.join("objects").join(&h[..2]).join(h), sha1: Some(h.into()), size: o["size"].as_u64() });
    }
    download(files, Some(app))?;

    if inst.loader == "Fabric" {
        step("Instalando mods de rendimiento…");
        if performance_mods(&inst.version, &game.join("mods")).is_err() { step("No se pudieron bajar los mods de rendimiento"); }
    }

    let classpath = cp.iter().map(|p| p.to_string_lossy()).collect::<Vec<_>>().join(";");
    let fill = |a: &String| {
        let mut x = a.clone();
        for (k, val) in [
            ("natives_directory", game.join("natives").to_string_lossy().into_owned()),
            ("library_directory", libs.to_string_lossy().into_owned()),
            ("classpath_separator", ";".into()), ("classpath", classpath.clone()),
            ("launcher_name", "SimplyClient".into()), ("launcher_version", app.package_info().version.to_string()),
            ("auth_player_name", user.name.clone()), ("auth_uuid", user.uuid.clone()), ("auth_access_token", user.token.clone()),
            ("auth_xuid", "0".into()), ("clientid", auth::AZURE_ID.into()), ("user_type", "msa".into()),
            ("version_name", inst.version.clone()), ("version_type", "release".into()),
            ("game_directory", game.to_string_lossy().into_owned()),
            ("assets_root", assets.to_string_lossy().into_owned()), ("assets_index_name", index_id.into()),
        ] { x = x.replace(&format!("${{{k}}}"), &val); }
        x
    };
    STOP.store(false, Ordering::SeqCst);
    let log = fs::File::create(game.join("game.log")).map_err(s)?;
    let mut child = Command::new(java.join("bin").join("javaw.exe"))
        .args(["-Xms512M", "-XX:+UseG1GC", "-XX:MaxGCPauseMillis=40"])
        .arg(format!("-Xmx{}M", opt.ram.clamp(1024, 16384)))
        .args(opt.jvm.split_whitespace())
        .args(jvm.iter().map(&fill)).arg(&main).args(play.iter().map(&fill))
        .args(["--width".to_string(), opt.width.to_string(), "--height".to_string(), opt.height.to_string()])
        .current_dir(&game).stdout(log.try_clone().map_err(s)?).stderr(log)
        .spawn().map_err(s)?;

    step("En ejecución");
    let started = std::time::Instant::now();
    crate::rpc::playing(Some(format!("{} {}", inst.version, inst.loader)));
    let window = app.get_webview_window("main");
    if let Some(w) = window.as_ref().filter(|_| opt.minimize) { let _ = w.minimize(); }
    let (status, stopped) = loop {
        if let Some(x) = child.try_wait().map_err(s)? { break (x, false); }
        if STOP.load(Ordering::SeqCst) {
            child.kill().map_err(s)?;
            break (child.wait().map_err(s)?, true);
        }
        thread::sleep(Duration::from_millis(250));
    };
    if let Some(w) = &window { let _ = w.unminimize(); }
    if !status.success() && !stopped { return Err(format!("Minecraft se cerró con un error. Mirá {}", game.join("game.log").display())); }
    Ok(started.elapsed().as_secs())
}

#[tauri::command]
pub async fn play(app: tauri::AppHandle, instance: Instance, options: Options) -> Result<u64, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let result = run(&app, instance, options);
        crate::rpc::playing(None);
        result
    }).await.map_err(s)?
}

#[tauri::command]
pub fn stop() {
    STOP.store(true, Ordering::SeqCst);
}

#[tauri::command]
pub fn open_folder(app: tauri::AppHandle, id: String) -> Result<(), String> {
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric()) { return Err("Instancia no válida".into()); }
    let dir = data(&app)?.join("instances").join(id);
    fs::create_dir_all(&dir).map_err(s)?;
    open::that(dir).map_err(s)
}
