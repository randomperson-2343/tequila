//! Handheld profiles for the 1.1.0 launcher. Only the settings the profile owns enter its local
//! undo file. Neither paths nor arbitrary debug variables can be imported.
use std::{fs, path::Path};

use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::{config::{self, Config, LaunchOptions}, settings::{self, Values}};

// The fork has its own launcher build ID, while the installed engine and
// shader declarations belong to the matching upstream Windows release.
pub const RUNTIME_BUILD: &str = match option_env!("HANDHELD_RUNTIME_BUILD") {
    Some(id) => id,
    None => env!("TEQUILA_BUILD_ID"),
};

const BACKUP: &str = "handheld-110-before.json";
const BEGIN: &str = "# Tequila handheld 1.1 - begin";
const END: &str = "# Tequila handheld 1.1 - end";
// Same controls as the 1.1.0 helper. They are ordinary per-launch Debug
// variables and never alter the adapter, compiler identity or cache path.
const TUNING: [&str; 4] = [
    "LARP_PC_FILE_AT_ONCE_MIB=32", "LARP_PC_FILE_FINER_MIB=24",
    "LARP_CSM_LAMBDA=0.92", "LARP_LOCAL_TIER_BOOST=1.25",
];

#[derive(Clone, Copy, Deserialize, PartialEq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Mode { Standard, Shadows, Undo }

// Import the helper's exact block. Keep any unrelated Debug lines out of
// the undo file. Stop on edited or partial blocks instead of deleting them.
fn split(text: &str) -> Result<(&str, Option<Vec<String>>)> {
    let Some((rest, block)) = text.split_once(BEGIN) else {
        ensure!(!text.contains(END), "Unexpected handheld marker in Debug");
        return Ok((text, None));
    };
    ensure!(rest.is_empty() || rest.ends_with('\n'), "Unexpected handheld marker in Debug");
    let (block, suffix) = block.split_once(END).context("Incomplete handheld settings in Debug")?;
    ensure!(!suffix.contains(BEGIN) && !suffix.contains(END) && !rest.contains(END),
        "Multiple handheld blocks found in Debug");
    let entries: Vec<_> = block.lines().map(str::trim).filter(|v| !v.is_empty()).map(str::to_owned).collect();
    check_entries(&entries)?;
    let before = rest.strip_suffix("\r\n").or_else(|| rest.strip_suffix('\n')).unwrap_or(rest);
    Ok((before, Some(entries)))
}

fn check_entries(entries: &[String]) -> Result<()> {
    ensure!(entries.len() <= TUNING.len() && entries.iter().all(|s| TUNING.contains(&s.as_str())),
        "Unexpected entry in handheld profile. Move custom Debug lines outside the profile first.");
    Ok(())
}

fn other_debug(text: &str) -> Result<(String, Option<Vec<String>>)> {
    let (before, saved) = split(text)?;
    let mut rest = before.to_owned();
    if let Some((_, after)) = text.split_once(END) {
        let after = after.strip_prefix("\r\n").or_else(|| after.strip_prefix('\n')).unwrap_or(after);
        if !after.is_empty() {
            if !rest.is_empty() { rest.push('\n'); }
            rest.push_str(after);
        }
    }
    Ok((rest, saved))
}

fn combine(mut other: String, items: &Option<Vec<String>>) -> Result<String> {
    if let Some(entries) = items {
        check_entries(entries)?;
        let active = crate::process::debug_vars(&other).active;
        let nl = if other.contains("\r\n") { "\r\n" } else { "\n" };
        if !other.is_empty() { other.push_str(nl); }
        other.push_str(BEGIN);
        for item in entries {
            let key = item.split_once('=').unwrap().0;
            if crate::debug_vars::given(&active, key).is_none() {
                other.push_str(nl);
                other.push_str(item);
            }
        }
        other.push_str(nl);
        other.push_str(END);
    }
    Ok(other)
}

#[derive(Serialize, Deserialize, PartialEq, Debug)]
struct Profile {
    launch: Value,
    graphics: Values,
    tuning: Option<Vec<String>>,
}

