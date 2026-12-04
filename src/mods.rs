use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct ModItem {
    pub name: String,
    pub file_name: String,
    pub relative_path: String,
    pub category: String, // "asi", "lua", "cleo", "sf"
    pub enabled: bool,
    pub size_kb: u64,
    pub is_core: bool,
    pub has_config: Option<String>,
}

const CORE_FILES: &[&str] = &[
    "arizona.asi",
    "arizona_configurator.asi",
    "core.asi",
    "_coregame.asi",
    "$fastman92limitadjuster.asi",
    "libcef.asi",
    "moonloader.asi",
    "cleo.asi",
    "sampfuncs.asi",
    "modloader.asi",
    "crashes.asi",
    "silentpatchsa.asi",
    "vorbisfile.dll",
];

pub fn scan_mods(game_path: &str) -> Vec<ModItem> {
    let base = Path::new(game_path);
    let mut items = Vec::new();

    if !base.exists() {
        return items;
    }

    // 1. Сканируем корень игры (.asi и .asi.disabled)
    scan_dir(base, base, "asi", &["asi"], &mut items);

    // 2. Сканируем moonloader (.lua, .luac и .disabled)
    let ml_dir = base.join("moonloader");
    if ml_dir.exists() {
        scan_dir(base, &ml_dir, "lua", &["lua", "luac"], &mut items);
    }

    // 3. Сканируем cleo (.cs, .cleo и .disabled)
    let cleo_dir = base.join("cleo");
    if cleo_dir.exists() {
        scan_dir(base, &cleo_dir, "cleo", &["cs", "cleo"], &mut items);
    }

    // 4. Сканируем SAMPFUNCS (.sf и .disabled)
    let sf_dir = base.join("SAMPFUNCS");
    if sf_dir.exists() {
        scan_dir(base, &sf_dir, "sf", &["sf"], &mut items);
    }

    // Сортируем: сначала пользовательские скрипты, затем системные
    items.sort_by(|a, b| {
        a.is_core
            .cmp(&b.is_core)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });

    items
}

fn scan_dir(
    base_root: &Path,
    dir: &Path,
    category: &str,
    valid_exts: &[&str],
    out: &mut Vec<ModItem>,
) {
    let entries = match fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return,
    };

    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }

        let file_name = match path.file_name().and_then(|n| n.to_str()) {
            Some(n) => n.to_string(),
            None => continue,
        };

        let lower = file_name.to_lowercase();
        let (enabled, clean_name) = if lower.ends_with(".disabled") {
            let without_dis = &file_name[..file_name.len() - ".disabled".len()];
            (false, without_dis.to_string())
        } else {
            (true, file_name.clone())
        };

        let clean_lower = clean_name.to_lowercase();
        let matches_ext = valid_exts
            .iter()
            .any(|ext| clean_lower.ends_with(&format!(".{}", ext)));

        if !matches_ext {
            continue;
        }

        let size_kb = entry.metadata().map(|m| (m.len() + 512) / 1024).unwrap_or(0);
        let rel_path = path
            .strip_prefix(base_root)
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/");

        let is_core = CORE_FILES.contains(&clean_lower.as_str());

        // Проверим, есть ли рядом .ini или .json конфиг с таким же именем
        let stem = Path::new(&clean_name)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or(&clean_name);

        let mut has_config = None;
        for cfg_ext in ["ini", "json", "cfg"] {
            let candidate = dir.join(format!("{}.{}", stem, cfg_ext));
            if candidate.exists() {
                if let Ok(rel_cfg) = candidate.strip_prefix(base_root) {
                    has_config = Some(rel_cfg.to_string_lossy().replace('\\', "/"));
                    break;
                }
            }
        }

        out.push(ModItem {
            name: clean_name,
            file_name,
            relative_path: rel_path,
            category: category.to_string(),
            enabled,
            size_kb,
            is_core,
            has_config,
        });
    }
}

/// Переключает состояние мода (переименовывает в `.disabled` или обратно)
pub fn toggle_mod(game_path: &str, relative_path: &str) -> Result<String, String> {
    let base = PathBuf::from(game_path);
    let target = base.join(relative_path.replace('/', "\\"));

    if !target.exists() {
        return Err(format!("Файл не найден: {}", target.display()));
    }

    let file_name = target
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or("Некорректное имя файла")?;

    let new_path = if file_name.to_lowercase().ends_with(".disabled") {
        let restored = &file_name[..file_name.len() - ".disabled".len()];
        target.with_file_name(restored)
    } else {
        target.with_file_name(format!("{}.disabled", file_name))
    };

    fs::rename(&target, &new_path).map_err(|e| {
        format!(
            "Не удалось переименовать файл (возможно, игра запущена): {}",
            e
        )
    })?;

    Ok(new_path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string())
}

/// Открывает конфиг мода или папку в проводнике / блокноте
pub fn open_in_system(game_path: &str, relative_path: &str) -> Result<(), String> {
    let base = PathBuf::from(game_path);
    let target = if relative_path.is_empty() {
        base
    } else {
        base.join(relative_path.replace('/', "\\"))
    };

    if !target.exists() {
        return Err(format!("Путь не существует: {}", target.display()));
    }

    if target.is_dir() {
        Command::new("explorer.exe")
            .arg(&target)
            .spawn()
            .map_err(|e| e.to_string())?;
    } else {
        Command::new("notepad.exe")
            .arg(&target)
            .spawn()
            .map_err(|e| e.to_string())?;
    }

    Ok(())
}
