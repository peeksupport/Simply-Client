use crate::{data, library::instance, s};
use base64::{engine::general_purpose::STANDARD, Engine};
use std::fs;
use tauri::Manager;

#[tauri::command]
pub fn logs(app: tauri::AppHandle, id: String) -> Result<String, String> {
    let bytes = fs::read(instance(&app, &id)?.join("game.log")).map_err(|_| "Esta instancia todavía no tiene registro".to_string())?;
    Ok(String::from_utf8_lossy(&bytes[bytes.len().saturating_sub(20000)..]).into_owned())
}

#[tauri::command]
pub fn clear_cache(app: tauri::AppHandle) -> Result<(), String> {
    let dir = data(&app)?.join("art");
    if dir.exists() { fs::remove_dir_all(dir).map_err(s)?; }
    Ok(())
}

// No borra: mueve la carpeta a "trash" para poder recuperar mundos
#[tauri::command]
pub fn instance_trash(app: tauri::AppHandle, id: String) -> Result<(), String> {
    let from = instance(&app, &id)?;
    if !from.exists() { return Ok(()); }
    let trash = data(&app)?.join("trash");
    fs::create_dir_all(&trash).map_err(s)?;
    fs::rename(from, trash.join(id)).map_err(s)
}

#[tauri::command]
pub fn skin_export(app: tauri::AppHandle, data_url: String) -> Result<String, String> {
    let bytes = STANDARD.decode(data_url.split_once(',').ok_or("Skin no válida")?.1).map_err(s)?;
    if !bytes.starts_with(b"\x89PNG") || bytes.len() > 100_000 { return Err("Skin no válida".into()); }
    let stamp = std::time::UNIX_EPOCH.elapsed().map_err(s)?.as_secs();
    let path = app.path().download_dir().map_err(s)?.join(format!("skin-{stamp}.png"));
    fs::write(&path, bytes).map_err(s)?;
    Ok(path.display().to_string())
}
