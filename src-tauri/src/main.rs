#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod art;
mod auth;
mod game;

use discord_rich_presence::{activity::Activity, DiscordIpc, DiscordIpcClient};
use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf, thread, time::Duration};
use tauri::Manager;

const DISCORD_ID: &str = "1586808916732420261";

#[derive(Serialize, Deserialize)]
pub struct Instance {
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

#[tauri::command]
async fn update_available(app: tauri::AppHandle) -> Option<String> {
    let current = app.package_info().version.to_string();
    tauri::async_runtime::spawn_blocking(move || {
        let url = "https://api.github.com/repos/peeksupport/Simply-Client/releases/latest";
        let v: serde_json::Value = client().ok()?.get(url).send().ok()?.json().ok()?;
        let tag = v["tag_name"].as_str()?.trim_start_matches('v').to_string();
        let num = |x: &str| x.split('.').map(|p| p.parse::<u32>().unwrap_or(0)).collect::<Vec<_>>();
        (num(&tag) > num(&current)).then_some(tag)
    })
    .await
    .ok()
    .flatten()
}

#[tauri::command]
fn open_release() -> Result<(), String> {
    open::that("https://github.com/peeksupport/Simply-Client/releases/latest").map_err(s)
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
    let path = file(&app)?;
    let tmp = path.with_extension("tmp");
    let text = serde_json::to_string_pretty(&items).map_err(|e| e.to_string())?;
    fs::write(&tmp, text).map_err(|e| e.to_string())?;
    fs::rename(tmp, path).map_err(|e| e.to_string())
}

fn presence() {
    thread::spawn(|| {
        let Ok(mut client) = DiscordIpcClient::new(DISCORD_ID) else { return };
        let mut connected = false;
        loop {
            if !connected {
                connected = client.connect().is_ok();
            }
            if connected {
                let activity = Activity::new().details("En el launcher");
                if client.set_activity(activity).is_err() {
                    let _ = client.close();
                    connected = false;
                }
            }
            thread::sleep(Duration::from_secs(30));
        }
    });
}

fn main() {
    presence();
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![load_instances, save_instances, update_available, open_release, auth::login, auth::account, auth::logout, game::play, game::stop, game::open_folder, art::art])
        .run(tauri::generate_context!())
        .expect("no se pudo iniciar Simply Client");
}
