use crate::{bg, client, data, game, library::instance, s};
use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::{json, Value};
use std::{collections::HashSet, fs};

fn get(url: &str, query: &[(&str, String)]) -> Result<Value, String> {
    client()?.get(url).query(query).send().and_then(|r| r.error_for_status()).map_err(s)?.json().map_err(s)
}

#[tauri::command]
pub async fn news() -> Result<Value, String> {
    bg(|| {
        let m = get("https://launchercontent.mojang.com/news.json", &[])?;
        let mut list = m["entries"].as_array().cloned().unwrap_or_default();
        list.sort_by(|a, b| b["date"].as_str().cmp(&a["date"].as_str()));
        let minecraft: Vec<Value> = list.iter().take(25).map(|e| json!({"title": e["title"], "date": e["date"], "text": e["text"], "tag": e["category"], "link": e["readMoreLink"],
            "image": e["newsPageImage"]["url"].as_str().map(|u| format!("https://launchercontent.mojang.com{u}"))})).collect();
        let releases = get("https://api.github.com/repos/peeksupport/Simply-Client/releases", &[]).unwrap_or_default();
        let own: Vec<Value> = releases.as_array().into_iter().flatten().take(10).map(|r| json!({"title": r["name"], "date": r["published_at"], "text": r["body"], "tag": "Simply Client", "link": r["html_url"]})).collect();
        Ok(json!({"minecraft": minecraft, "client": own}))
    }).await
}

#[tauri::command]
pub fn open_url(url: String) -> Result<(), String> {
    let ok = ["https://www.minecraft.net/", "https://minecraft.net/", "https://aka.ms/", "https://github.com/peeksupport/"];
    if !ok.iter().any(|p| url.starts_with(p)) { return Err("Enlace no permitido".into()); }
    open::that(url).map_err(s)
}

#[tauri::command]
pub fn open_data(app: tauri::AppHandle) -> Result<(), String> {
    open::that(data(&app)?).map_err(s)
}

fn loaders(kind: &str, loader: &str) -> Option<&'static str> {
    match (kind, loader) {
        ("mod", "Quilt") => Some(r#"["quilt","fabric"]"#),
        ("mod", _) => Some(r#"["fabric"]"#),
        ("resourcepack", _) => Some(r#"["minecraft"]"#),
        _ => None,
    }
}

#[tauri::command]
pub async fn mod_search(query: String, kind: String, version: String, loader: String, category: String) -> Result<Value, String> {
    bg(move || {
        let mut facets = vec![vec![format!("project_type:{kind}")]];
        if kind != "modpack" { facets.push(vec![format!("versions:{version}")]); }
        if kind == "mod" || kind == "modpack" {
            let mut l = vec!["categories:fabric".to_string()];
            if loader == "Quilt" { l.push("categories:quilt".into()); }
            facets.push(l);
        }
        if !category.is_empty() { facets.push(vec![format!("categories:{category}")]); }
        let r = get("https://api.modrinth.com/v2/search", &[("query", query), ("limit", "30".into()), ("facets", serde_json::to_string(&facets).map_err(s)?)])?;
        Ok(r["hits"].clone())
    }).await
}

#[tauri::command]
pub async fn mod_install(app: tauri::AppHandle, id: String, project: String, kind: String, version: String, loader: String) -> Result<(), String> {
    bg(move || {
        let folder = match kind.as_str() { "mod" => "mods", "resourcepack" => "resourcepacks", "shader" => "shaderpacks", _ => return Err("Tipo no válido".into()) };
        if kind == "mod" && loader == "Vanilla" { return Err("Los mods necesitan una instancia Fabric o Quilt".into()); }
        let root = instance(&app, &id)?;
        let dir = root.join(folder);
        if kind == "mod" && loader == "Fabric" { game::performance_mods(&version, &dir)?; }
        let mut queue = vec![project];
        let mut seen = HashSet::new();
        while let Some(p) = queue.pop() {
            if seen.len() > 30 || !p.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') || !seen.insert(p.clone()) { continue; }
            let mut q = vec![("game_versions", json!([version]).to_string())];
            if let Some(l) = loaders(&kind, &loader) { q.push(("loaders", l.to_string())); }
            let list = get(&format!("https://api.modrinth.com/v2/project/{p}/version"), &q)?;
            let v = &list[0];
            let f = v["files"].as_array().and_then(|a| a.iter().find(|f| f["primary"] == true).or(a.first())).ok_or("No hay una versión compatible")?;
            let url = f["url"].as_str().filter(|u| u.starts_with("https://cdn.modrinth.com/")).ok_or("Descarga no válida")?;
            let name = f["filename"].as_str().ok_or("Archivo sin nombre")?;
            if !f["hashes"]["sha1"].is_string() { return Err("Descarga sin suma de verificación".into()); }
            if !dir.join(format!("{name}.disabled")).exists() {
                game::fetch(&game::File { url: url.into(), path: game::safe(&dir, name)?, sha1: f["hashes"]["sha1"].as_str().map(String::from), size: None })?;
            }
            for d in v["dependencies"].as_array().into_iter().flatten().filter(|d| d["dependency_type"] == "required") {
                if let Some(x) = d["project_id"].as_str() { queue.push(x.into()); }
            }
        }
        Ok(())
    }).await
}

#[tauri::command]
pub fn screenshots(app: tauri::AppHandle) -> Result<Vec<(String, String)>, String> {
    let mut out = Vec::new();
    let Ok(all) = fs::read_dir(data(&app)?.join("instances")) else { return Ok(out) };
    for i in all.flatten() {
        let Ok(shots) = fs::read_dir(i.path().join("screenshots")) else { continue };
        for f in shots.flatten() {
            let name = f.file_name().to_string_lossy().into_owned();
            if name.ends_with(".png") { out.push((i.file_name().to_string_lossy().into_owned(), name)); }
        }
    }
    out.sort_by(|a, b| b.1.cmp(&a.1));
    out.truncate(60);
    Ok(out)
}

#[tauri::command]
pub async fn screenshot(app: tauri::AppHandle, id: String, name: String) -> Result<String, String> {
    bg(move || {
        let bytes = fs::read(game::safe(&instance(&app, &id)?.join("screenshots"), &name)?).map_err(s)?;
        Ok(format!("data:image/png;base64,{}", STANDARD.encode(bytes)))
    }).await
}

#[tauri::command]
pub fn screenshot_delete(app: tauri::AppHandle, id: String, name: String) -> Result<(), String> {
    fs::remove_file(game::safe(&instance(&app, &id)?.join("screenshots"), &name)?).map_err(s)
}
