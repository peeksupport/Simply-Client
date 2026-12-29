#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod art;
mod content;
mod extra;
mod auth;
mod game;
mod library;
mod packs;
mod rpc;
mod skins;
mod update;

use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf, time::Duration};
use tauri::Manager;


#[derive(Serialize, Deserialize)]
pub struct Instance {
    #[serde(default)]
    ram: u32,
    #[serde(default)]
    played: u64,
    #[serde(default)]
    last: u64,
    #[serde(default)]
    id: String,
    name: String,
    version: String,
    loader: String,
}

pub fn s<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

pub fn client() -> Result<reqwest::blocking::Client, String> {
    static C: std::sync::OnceLock<reqwest::blocking::Client> = std::sync::OnceLock::new();
    if let Some(c) = C.get() {
        return Ok(c.clone());
    }
    let c = reqwest::blocking::Client::builder()
        .user_agent("peeksupport/Simply-Client")
        .https_only(true)
        .connect_timeout(Duration::from_secs(20))
        .timeout(Duration::from_secs(300))
        .build()
        .map_err(s)?;
    Ok(C.get_or_init(|| c).clone())
}

pub fn data(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    let dir = app.path().app_data_dir().map_err(s)?;
    fs::create_dir_all(&dir).map_err(s)?;
    Ok(dir)
}

pub async fn bg<T: Send + 'static>(f: impl FnOnce() -> Result<T, String> + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(s)?
}

fn file(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    let dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir.join("instances.json"))
}

#[tauri::command]
fn load_instances(app: tauri::AppHandle) -> Result<Vec<Instance>, String> {
    let path = file(&app)?;
    if !path.exists() {
        return Ok(Vec::new());
    }
    let text = fs::read_to_string(path).map_err(|e| e.to_string())?;
    serde_json::from_str(&text).map_err(|e| e.to_string())
}

#[tauri::command]
fn save_instances(app: tauri::AppHandle, items: Vec<Instance>) -> Result<(), String> {
    let clean = |x: &str, extra: &str| !x.is_empty() && x.len() <= 40 && x.chars().all(|c| c.is_ascii_alphanumeric() || extra.contains(c));
    if items.iter().any(|i| !clean(&i.id, "") || !clean(&i.version, ".-_ ") || !clean(&i.loader, "") || i.name.chars().count() > 80) {
        return Err("Datos de instancia no válidos".into());
    }
    let path = file(&app)?;
    let tmp = path.with_extension("tmp");
    let text = serde_json::to_string_pretty(&items).map_err(|e| e.to_string())?;
    fs::write(&tmp, text).map_err(|e| e.to_string())?;
    fs::rename(tmp, path).map_err(|e| e.to_string())
}

fn main() {
    rpc::start();
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![load_instances, save_instances, update::update_available, update::install_update, skins::wardrobe, skins::skin_add, skins::skin_from_player, skins::skin_delete, skins::skin_apply, skins::cape, auth::login, auth::account, auth::logout, game::play, game::stop, game::open_folder, art::art, rpc::rpc, library::duplicate, library::mods, library::mod_toggle, library::versions, skins::skin_rename, skins::current_skin, skins::skin_reset, content::news, content::open_url, content::open_data, content::mod_search, content::mod_install, content::screenshots, content::screenshot, content::screenshot_delete, extra::logs, extra::clear_cache, extra::instance_trash, extra::skin_export, auth::accounts, auth::account_use, packs::pack_import, packs::pack_install, packs::backup, packs::backups, packs::restore])
        .run(tauri::generate_context!())
        .expect("no se pudo iniciar Simply Client");
}
