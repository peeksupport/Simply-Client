use crate::{client, data, s};
use base64::{engine::general_purpose::STANDARD, Engine};
use std::{fs, io::{Cursor, Read}, sync::Mutex};

// Paquetes oficiales de fondos de minecraft.net, los mismos que usaba Daily Client
const PACKS: &str = "https://www.minecraft.net/content/dam/minecraftnet/games/minecraft/software/";
const GENERIC: &str = "wallpapers_minecraft_java_edition.zip";
static LOCK: Mutex<()> = Mutex::new(());

fn pack(version: &str) -> &'static str {
    let mut n = version.split('.').map(|x| x.parse::<u32>().unwrap_or(0));
    let (major, minor, patch) = (n.next().unwrap_or(0), n.next().unwrap_or(0), n.next().unwrap_or(0));
    match (major, minor, patch) {
        (26, 1, _) => "wallpapers_tiny_takeover_drop.zip",
        (26, 2, _) => "wallpapers_chaos_cubed_drop.zip",
        (26, 3, _) => "wallpapers_wilderness_bound_drop.zip",
        (26, 4, _) => "wallpapers_deep_freeze_drop.zip",
        (1, 19, _) => "wallpaper_minecraft_wild_update.zip",
        (1, 20, _) => "Minecraft_Trails_and_Tales_.Net.zip",
        (1, 21, 0..=1) => "wallpapers_tricky_trials_update2.zip",
        (1, 21, 2..=3) => "wallpapers_bundles_of_bravery.zip",
        (1, 21, 4) => "wallpapers_the_garden_awakens_update.zip",
        (1, 21, 5) => "wallpapers_spring_to_life_update.zip",
        (1, 21, 6..=8) => "wallpapers_chase_the_skies_update.zip",
        (1, 21, 9..=10) => "wallpapers_the_copper_age_drop-1.zip",
        (1, 21, _) => "wallpapers_mounts_of_mayhem_drop.zip",
        _ => GENERIC,
    }
}

// Elige el render horizontal más cercano a 16:9 y 2560 px de ancho
fn best(zip: Vec<u8>) -> Result<Vec<u8>, String> {
    let mut archive = zip::ZipArchive::new(Cursor::new(zip)).map_err(s)?;
    let mut pick = (f64::MAX, Vec::new());
    for i in 0..archive.len() {
        let mut f = archive.by_index(i).map_err(s)?;
        let name = f.name().to_lowercase();
        if name.contains("__macosx") || f.size() > 30_000_000 || !(name.ends_with(".png") || name.ends_with(".jpg") || name.ends_with(".jpeg")) { continue; }
        let mut bytes = Vec::new();
        f.read_to_end(&mut bytes).map_err(s)?;
        let Ok(d) = imagesize::blob_size(&bytes) else { continue };
        let (w, ratio) = (d.width as f64, d.width as f64 / d.height as f64);
        if !(1.5..=2.4).contains(&ratio) || w < 1280.0 { continue; }
        let score = (ratio - 16.0 / 9.0).abs() * 10000.0 + (w - 2560.0).abs();
        if score < pick.0 { pick = (score, bytes); }
    }
    if pick.1.is_empty() { Err("El paquete no tiene imágenes".into()) } else { Ok(pick.1) }
}

fn load(app: &tauri::AppHandle, version: &str) -> Result<String, String> {
    let _guard = LOCK.lock().map_err(s)?;
    let name = pack(version);
    let dir = data(app)?.join("art");
    fs::create_dir_all(&dir).map_err(s)?;
    let file = dir.join(format!("{name}.img"));
    if !file.exists() {
        let zip = client()?.get(format!("{PACKS}{name}"))
            .header("User-Agent", "Mozilla/5.0 (Windows NT 10.0; Win64; x64) Chrome/130.0 Safari/537.36")
            .header("Accept", "*/*").header("Accept-Language", "en-US,en;q=0.9")
            .send().and_then(|r| r.error_for_status()).and_then(|r| r.bytes()).map_err(s)?;
        fs::write(&file, best(zip.to_vec())?).map_err(s)?;
    }
    let bytes = fs::read(file).map_err(s)?;
    let mime = if bytes.starts_with(b"\x89PNG") { "png" } else { "jpeg" };
    Ok(format!("data:image/{mime};base64,{}", STANDARD.encode(bytes)))
}

#[tauri::command]
pub async fn art(app: tauri::AppHandle, version: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || load(&app, &version)).await.map_err(s)?
}
