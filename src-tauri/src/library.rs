use crate::{bg, client, data, s};
use std::{fs, path::{Component, Path, PathBuf}};

pub fn instance(app: &tauri::AppHandle, id: &str) -> Result<PathBuf, String> {
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric()) { return Err("Instancia no válida".into()); }
    Ok(data(app)?.join("instances").join(id))
}

fn copy(from: &Path, to: &Path) -> Result<(), String> {
    fs::create_dir_all(to).map_err(s)?;
    for e in fs::read_dir(from).map_err(s)?.flatten() {
        let kind = e.file_type().map_err(s)?;
        if kind.is_dir() { copy(&e.path(), &to.join(e.file_name()))?; }
        else if kind.is_file() { fs::copy(e.path(), to.join(e.file_name())).map_err(s)?; }
    }
    Ok(())
}

#[tauri::command]
pub async fn duplicate(app: tauri::AppHandle, from: String, to: String) -> Result<(), String> {
    bg(move || {
        let src = instance(&app, &from)?;
        if src.exists() { copy(&src, &instance(&app, &to)?)?; }
        Ok(())
    }).await
}

#[tauri::command]
pub fn mods(app: tauri::AppHandle, id: String) -> Result<Vec<String>, String> {
    let Ok(dir) = fs::read_dir(instance(&app, &id)?.join("mods")) else { return Ok(Vec::new()) };
    let mut out: Vec<String> = dir.flatten().map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".jar") || n.ends_with(".jar.disabled")).collect();
    out.sort();
    Ok(out)
}

#[tauri::command]
pub fn mod_toggle(app: tauri::AppHandle, id: String, name: String) -> Result<(), String> {
    if !Path::new(&name).components().all(|c| matches!(c, Component::Normal(_))) { return Err("Mod no válido".into()); }
    let dir = instance(&app, &id)?.join("mods");
    let next = name.strip_suffix(".disabled").map(String::from).unwrap_or_else(|| format!("{name}.disabled"));
    fs::rename(dir.join(&name), dir.join(next)).map_err(s)
}

#[tauri::command]
pub async fn versions() -> Result<Vec<String>, String> {
    bg(|| {
        let v: serde_json::Value = client()?.get("https://piston-meta.mojang.com/mc/game/version_manifest_v2.json").send().map_err(s)?.json().map_err(s)?;
        Ok(v["versions"].as_array().into_iter().flatten().take_while(|x| x["id"] != "1.18.2")
            .filter(|x| x["type"] == "release").filter_map(|x| x["id"].as_str().map(String::from)).collect())
    }).await
}
