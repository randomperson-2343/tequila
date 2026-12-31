//! A one-click profile. Only the settings the profile owns enter its local
//! undo file. Neither paths nor arbitrary debug variables can be imported.
use std::{fs, path::Path};

use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::{config::{self, Config, LaunchOptions}, settings::{self, Values}};

const BACKUP: &str = "handheld-before.json";

#[derive(Serialize, Deserialize, PartialEq, Debug)]
struct Profile {
    launch: Value,
    graphics: Values,
}

fn target() -> Profile {
    Profile {
        launch: json!({
            "engine": "native", "console": "series-s", "resolution": "1600x900",
            "handheldStreaming": true, "frameCap": "60", "vsync": false,
            "ultrawide": false, "sharpShadows": false, "rrForce": false,
            "useMfgUnlocker": false, "xemfgStandalone": false, "optiscalerXefg": false,
            "dlssInt8": "off"
        }),
        graphics: [
            ("upscaler", "fsr"), ("upscaler_mode", "quality"),
            ("frame_rate", "60"), ("frame_generation", "off"), ("frame_generator", "fsr"),
            ("texture_detail", "1 level down"), ("sharper_textures", "off"),
            ("ray_tracing", "off"), ("path_tracing", "off"), ("standalone_rtao", "off"),
            ("ray_reconstruction", "off"), ("beer_rr", "off"), ("full_reflections", "off"),
            ("neural_rendering", "off"), ("hdr", "off"), ("supersampling", "off"),
        ].into_iter().map(|(k, v)| (k.into(), v.into())).collect(),
    }
}

fn snapshot(launch: &LaunchOptions, values: &Values) -> Result<Profile> {
    let all = serde_json::to_value(launch)?;
    let mut profile = target();
    for (key, value) in profile.launch.as_object_mut().unwrap() {
        *value = all.get(key).with_context(|| format!("Missing launcher option {key}"))?.clone();
    }
    for (key, value) in &mut profile.graphics {
        *value = values.get(key).cloned().unwrap_or_else(|| settings::DEFAULT.into());
    }
    Ok(profile)
}

fn merged(config: &Config, profile: &Profile) -> Result<Config> {
    let allowed = target();
    let mut launch = serde_json::to_value(&config.launch)?;
    let incoming = profile.launch.as_object().context("Invalid handheld backup")?;
    let keys = allowed.launch.as_object().unwrap();
    ensure!(incoming.len() == keys.len() && profile.graphics.keys().eq(allowed.graphics.keys()),
        "Unexpected handheld settings");
    for key in keys.keys() {
        launch[key] = incoming.get(key).context("Incomplete handheld backup")?.clone();
    }
    let mut next = config.clone();
    next.launch = serde_json::from_value(launch)?;
    next.validate()?;
    Ok(next)
}

fn backup(dir: &Path) -> std::path::PathBuf {
    settings::path(dir).with_file_name(BACKUP)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Applied {
    launch: LaunchOptions,
    values: Values,
    can_undo: bool,
}

pub fn change(base: &Path, config: &Config, undo: bool) -> Result<Applied> {
    let dir = config::data_dir(&config.paths.data_dir)?;
    let file = backup(&dir);
    let values = settings::load(&dir)?;
    let before = snapshot(&config.launch, &values)?;
    let requested = if undo {
        serde_json::from_slice(&fs::read(&file).context("No handheld backup for this data folder")?)?
    } else {
        target()
    };
    let next = merged(config, &requested)?;
    // Reapplying after a tweak must not overwrite the original undo point.
    if !undo && !file.try_exists()? {
        settings::atomic_write(&file, &serde_json::to_vec_pretty(&before)?)?;
    }
    let original = fs::read(settings::path(&dir)).map(Some).or_else(|e| {
        if e.kind() == std::io::ErrorKind::NotFound { Ok(None) } else { Err(e) }
    })?;
    let values = settings::save(&dir, &requested.graphics)?;
    if let Err(err) = next.save(base) {
        let path = settings::path(&dir);
        if let Some(bytes) = original {
            settings::atomic_write(&path, &bytes).context("Could not roll back graphics settings")?;
        } else if path.exists() {
            fs::remove_file(path)?;
        }
        return Err(err);
    }
    if undo {
        fs::remove_file(&file).context("Settings restored but could not remove handheld backup")?;
    }
    Ok(Applied { launch: next.launch, values, can_undo: !undo })
}

#[tauri::command(async)]
pub fn handheld_preset(state: tauri::State<'_, crate::Launcher>, config: Config, undo: bool) -> crate::Reply<Applied> {
    let _operation = state.operations.try_lock().map_err(|_| "Launcher is busy".to_owned())?;
    if state.runner.busy() || crate::native::running() {
        return Err("Stop the game before changing the handheld preset.".into());
    }
    let _lock = state.settings_io.lock().unwrap();
    crate::reply(change(&state.base, &config, undo))
}

#[tauri::command(async)]
pub fn handheld_backup(data_dir: std::path::PathBuf) -> bool {
    data_dir.is_absolute() && backup(&data_dir).is_file()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handheld_round_trip_and_repeat_apply() {
        let temp = tempfile::tempdir().unwrap();
        let base = temp.path();
        let mut config = Config::default();
        config.paths.data_dir = base.join("data");
        let dir = config::data_dir(&config.paths.data_dir).unwrap();
        config.launch.debug_vars = "LARP_LOG=debug".into();
        config.launch.resolution = "1920x1080".into();
        config.launch.vsync = true;
        config.launch.phoenix_shadows = true;
        config.launch.frame_cap = "30".into();
        let initial = config.launch.clone();
        let prior = settings::save(&dir, &Values::from([
            ("upscaler".into(), "xess".into()), ("frame_generation".into(), "2x".into()),
            ("first_person".into(), "on".into()), ("hdr".into(), "on".into()),
        ])).unwrap();
        let applied = change(base, &config, false).unwrap();
        assert_eq!(snapshot(&applied.launch, &applied.values).unwrap(), target());
        assert!(applied.launch.phoenix_shadows);
        assert_eq!(applied.values["first_person"], "on");
        assert_eq!(applied.launch.debug_vars, initial.debug_vars);
        assert!(!fs::read_to_string(backup(&dir)).unwrap().contains("LARP_LOG"));
        config.launch = applied.launch;
        config.launch.resolution = "1280x720".into();
        config.launch = change(base, &config, false).unwrap().launch;
        config.launch.skip_intro = !initial.skip_intro;
        let restored = change(base, &config, true).unwrap();
        assert_eq!(restored.values, prior);
        let mut expected = initial;
        expected.skip_intro = !expected.skip_intro;
        assert_eq!(restored.launch, expected);
        assert!(!backup(&dir).exists());
    }

    #[test]
    fn handheld_rejects_foreign_options_and_rolls_back_on_save_failure() {
        let temp = tempfile::tempdir().unwrap();
        let base = temp.path();
        let mut config = Config::default();
        config.paths.data_dir = base.join("data");
        let dir = config::data_dir(&config.paths.data_dir).unwrap();
        let mut bad = target();
        bad.launch["debugVars"] = json!("LARP_LOG=debug");
        assert!(merged(&config, &bad).is_err());
        assert!(change(base, &config, true).is_err());
        let text = b"[picture]\r\nhdr = on\r\n";
        settings::atomic_write(&settings::path(&dir), text).unwrap();
        fs::create_dir(base.join("launcher-config.json")).unwrap();
        assert!(change(base, &config, false).is_err());
        assert_eq!(fs::read(settings::path(&dir)).unwrap(), text);
    }
}
