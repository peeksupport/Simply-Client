// Cliente IPC de Discord propio: cada paso devuelve un error legible y la presencia se renueva sola
use serde_json::{json, Value};
use std::{fs::{File, OpenOptions}, io::{Read, Write}, sync::Mutex, thread, time::{Duration, Instant, SystemTime, UNIX_EPOCH}};

const ID: &str = "1586808916732420261";
struct State { on: bool, playing: Option<String>, since: u64, status: String }
static STATE: Mutex<State> = Mutex::new(State { on: true, playing: None, since: 0, status: String::new() });

fn now() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()) }

pub fn playing(what: Option<String>) {
    if let Ok(mut s) = STATE.lock() { s.playing = what; s.since = now(); }
}

fn exchange(pipe: &mut File, op: u32, body: Value) -> Result<Value, String> {
    let data = body.to_string().into_bytes();
    let mut frame = op.to_le_bytes().to_vec();
    frame.extend((data.len() as u32).to_le_bytes());
    frame.extend(data);
    let io = |e: std::io::Error| format!("Se cortó la conexión con Discord: {e}");
    pipe.write_all(&frame).map_err(io)?;
    let mut head = [0u8; 8];
    pipe.read_exact(&mut head).map_err(io)?;
    let len = u32::from_le_bytes([head[4], head[5], head[6], head[7]]) as usize;
    if len > 65536 { return Err("Respuesta no válida de Discord".into()); }
    let mut buf = vec![0; len];
    pipe.read_exact(&mut buf).map_err(io)?;
    let v: Value = serde_json::from_slice(&buf).map_err(|e| e.to_string())?;
    if v["evt"] == "ERROR" || head[0] == 2 {
        return Err(format!("Discord respondió: {}", v["data"]["message"].as_str().or(v["message"].as_str()).unwrap_or("error desconocido")));
    }
    Ok(v)
}

fn connect() -> Result<File, String> {
    let mut pipe = (0..10).find_map(|i| OpenOptions::new().read(true).write(true).open(format!(r"\\.\pipe\discord-ipc-{i}")).ok())
        .ok_or("No se encontró Discord. Abrí la app de escritorio (no la web) sin permisos de administrador")?;
    exchange(&mut pipe, 0, json!({"v": 1, "client_id": ID}))?;
    Ok(pipe)
}

fn send(pipe: &mut File, playing: &Option<String>, since: u64) -> Result<(), String> {
    let mut activity = json!({
        "details": if playing.is_some() { "Jugando Minecraft" } else { "En el launcher" },
        "timestamps": {"start": since},
        "assets": {"large_image": "logo", "large_text": "Simply Client"}
    });
    if let Some(p) = playing { activity["state"] = json!(p); }
    exchange(pipe, 1, json!({"cmd": "SET_ACTIVITY", "args": {"pid": std::process::id(), "activity": activity}, "nonce": now().to_string()}))?;
    Ok(())
}

pub fn start() {
    playing(None);
    thread::spawn(|| {
        let mut pipe: Option<File> = None;
        let mut last: Option<(Instant, u64)> = None;
        loop {
            let (on, what, since) = { let s = STATE.lock().unwrap(); (s.on, s.playing.clone(), s.since) };
            let due = last.map_or(true, |(at, old)| old != since || at.elapsed() >= Duration::from_secs(15));
            let status = if !on {
                pipe = None; // cerrar el pipe borra la actividad
                last = None;
                Some("Desactivado".to_string())
            } else if due {
                let result = match pipe.take() { Some(p) => Ok(p), None => connect() }
                    .and_then(|mut p| { send(&mut p, &what, since)?; Ok(p) });
                last = Some((Instant::now(), since));
                Some(match result {
                    Ok(p) => { pipe = Some(p); "Conectado: tu actividad se está mostrando".into() }
                    Err(e) => e,
                })
            } else { None };
            if let Some(x) = status { STATE.lock().unwrap().status = x; }
            thread::sleep(Duration::from_secs(3));
        }
    });
}

#[tauri::command]
pub fn rpc(enabled: bool) -> String {
    let mut s = STATE.lock().unwrap();
    s.on = enabled;
    s.status.clone()
}
