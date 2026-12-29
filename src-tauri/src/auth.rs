use crate::{client, data, s};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD as B64, Engine};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{fs, io::{Read, Write}, net::TcpListener, thread, time::{Duration, Instant}};
use windows_sys::Win32::{Foundation::LocalFree, Security::Cryptography::*};

pub const AZURE_ID: &str = "777e86be-a7c1-4cf5-84a1-379eb6adbda8";
const TOKEN_URL: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0/token";

pub struct Session { pub name: String, pub uuid: String, pub token: String, pub refresh: String }

fn dpapi(input: &[u8], encrypt: bool) -> Result<Vec<u8>, String> {
    let src = CRYPT_INTEGER_BLOB { cbData: input.len() as u32, pbData: input.as_ptr() as *mut u8 };
    let mut out = CRYPT_INTEGER_BLOB { cbData: 0, pbData: std::ptr::null_mut() };
    unsafe {
        let ok = if encrypt {
            CryptProtectData(&src, std::ptr::null(), std::ptr::null(), std::ptr::null(), std::ptr::null(), 0, &mut out)
        } else {
            CryptUnprotectData(&src, std::ptr::null_mut(), std::ptr::null(), std::ptr::null(), std::ptr::null(), 0, &mut out)
        };
        if ok == 0 { return Err("Windows no pudo proteger la sesión".into()); }
        let v = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        LocalFree(out.pbData as _);
        Ok(v)
    }
}

fn body(r: reqwest::blocking::Response, step: &str) -> Result<Value, String> {
    let status = r.status();
    let v: Value = r.json().unwrap_or(Value::Null);
    if status.is_success() { return Ok(v); }
    let extra = v["XErr"].as_u64().map(|x| format!(" (XErr {x}: revisá tu cuenta de Xbox)")).unwrap_or_default();
    Err(format!("{step} falló: {status}{extra}"))
}

fn text(v: &Value) -> Result<String, String> {
    v.as_str().map(String::from).ok_or_else(|| "Respuesta incompleta de Microsoft".into())
}

fn minecraft(ms: Value) -> Result<Session, String> {
    let c = client()?;
    let post = |url: &str, b: Value, step: &str| -> Result<Value, String> { body(c.post(url).header("Accept", "application/json").json(&b).send().map_err(s)?, step) };
    let xbl = post("https://user.auth.xboxlive.com/user/authenticate", json!({
        "Properties": {"AuthMethod": "RPS", "SiteName": "user.auth.xboxlive.com", "RpsTicket": format!("d={}", text(&ms["access_token"])?)},
        "RelyingParty": "http://auth.xboxlive.com", "TokenType": "JWT"}), "Xbox Live")?;
    let xsts = post("https://xsts.auth.xboxlive.com/xsts/authorize", json!({
        "Properties": {"SandboxId": "RETAIL", "UserTokens": [xbl["Token"]]},
        "RelyingParty": "rp://api.minecraftservices.com/", "TokenType": "JWT"}), "XSTS")?;
    let identity = format!("XBL3.0 x={};{}", text(&xsts["DisplayClaims"]["xui"][0]["uhs"])?, text(&xsts["Token"])?);
    let mc = post("https://api.minecraftservices.com/authentication/login_with_xbox", json!({"identityToken": identity}), "Minecraft")?;
    let token = text(&mc["access_token"])?;
    let p = body(c.get("https://api.minecraftservices.com/minecraft/profile").bearer_auth(&token).send().map_err(s)?, "Perfil (¿la cuenta tiene Minecraft?)")?;
    Ok(Session { name: text(&p["name"])?, uuid: text(&p["id"])?, token, refresh: text(&ms["refresh_token"])? })
}

fn token_request(form: &[(&str, &str)]) -> Result<Value, String> {
    body(client()?.post(TOKEN_URL).form(form).send().map_err(s)?, "Microsoft")
}

static CACHE: std::sync::Mutex<Option<(Instant, String)>> = std::sync::Mutex::new(None);

pub fn token(app: &tauri::AppHandle) -> Result<String, String> {
    if let Some((at, t)) = CACHE.lock().map_err(s)?.as_ref() {
        if at.elapsed() < Duration::from_secs(3600) { return Ok(t.clone()); }
    }
    Ok(session(app)?.token)
}

fn store(app: &tauri::AppHandle, x: &Session) -> Result<(), String> {
    *CACHE.lock().map_err(s)? = Some((Instant::now(), x.token.clone()));
    let dir = data(app)?;
    fs::write(dir.join("auth.bin"), dpapi(x.refresh.as_bytes(), true)?).map_err(s)?;
    let all = dir.join("accounts");
    fs::create_dir_all(&all).map_err(s)?;
    fs::write(all.join(format!("{}.bin", x.uuid)), dpapi(x.refresh.as_bytes(), true)?).map_err(s)?;
    fs::write(all.join(format!("{}.txt", x.uuid)), &x.name).map_err(s)?;
    fs::write(dir.join("account.txt"), &x.name).map_err(s)
}

pub fn session(app: &tauri::AppHandle) -> Result<Session, String> {
    let enc = fs::read(data(app)?.join("auth.bin")).map_err(|_| "Primero iniciá sesión con Microsoft".to_string())?;
    let refresh = String::from_utf8(dpapi(&enc, false)?).map_err(s)?;
    let x = minecraft(token_request(&[("client_id", AZURE_ID), ("grant_type", "refresh_token"), ("refresh_token", &refresh), ("scope", "XboxLive.signin offline_access")])?)?;
    store(app, &x)?;
    Ok(x)
}

