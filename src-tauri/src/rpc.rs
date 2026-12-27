use discord_rich_presence::{activity::{Activity, Assets, Timestamps}, DiscordIpc, DiscordIpcClient};
use std::{sync::Mutex, thread, time::{Duration, SystemTime, UNIX_EPOCH}};

const ID: &str = "1586808916732420261";
struct State { on: bool, playing: Option<String>, since: i64, status: String }
static STATE: Mutex<State> = Mutex::new(State { on: true, playing: None, since: 0, status: String::new() });

fn now() -> i64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64) }

pub fn playing(what: Option<String>) {
    if let Ok(mut s) = STATE.lock() { s.playing = what; s.since = now(); }
}

fn send(c: &mut DiscordIpcClient, playing: &Option<String>, since: i64) -> Result<(), String> {
    let details = if playing.is_some() { "Jugando Minecraft" } else { "En el launcher" };
    let mut a = Activity::new().details(details).timestamps(Timestamps::new().start(since))
        .assets(Assets::new().large_image("logo").large_text("Simply Client"));
    if let Some(p) = playing { a = a.state(p); }
    c.set_activity(a).map_err(|e| e.to_string())?;
    let (_, reply) = c.recv().map_err(|e| e.to_string())?;
    if reply["evt"] == "ERROR" { return Err(reply["data"]["message"].as_str().unwrap_or("Discord rechazó la actividad").into()); }
    Ok(())
}

pub fn start() {
    playing(None);
    thread::spawn(|| {
        let mut client: Option<DiscordIpcClient> = None;
        let mut last = None;
        loop {
            let (on, what, since) = { let s = STATE.lock().unwrap(); (s.on, s.playing.clone(), s.since) };
            let mut status = None;
            if !on {
                if let Some(mut c) = client.take() { let _ = c.close(); }
                status = Some("Desactivado".to_string());
            } else {
                if client.is_none() {
                    last = None;
                    client = DiscordIpcClient::new(ID).ok().and_then(|mut c| c.connect().ok().map(|_| c));
                    if client.is_none() { status = Some("No se detecta Discord abierto".into()); }
                }
                let key = (what.clone(), since);
                if let Some(c) = client.as_mut() {
                    if last.as_ref() != Some(&key) {
                        match send(c, &what, since) {
                            Ok(()) => { last = Some(key); status = Some("Conectado".into()); }
                            Err(e) => { status = Some(e); client = None; }
                        }
                    }
                }
            }
            if let Some(x) = status { STATE.lock().unwrap().status = x; }
            thread::sleep(Duration::from_secs(5));
        }
    });
}

#[tauri::command]
pub fn rpc(enabled: bool) -> String {
    let mut s = STATE.lock().unwrap();
    s.on = enabled;
    s.status.clone()
}