fn target(shadows: bool) -> Profile {
    Profile {
        tuning: Some(TUNING[..if shadows { 4 } else { 2 }].iter().map(|s| s.to_string()).collect()),
        launch: json!({
            "engine": "native", "console": "series-s", "resolution": "1600x900",
            "consoleReviewed": true, "frameCap": "60", "vsync": false,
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
    let mut profile = target(false);
    profile.tuning = other_debug(&launch.debug_vars)?.1;
    for (key, value) in profile.launch.as_object_mut().unwrap() {
        *value = all.get(key).with_context(|| format!("Missing launcher option {key}"))?.clone();
    }
    for (key, value) in &mut profile.graphics {
        *value = values.get(key).cloned().unwrap_or_else(|| settings::DEFAULT.into());
    }
    Ok(profile)
}

fn merged(config: &Config, profile: &Profile) -> Result<Config> {
    let allowed = target(false);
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
    next.launch.debug_vars = combine(other_debug(&config.launch.debug_vars)?.0, &profile.tuning)?;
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

pub fn change(base: &Path, config: &Config, mode: Mode) -> Result<Applied> {
    let undo = mode == Mode::Undo;
    let dir = config::data_dir(&config.paths.data_dir)?;
    let file = backup(&dir);
    let values = settings::load(&dir)?;
    let before = snapshot(&config.launch, &values)?;
    let requested = if undo {
        serde_json::from_slice(&fs::read(&file).context("No handheld backup for this data folder")?)?
    } else {
        target(mode == Mode::Shadows)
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
pub fn handheld_preset(state: tauri::State<'_, crate::Launcher>, config: Config, mode: Mode) -> crate::Reply<Applied> {
    let _operation = state.operations.try_lock().map_err(|_| "Launcher is busy".to_owned())?;
    if state.runner.busy() || crate::native::running() {
        return Err("Stop the game before changing the handheld preset.".into());
    }
    let _lock = state.settings_io.lock().unwrap();
    crate::reply(change(&state.base, &config, mode))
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
        config.launch.sharp_shadows = true;
        config.launch.frame_cap = "30".into();
        let initial = config.launch.clone();
        let prior = settings::save(&dir, &Values::from([
            ("upscaler".into(), "xess".into()), ("frame_generation".into(), "2x".into()),
            ("first_person".into(), "on".into()), ("hdr".into(), "on".into()),
        ])).unwrap();
        let applied = change(base, &config, Mode::Standard).unwrap();
        assert_eq!(snapshot(&applied.launch, &applied.values).unwrap(), target(false));
        assert!(!applied.launch.sharp_shadows);
        assert_eq!(applied.values["first_person"], "on");
        assert!(applied.launch.debug_vars.starts_with(&initial.debug_vars));
        assert!(!fs::read_to_string(backup(&dir)).unwrap().contains("LARP_LOG"));
        config.launch = applied.launch;
        config.launch = change(base, &config, Mode::Shadows).unwrap().launch;
        assert!(config.launch.debug_vars.contains("LARP_CSM_LAMBDA=0.92"));
        config.launch.resolution = "1280x720".into();
        config.launch = change(base, &config, Mode::Standard).unwrap().launch;
        assert!(!config.launch.debug_vars.contains("LARP_LOCAL_TIER_BOOST"));
        config.launch.skip_intro = !initial.skip_intro;
        let restored = change(base, &config, Mode::Undo).unwrap();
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
        let mut bad = target(false);
        bad.tuning = Some(vec!["LARP_LOG=trace".into()]);
        assert!(merged(&config, &bad).is_err());
        bad.tuning = None;
        bad.launch["debugVars"] = json!("LARP_LOG=debug");
        assert!(merged(&config, &bad).is_err());
        assert!(change(base, &config, Mode::Undo).is_err());
        let text = b"[picture]\r\nhdr = on\r\n";
        settings::atomic_write(&settings::path(&dir), text).unwrap();
        fs::create_dir(base.join("launcher-config.json")).unwrap();
        assert!(change(base, &config, Mode::Standard).is_err());
        assert_eq!(fs::read(settings::path(&dir)).unwrap(), text);
    }

    #[test]
    fn handheld_helper_import_preserves_overrides_and_custom_edits() {
        let temp = tempfile::tempdir().unwrap();
        let base = temp.path();
        let mut config = Config::default();
        config.paths.data_dir = base.join("data");
        config.paths.cache_dir = base.join("cache");
        let dir = config::data_dir(&config.paths.data_dir).unwrap();
        let guard = [
            base.join("native/render.pack"), base.join("native/render.pack.from"),
            config.paths.cache_dir.join("pipelines/pc/pipelines.bin"),
            dir.join("7952987A/saves/story/0"), dir.join("7952987A/handheld-before.json"),
        ];
        for file in &guard {
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, b"keep").unwrap();
        }
        let raw = format!("set LARP_PC_FILE_FINER_MIB=19\r\n{BEGIN}\r\n{}\r\n{}\r\n{}\r\n{END}\r\nLARP_PC_TURN_SMOOTH=0",
            TUNING[0], TUNING[2], TUNING[3]);
        config.launch.debug_vars = raw;
        for mode in [Mode::Standard, Mode::Shadows, Mode::Standard, Mode::Undo] {
            let applied = change(base, &config, mode).unwrap();
            config.launch = applied.launch;
            let debug = crate::process::debug_vars(&config.launch.debug_vars);
            assert!(debug.problems.is_empty(), "{:?}", debug.problems);
            let val = |name: &str| debug.active.iter().find(|(key,_)| key == name).map(|(_,v)| v.clone());
            assert_eq!(val("LARP_PC_FILE_FINER_MIB").as_deref(), Some("19"));
            assert_eq!(val("LARP_PC_FILE_AT_ONCE_MIB").as_deref(), Some("32"));
            assert_eq!(val("LARP_PC_TURN_SMOOTH").as_deref(), Some("0"));
            let enabled = mode != Mode::Standard;
            assert_eq!(val("LARP_CSM_LAMBDA").as_deref(), enabled.then_some("0.92"));
            assert_eq!(val("LARP_LOCAL_TIER_BOOST").as_deref(), enabled.then_some("1.25"));
            assert_eq!(config.launch.debug_vars.matches(BEGIN).count(), 1);
            for file in &guard { assert_eq!(fs::read(file).unwrap(), b"keep"); }
        }
        assert!(other_debug(&format!("{BEGIN}\nLARP_LOG=warn\n{END}")).is_err());
        assert!(other_debug(&format!("{BEGIN}\n")).is_err());
    }
}