fn page(result: &Result<String, String>) -> String {
    let (class, mark, title, text) = match result {
        Ok(name) => ("ok", "✓", "Sesión iniciada", format!("Hola, {name}. Volvé a Simply Client para jugar.")),
        Err(e) => ("bad", "✕", "No se pudo iniciar sesión", e.replace('&', "&amp;").replace('<', "&lt;")),
    };
    let logo = base64::engine::general_purpose::STANDARD.encode(include_bytes!("../../ui/logo.png"));
    let html = include_str!("login.html").replace("{{LOGO}}", &logo).replace("{{CLASS}}", class)
        .replace("{{MARK}}", mark).replace("{{TITLE}}", title).replace("{{TEXT}}", &text);
    format!("HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{html}", html.len())
}

fn browser_login(app: &tauri::AppHandle) -> Result<String, String> {
    let server = TcpListener::bind("127.0.0.1:0").map_err(s)?;
    server.set_nonblocking(true).map_err(s)?;
    let redirect = format!("http://localhost:{}", server.local_addr().map_err(s)?.port());
    let verifier = B64.encode(rand::random::<[u8; 32]>());
    let challenge = B64.encode(Sha256::digest(verifier.as_bytes()));
    let state = B64.encode(rand::random::<[u8; 16]>());
    let url = reqwest::Url::parse_with_params("https://login.microsoftonline.com/consumers/oauth2/v2.0/authorize", [
        ("client_id", AZURE_ID), ("response_type", "code"), ("redirect_uri", &redirect),
        ("scope", "XboxLive.signin offline_access"), ("state", &state), ("prompt", "select_account"),
        ("code_challenge", &challenge), ("code_challenge_method", "S256")]).map_err(s)?;
    open::that(url.as_str()).map_err(s)?;
    let end = Instant::now() + Duration::from_secs(300);
    while Instant::now() < end {
        let Ok((mut stream, _)) = server.accept() else { thread::sleep(Duration::from_millis(200)); continue };
        stream.set_nonblocking(false).map_err(s)?;
        stream.set_read_timeout(Some(Duration::from_secs(3))).map_err(s)?;
        let mut buf = [0u8; 8192];
        let n = stream.read(&mut buf).unwrap_or(0);
        let req = String::from_utf8_lossy(&buf[..n]);
        let path = req.split_whitespace().nth(1).unwrap_or("/");
        let Ok(u) = reqwest::Url::parse(&format!("http://localhost{path}")) else { continue };
        let get = |k: &str| u.query_pairs().find(|(a, _)| a == k).map(|(_, v)| v.into_owned());
        if get("state").as_deref() != Some(state.as_str()) { continue; }
        let result = match get("code") {
            Some(code) => token_request(&[("client_id", AZURE_ID), ("grant_type", "authorization_code"), ("code", &code), ("redirect_uri", &redirect), ("code_verifier", &verifier)])
                .and_then(minecraft)
                .and_then(|x| -> Result<String, String> { store(app, &x)?; Ok(x.name) }),
            None => Err("Inicio de sesión cancelado".into()),
        };
        let _ = stream.write_all(page(&result).as_bytes());
        return result;
    }
    Err("Se agotó el tiempo para iniciar sesión".into())
}

#[tauri::command]
pub async fn login(app: tauri::AppHandle) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || browser_login(&app)).await.map_err(s)?
}

#[tauri::command]
pub fn account(app: tauri::AppHandle) -> Option<String> {
    fs::read_to_string(data(&app).ok()?.join("account.txt")).ok()
}

#[tauri::command]
pub fn logout(app: tauri::AppHandle) -> Result<(), String> {
    *CACHE.lock().map_err(s)? = None;
    let dir = data(&app)?;
    for (id, _, on) in accounts(app.clone())? {
        if on { for ext in ["bin", "txt"] { let _ = fs::remove_file(dir.join("accounts").join(format!("{id}.{ext}"))); } }
    }
    let _ = fs::remove_file(dir.join("account.txt"));
    fs::remove_file(dir.join("auth.bin")).map_err(s)
}

#[tauri::command]
pub fn accounts(app: tauri::AppHandle) -> Result<Vec<(String, String, bool)>, String> {
    let dir = data(&app)?;
    let active = fs::read_to_string(dir.join("account.txt")).unwrap_or_default();
    let Ok(list) = fs::read_dir(dir.join("accounts")) else { return Ok(Vec::new()) };
    Ok(list.flatten().filter(|e| e.path().extension().is_some_and(|x| x == "txt")).filter_map(|e| {
        let id = e.path().file_stem()?.to_string_lossy().into_owned();
        let name = fs::read_to_string(e.path()).ok()?;
        let on = name == active;
        Some((id, name, on))
    }).collect())
}

#[tauri::command]
pub fn account_use(app: tauri::AppHandle, id: String) -> Result<String, String> {
    if !id.chars().all(|c| c.is_ascii_alphanumeric()) { return Err("Cuenta no válida".into()); }
    let dir = data(&app)?;
    let name = fs::read_to_string(dir.join("accounts").join(format!("{id}.txt"))).map_err(s)?;
    fs::copy(dir.join("accounts").join(format!("{id}.bin")), dir.join("auth.bin")).map_err(s)?;
    fs::write(dir.join("account.txt"), &name).map_err(s)?;
    *CACHE.lock().map_err(s)? = None;
    Ok(name)
}
