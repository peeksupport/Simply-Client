use crate::{auth, bg, client, data, s};
use base64::{engine::general_purpose::STANDARD, Engine};
use reqwest::blocking::multipart::{Form, Part};
use serde_json::{json, Value};
use std::{fs, path::PathBuf, time::{SystemTime, UNIX_EPOCH}};

const API: &str = "https://api.minecraftservices.com/minecraft/profile";

fn get(url: &str) -> Result<Value, String> {
    client()?.get(url).send().and_then(|r| r.error_for_status()).map_err(s)?.json().map_err(s)
}
fn texture(url: &str) -> Result<String, String> {
    let url = url.replacen("http://", "https://", 1);
    if !url.starts_with("https://textures.minecraft.net/") { return Err("Textura no válida".into()); }
    let b = client()?.get(url).send().and_then(|r| r.error_for_status()).and_then(|r| r.bytes()).map_err(s)?;
    Ok(format!("data:image/png;base64,{}", STANDARD.encode(b)))
}
fn dir(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    let d = data(app)?.join("skins");
    fs::create_dir_all(&d).map_err(s)?;
    Ok(d)
}
fn item(app: &tauri::AppHandle, id: &str) -> Result<PathBuf, String> {
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric()) { return Err("Skin no válida".into()); }
    Ok(dir(app)?.join(format!("{id}.json")))
}
fn png(data_url: &str) -> Result<Vec<u8>, String> {
    let b = STANDARD.decode(data_url.split_once(',').ok_or("Archivo no válido")?.1).map_err(s)?;
    let d = imagesize::blob_size(&b).map_err(s)?;
    if !b.starts_with(b"\x89PNG") || b.len() > 100_000 || d.width != 64 || (d.height != 64 && d.height != 32) { return Err("La skin debe ser un PNG de 64×64 o 64×32".into()); }
    Ok(b)
}
fn add(app: &tauri::AppHandle, name: &str, variant: &str, data_url: &str) -> Result<(), String> {
    png(data_url)?;
    let id = format!("{:x}", SystemTime::now().duration_since(UNIX_EPOCH).map_err(s)?.as_millis());
    let v = json!({"id": id, "name": name, "variant": if variant == "slim" { "slim" } else { "classic" }, "data": data_url});
    fs::write(item(app, &id)?, v.to_string()).map_err(s)
}

#[tauri::command]
pub async fn wardrobe(app: tauri::AppHandle) -> Result<Value, String> {
    bg(move || {
        let library: Vec<Value> = fs::read_dir(dir(&app)?).map_err(s)?.flatten()
            .filter_map(|e| serde_json::from_str(&fs::read_to_string(e.path()).ok()?).ok()).collect();
        let mut out = json!({"library": library, "capes": [], "current": null});
        let profile = auth::token(&app).and_then(|t| -> Result<Value, String> { client()?.get(API).bearer_auth(t).send().and_then(|r| r.error_for_status()).map_err(s)?.json::<Value>().map_err(s) });
        match profile {
            Ok(p) => {
                if let Some(k) = p["skins"].as_array().and_then(|a| a.iter().find(|k| k["state"] == "ACTIVE")) {
                    let variant = if k["variant"] == "SLIM" { "slim" } else { "classic" };
                    out["current"] = json!({"name": "Mi skin actual", "variant": variant, "data": texture(k["url"].as_str().unwrap_or(""))?});
                }
                out["capes"] = p["capes"].as_array().into_iter().flatten().map(|c| json!({"id": c["id"], "name": c["alias"], "active": c["state"] == "ACTIVE", "data": texture(c["url"].as_str().unwrap_or("")).ok()})).collect();
            }
            Err(e) => out["error"] = e.into(),
        }
        Ok(out)
    }).await
}

#[tauri::command]
pub async fn skin_add(app: tauri::AppHandle, name: String, variant: String, data_url: String) -> Result<(), String> {
    bg(move || add(&app, &name, &variant, &data_url)).await
}

#[tauri::command]
pub async fn skin_from_player(app: tauri::AppHandle, name: String) -> Result<(), String> {
    bg(move || {
        if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') { return Err("Nombre no válido".into()); }
        let user = get(&format!("https://api.mojang.com/users/profiles/minecraft/{name}")).map_err(|_| "No se encontró ese jugador".to_string())?;
        let p = get(&format!("https://sessionserver.mojang.com/session/minecraft/profile/{}", user["id"].as_str().ok_or("Jugador sin ID")?))?;
        let raw = STANDARD.decode(p["properties"][0]["value"].as_str().ok_or("Sin skin")?).map_err(s)?;
        let t: Value = serde_json::from_slice(&raw).map_err(s)?;
        let skin = &t["textures"]["SKIN"];
        let variant = if skin["metadata"]["model"] == "slim" { "slim" } else { "classic" };
        add(&app, &name, variant, &texture(skin["url"].as_str().ok_or("Ese jugador usa la skin por defecto")?)?)
    }).await
}

#[tauri::command]
pub async fn skin_delete(app: tauri::AppHandle, id: String) -> Result<(), String> {
    bg(move || fs::remove_file(item(&app, &id)?).map_err(s)).await
}

#[tauri::command]
pub async fn skin_apply(app: tauri::AppHandle, variant: String, data_url: String) -> Result<(), String> {
    bg(move || {
        let part = Part::bytes(png(&data_url)?).file_name("skin.png").mime_str("image/png").map_err(s)?;
        let form = Form::new().text("variant", variant).part("file", part);
        client()?.post(format!("{API}/skins")).bearer_auth(auth::token(&app)?).multipart(form).send().and_then(|r| r.error_for_status()).map_err(s)?;
        Ok(())
    }).await
}

#[tauri::command]
pub async fn cape(app: tauri::AppHandle, id: Option<String>) -> Result<(), String> {
    bg(move || {
        let url = format!("{API}/capes/active");
        let c = client()?;
        let req = match id { Some(id) => c.put(url).json(&json!({"capeId": id})), None => c.delete(url) };
        req.bearer_auth(auth::token(&app)?).send().and_then(|r| r.error_for_status()).map_err(s)?;
        Ok(())
    }).await
}

#[tauri::command]
pub async fn skin_rename(app: tauri::AppHandle, id: String, name: String) -> Result<(), String> {
    bg(move || {
        let path = item(&app, &id)?;
        let mut v: Value = serde_json::from_str(&fs::read_to_string(&path).map_err(s)?).map_err(s)?;
        v["name"] = name.into();
        fs::write(path, v.to_string()).map_err(s)
    }).await
}

#[tauri::command]
pub async fn current_skin(app: tauri::AppHandle) -> Result<Option<String>, String> {
    bg(move || {
        let p: Value = client()?.get(API).bearer_auth(auth::token(&app)?).send().and_then(|r| r.error_for_status()).map_err(s)?.json().map_err(s)?;
        match p["skins"].as_array().and_then(|a| a.iter().find(|k| k["state"] == "ACTIVE")).and_then(|k| k["url"].as_str()) {
            Some(url) => Ok(Some(texture(url)?)),
            None => Ok(None),
        }
    }).await
}

#[tauri::command]
pub async fn skin_reset(app: tauri::AppHandle) -> Result<(), String> {
    bg(move || {
        client()?.delete(format!("{API}/skins/active")).bearer_auth(auth::token(&app)?).send().and_then(|r| r.error_for_status()).map_err(s)?;
        Ok(())
    }).await
}
