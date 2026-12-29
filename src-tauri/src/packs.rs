// Modpacks .mrpack y copias de seguridad de instancias
use crate::{bg, client, data, game, library::instance, s};
use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::{json, Value};
use std::{fs, io::{Cursor, Read, Seek, Write}, path::{Path, PathBuf}, time::{SystemTime, UNIX_EPOCH}};
use zip::{write::SimpleFileOptions, ZipArchive, ZipWriter};

fn stamp() -> Result<u128, String> { Ok(SystemTime::now().duration_since(UNIX_EPOCH).map_err(s)?.as_millis()) }

// Extrae las entradas que empiezan con "prefix"; enclosed_name evita salir de la carpeta
fn extract<R: Read + Seek>(zip: &mut ZipArchive<R>, prefix: &str, to: &Path) -> Result<(), String> {
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).map_err(s)?;
        let Some(path) = f.enclosed_name() else { continue };
        let Ok(rel) = path.strip_prefix(prefix) else { continue };
        let out = to.join(rel);
        if f.is_dir() { fs::create_dir_all(out).map_err(s)?; continue; }
        if let Some(p) = out.parent() { fs::create_dir_all(p).map_err(s)?; }
        std::io::copy(&mut f, &mut fs::File::create(out).map_err(s)?).map_err(s)?;
    }
    Ok(())
}

fn import(app: &tauri::AppHandle, bytes: Vec<u8>) -> Result<Value, String> {
    let mut zip = ZipArchive::new(Cursor::new(bytes)).map_err(|_| "El archivo no es un modpack válido".to_string())?;
    let mut text = String::new();
    zip.by_name("modrinth.index.json").map_err(|_| "Falta modrinth.index.json (solo .mrpack)".to_string())?.read_to_string(&mut text).map_err(s)?;
    let index: Value = serde_json::from_str(&text).map_err(s)?;
    let deps = &index["dependencies"];
    let version = deps["minecraft"].as_str().ok_or("El pack no indica la versión")?;
    let loader = if deps["fabric-loader"].is_string() { "Fabric" } else if deps["quilt-loader"].is_string() { "Quilt" }
        else if deps["forge"].is_string() || deps["neoforge"].is_string() { return Err("Los packs de Forge y NeoForge todavía no se admiten".into()) } else { "Vanilla" };
    let id = format!("p{:x}", stamp()?);
    let dir = instance(app, &id)?;
    let allowed = ["https://cdn.modrinth.com/", "https://github.com/", "https://raw.githubusercontent.com/", "https://gitlab.com/"];
    let mut files = Vec::new();
    for f in index["files"].as_array().into_iter().flatten() {
        if f["env"]["client"] == "unsupported" { continue; }
        let url = f["downloads"][0].as_str().filter(|u| allowed.iter().any(|a| u.starts_with(a))).ok_or("El pack descarga desde un sitio no permitido")?;
        let sha1 = f["hashes"]["sha1"].as_str().ok_or("Archivo sin suma de verificación")?;
        files.push(game::File { url: url.into(), path: game::safe(&dir, f["path"].as_str().ok_or("Ruta vacía")?)?, sha1: Some(sha1.into()), size: None });
    }
    game::download(files, None)?;
    extract(&mut zip, "overrides", &dir)?;
    extract(&mut zip, "client-overrides", &dir)?;
    Ok(json!({"id": id, "name": index["name"].as_str().unwrap_or("Modpack").chars().take(40).collect::<String>(), "version": version, "loader": loader}))
}

#[tauri::command]
pub async fn pack_import(app: tauri::AppHandle, data_url: String) -> Result<Value, String> {
    bg(move || import(&app, STANDARD.decode(data_url.split_once(',').ok_or("Archivo no válido")?.1).map_err(s)?)).await
}

#[tauri::command]
pub async fn pack_install(app: tauri::AppHandle, project: String) -> Result<Value, String> {
    bg(move || {
        if !project.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') { return Err("Pack no válido".into()); }
        let list: Value = client()?.get(format!("https://api.modrinth.com/v2/project/{project}/version"))
            .query(&[("loaders", r#"["fabric","quilt"]"#)]).send().and_then(|r| r.error_for_status()).map_err(s)?.json().map_err(s)?;
        let url = list[0]["files"][0]["url"].as_str().filter(|u| u.starts_with("https://cdn.modrinth.com/")).ok_or("No hay versión compatible")?;
        let bytes = client()?.get(url).send().and_then(|r| r.error_for_status()).and_then(|r| r.bytes()).map_err(s)?;
        import(&app, bytes.to_vec())
    }).await
}

const KEEP: [&str; 3] = ["saves", "config", "options.txt"];

fn add<W: Write + Seek>(zip: &mut ZipWriter<W>, root: &Path, path: &Path) -> Result<(), String> {
    if path.is_dir() {
        for e in fs::read_dir(path).map_err(s)?.flatten() { add(zip, root, &e.path())?; }
    } else if path.is_file() && path.file_name().is_some_and(|n| n != "session.lock") {
        let name = path.strip_prefix(root).map_err(s)?.to_string_lossy().replace('\\', "/");
        zip.start_file(name, SimpleFileOptions::default()).map_err(s)?;
        std::io::copy(&mut fs::File::open(path).map_err(s)?, zip).map_err(s)?;
    }
    Ok(())
}

fn folder(app: &tauri::AppHandle, id: &str) -> Result<PathBuf, String> {
    instance(app, id)?; // valida el id
    let d = data(app)?.join("backups").join(id);
    fs::create_dir_all(&d).map_err(s)?;
    Ok(d)
}

fn make(app: &tauri::AppHandle, id: &str) -> Result<(), String> {
    let root = instance(app, id)?;
    if !KEEP.iter().any(|k| root.join(k).exists()) { return Err("No hay mundos ni ajustes para copiar".into()); }
    let mut zip = ZipWriter::new(fs::File::create(folder(app, id)?.join(format!("{}.zip", stamp()?))).map_err(s)?);
    for k in KEEP { add(&mut zip, &root, &root.join(k))?; }
    zip.finish().map_err(s)?;
    Ok(())
}

#[tauri::command]
pub async fn backup(app: tauri::AppHandle, id: String) -> Result<(), String> { bg(move || make(&app, &id)).await }

#[tauri::command]
pub fn backups(app: tauri::AppHandle, id: String) -> Result<Vec<String>, String> {
    let mut v: Vec<String> = fs::read_dir(folder(&app, &id)?).map_err(s)?.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    v.sort_by(|a, b| b.cmp(a));
    Ok(v)
}

#[tauri::command]
pub async fn restore(app: tauri::AppHandle, id: String, name: String) -> Result<(), String> {
    bg(move || {
        let mut zip = ZipArchive::new(fs::File::open(game::safe(&folder(&app, &id)?, &name)?).map_err(s)?).map_err(s)?;
        let root = instance(&app, &id)?;
        // lo actual se mueve a la papelera antes de restaurar
        let old = data(&app)?.join("trash").join(format!("{id}-{}", stamp()?));
        fs::create_dir_all(&old).map_err(s)?;
        for k in KEEP { if root.join(k).exists() { fs::rename(root.join(k), old.join(k)).map_err(s)?; } }
        extract(&mut zip, "", &root)
    }).await
}
