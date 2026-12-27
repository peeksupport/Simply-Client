use crate::{bg, client, s};
use sha2::{Digest, Sha256};
use std::{fs, process::Command};

fn latest() -> Result<serde_json::Value, String> {
    client()?.get("https://api.github.com/repos/peeksupport/Simply-Client/releases/latest")
        .send().and_then(|r| r.error_for_status()).map_err(s)?.json().map_err(s)
}

fn newer(app: &tauri::AppHandle, tag: &str) -> bool {
    let num = |x: &str| x.trim_start_matches('v').split('.').map(|p| p.parse::<u32>().unwrap_or(0)).collect::<Vec<_>>();
    num(tag) > num(&app.package_info().version.to_string())
}

#[tauri::command]
pub async fn update_available(app: tauri::AppHandle) -> Result<Option<String>, String> {
    bg(move || {
        let v = latest()?;
        Ok(v["tag_name"].as_str().filter(|t| newer(&app, t)).map(String::from))
    }).await
}

#[tauri::command]
pub async fn install_update(app: tauri::AppHandle) -> Result<(), String> {
    bg(move || {
        let v = latest()?;
        if !v["tag_name"].as_str().is_some_and(|t| newer(&app, t)) { return Err("Ya tenés la última versión".into()); }
        let asset = v["assets"].as_array().and_then(|a| a.iter().find(|x| x["name"].as_str().is_some_and(|n| n.ends_with(".exe")))).ok_or("El release no tiene instalador")?;
        let url = asset["browser_download_url"].as_str().filter(|u| u.starts_with("https://github.com/peeksupport/Simply-Client/")).ok_or("Dirección de descarga no válida")?;
        let expected = asset["digest"].as_str().and_then(|d| d.strip_prefix("sha256:")).ok_or("El release no trae suma de verificación")?;
        let bytes = client()?.get(url).send().and_then(|r| r.error_for_status()).and_then(|r| r.bytes()).map_err(s)?;
        if format!("{:x}", Sha256::digest(&bytes)) != expected { return Err("La descarga no coincide, no se instaló".into()); }
        let path = std::env::temp_dir().join("SimplyClient-update.exe");
        fs::write(&path, &bytes).map_err(s)?;
        Command::new(path).args(["/P", "/R"]).spawn().map_err(s)?;
        app.exit(0);
        Ok(())
    }).await
}
