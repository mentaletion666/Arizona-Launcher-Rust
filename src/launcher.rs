use crate::config::{clamp_memory_mb, load_config, LauncherConfig};
use crate::servers::{load_cached_servers, merge_servers, ServerInfo, CREATE_NO_WINDOW};
use serde::Serialize;
use std::collections::HashMap;
use std::fs;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use windows::core::{HSTRING, Interface, PCWSTR, PROPVARIANT};
use windows::Win32::Foundation::BOOL;
use windows::Win32::Storage::EnhancedStorage::PKEY_Title;
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, IPersistFile, CLSCTX_INPROC_SERVER,
    COINIT_APARTMENTTHREADED,
};
use windows::Win32::UI::Shell::Common::{IObjectArray, IObjectCollection};
use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
use windows::Win32::UI::Shell::{
    DestinationList, EnumerableObjectCollection, ICustomDestinationList, IShellLinkW,
    SHGetFolderPathW, SetCurrentProcessExplicitAppUserModelID, ShellLink, CSIDL_DESKTOPDIRECTORY,
};

pub const APP_USER_MODEL_ID: &str = "Arizona.Custom.Launcher";

#[derive(Serialize)]
pub struct LaunchResult {
    pub success: bool,
    pub command_line: String,
    pub message: String,
}

/// Собирает точную командную строку для запуска gta_sa.exe (Оригинальный лаунчер + AIR 8.0 флаги)
pub fn build_command_args(cfg: &LauncherConfig) -> Vec<String> {
    let mem = clamp_memory_mb(cfg.memory_mb);
    let mut args = vec![
        "-c".to_string(),
        "-h".to_string(),
        cfg.selected_server_ip.clone(),
        "-p".to_string(),
        cfg.selected_server_port.to_string(),
        "-n".to_string(),
        cfg.nickname.clone(),
        "-mem".to_string(),
        mem.to_string(),
        "-arizona".to_string(),
    ];

    if cfg.flags.windowed {
        args.push("-window".to_string());
    }
    if cfg.flags.modern_scale {
        args.push("-modern_scale".to_string());
    }
    if cfg.flags.old_window {
        args.push("-old_window".to_string());
    }
    if cfg.flags.auto_login {
        args.push("-x".to_string());
    }
    if cfg.flags.wide_screen {
        args.push("-widescreen".to_string());
    }
    if !cfg.password.trim().is_empty() {
        args.push("-z".to_string());
        args.push(cfg.password.trim().to_string());
    }
    if cfg.flags.preload {
        args.push("-ldo".to_string());
    }
    if cfg.flags.trees_new {
        args.push("-trees_new".to_string());
    }
    if cfg.flags.shit_pc {
        args.push("-t".to_string());
    }
    if cfg.flags.cef_dirty_rects {
        args.push("-cef_dirty_rects".to_string());
    }
    if cfg.flags.auth_cef {
        args.push("-auth_cef_enable".to_string());
    }
    if cfg.flags.grass {
        args.push("-enable_grass".to_string());
    }
    if cfg.flags.old_resolution {
        args.push("-16bpp".to_string());
    }
    if cfg.flags.hdr_resolution {
        args.push("-allow_hdr".to_string());
    }
    if cfg.flags.dialog_id {
        args.push("-dialogid".to_string());
    }
    if cfg.flags.test_branch {
        args.push("-test".to_string());
    }

    let cdn = if cfg.cdn_mode.trim().is_empty() {
        "0,0,0"
    } else {
        cfg.cdn_mode.trim()
    };
    args.push("-cdn".to_string());
    args.push(cdn.to_string());

    if !cfg.custom_args.trim().is_empty() {
        for part in cfg.custom_args.split_whitespace() {
            args.push(part.to_string());
        }
    }

    args
}

/// Применяет фишки AIR Launcher 8.0 перед стартом (Off CEF, D3DX9 25=>43)
fn apply_air_tweaks(game_dir: &Path, cfg: &LauncherConfig) {
    // 1. Off CEF (переименовывает libcef.asi <-> libcef.asi.disabled)
    let cef_on = game_dir.join("libcef.asi");
    let cef_off = game_dir.join("libcef.asi.disabled");
    if cfg.flags.off_cef {
        if cef_on.exists() {
            let _ = fs::rename(&cef_on, &cef_off);
        }
    } else if cef_off.exists() && !cef_on.exists() {
        let _ = fs::rename(&cef_off, &cef_on);
    }

    // 2. D3DX9 25 => 43 (если включено и нет d3dx9_25.dll, создаёт копию из d3dx9_43.dll)
    if cfg.flags.d3dx9_patch {
        let d25 = game_dir.join("d3dx9_25.dll");
        let d43 = game_dir.join("d3dx9_43.dll");
        if !d25.exists() && d43.exists() {
            let _ = fs::copy(&d43, &d25);
        }
    }
}

/// Безопасная автоочистка временных логов и крашдампов при запуске (не удаляет пользовательские моды)
fn apply_auto_clean(game_dir: &Path) {
    for temp_file in [
        "!GAMELOG.log",
        "crashes.log",
        "fastman92limitAdjuster.log",
        "ArizonaLauncher8.0_byAIR_d3d9.log",
    ] {
        let p = game_dir.join(temp_file);
        if p.exists() && p.is_file() {
            let _ = fs::remove_file(p);
        }
    }
    let crash_dir = game_dir.join("crashlog");
    if crash_dir.is_dir() {
        if let Ok(entries) = fs::read_dir(&crash_dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.is_file() {
                    let _ = fs::remove_file(p);
                }
            }
        }
    }
}

/// Подготавливает папку `other\` и `fastman92limitAdjuster_GTASA.ini` из `arizona\`,
/// чтобы на сторонних серверах `_CoreGame.asi` не ломал лимиты fastman92.
pub fn ensure_custom_server_environment(game_dir: &Path) {
    let arizona_dir = game_dir.join("arizona");
    if !arizona_dir.is_dir() {
        return;
    }

    let other_dir = game_dir.join("other");
    let _ = fs::create_dir_all(&other_dir);

    if let Ok(entries) = fs::read_dir(&arizona_dir) {
        for entry in entries.flatten() {
            let src = entry.path();
            if !src.is_file() {
                continue;
            }
            let file_name = entry.file_name();
            let dst = other_dir.join(&file_name);

            let ext_lower = src
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.to_ascii_lowercase())
                .unwrap_or_default();
            let is_config_like = matches!(
                ext_lower.as_str(),
                "ini" | "json" | "cfg" | "ide" | "txt"
            );

            let src_len = fs::metadata(&src).map(|m| m.len()).unwrap_or(0);
            let dst_len = fs::metadata(&dst).ok().map(|m| m.len());
            let need_sync = match dst_len {
                None => true,
                Some(len) => is_config_like && len != src_len,
            };

            if need_sync {
                if dst.exists() {
                    let _ = fs::remove_file(&dst);
                }
                if fs::hard_link(&src, &dst).is_err() {
                    let _ = fs::copy(&src, &dst);
                }
            }
        }
    }

    let limits_src = arizona_dir.join("LauncherLimits.ini");
    if limits_src.is_file() {
        let fastman_ini = game_dir.join("fastman92limitAdjuster_GTASA.ini");
        let needs_repair = match fs::metadata(&fastman_ini) {
            Err(_) => true,
            Ok(meta) if meta.len() < 2048 => true,
            Ok(_) => fs::read_to_string(&fastman_ini)
                .map(|txt| !txt.contains("author = fastman92"))
                .unwrap_or(true),
        };
        if needs_repair {
            let _ = fs::copy(&limits_src, &fastman_ini);
        }
    }
}

pub fn resolve_config_for_server(
    base_cfg: &LauncherConfig,
    server_num: u32,
    servers: &[ServerInfo],
) -> LauncherConfig {
    let mut cfg = base_cfg.clone();
    if let Some(custom) = cfg.custom_servers.iter().find(|s| s.number == server_num) {
        cfg.selected_server_number = custom.number;
        cfg.selected_server_ip = custom.ip.clone();
        cfg.selected_server_port = custom.port;
        if let Some(ref nick) = custom.nickname {
            if !nick.trim().is_empty() {
                cfg.nickname = nick.trim().to_string();
            }
        }
        if let Some(ref pass) = custom.password {
            if !pass.trim().is_empty() {
                cfg.password = pass.trim().to_string();
            }
        }
        return cfg;
    }

    if let Some(srv) = servers.iter().find(|s| s.number == server_num) {
        cfg.selected_server_number = srv.number;
        cfg.selected_server_ip = srv.ip.clone();
        cfg.selected_server_port = srv.port;
    }
    cfg
}

fn find_game_exe(game_dir: &Path) -> &'static str {
    let priority_exes = ["enb.exe", "gta-sa.exe", "gtasa.exe", "gta_sa.exe"];
    for candidate in priority_exes {
        if game_dir.join(candidate).exists() {
            return candidate;
        }
    }
    "gta_sa.exe"
}

fn run_prelaunch_and_spawn(
    game_dir: &Path,
    cfg: &LauncherConfig,
    args: &[String],
    server_label: &str,
) -> LaunchResult {
    if !game_dir.exists() {
        return LaunchResult {
            success: false,
            command_line: String::new(),
            message: format!("Папка с игрой не найдена: {}", game_dir.display()),
        };
    }

    // 1. Прибиваем зависшие процессы игры (без окна консоли)
    if cfg.flags.kill_existing {
        for proc_name in ["gta_sa.exe", "gtasa.exe", "enb.exe", "gta-sa.exe"] {
            let _ = Command::new("taskkill")
                .creation_flags(CREATE_NO_WINDOW)
                .args(["/F", "/IM", proc_name, "/T"])
                .output();
        }
    }

    // 2. Фикс реестра Windows GameUX (без окна консоли)
    if cfg.flags.fix_registry {
        let reg_key = r"HKCR\Local Settings\Software\Microsoft\Windows\GameUX\ServiceLocation";
        let _ = Command::new("reg")
            .creation_flags(CREATE_NO_WINDOW)
            .args(["ADD", reg_key, "/v", "Games", "/t", "REG_SZ", "/f", "/d", ""])
            .output();
    }

    // 3. Применяем твики (Off CEF, D3DX9 25 => 43), синхронизируем other\ и опциональную очистку логов
    apply_air_tweaks(game_dir, cfg);
    ensure_custom_server_environment(game_dir);
    if cfg.flags.auto_clean {
        apply_auto_clean(game_dir);
    }

    // 4. Проверка базовых файлов игры (Check Files Upd*)
    if cfg.flags.check_files_upd {
        let required = ["gta_sa.exe", "core.asi"];
        for req in required {
            if !game_dir.join(req).exists() {
                return LaunchResult {
                    success: false,
                    command_line: String::new(),
                    message: format!("Проверка файлов: не найден обязательный файл {}", req),
                };
            }
        }
    }

    // 5. Определяем исполняемый файл
    let exe_name = find_game_exe(game_dir);
    let exe_path = game_dir.join(exe_name);
    if !exe_path.exists() {
        return LaunchResult {
            success: false,
            command_line: String::new(),
            message: format!("Исполняемый файл {} не найден в папке игры!", exe_name),
        };
    }

    let cmd_preview = format!("{} {}", exe_name, args.join(" "));

    match Command::new(&exe_path)
        .args(args)
        .current_dir(game_dir)
        .spawn()
    {
        Ok(_child) => {
            if cfg.flags.high_priority {
                let _ = Command::new("wmic")
                    .creation_flags(CREATE_NO_WINDOW)
                    .args([
                        "process",
                        "where",
                        &format!("name='{}'", exe_name),
                        "CALL",
                        "setpriority",
                        "128",
                    ])
                    .spawn();
            }

            LaunchResult {
                success: true,
                command_line: cmd_preview,
                message: format!("Игра запущена! {}", server_label),
            }
        }
        Err(e) => LaunchResult {
            success: false,
            command_line: cmd_preview,
            message: format!("Ошибка запуска {}: {}", exe_name, e),
        },
    }
}

/// Запускает игру по алгоритму официального лаунчера + AIR 8.0
pub fn launch_game(cfg: &LauncherConfig) -> LaunchResult {
    let game_dir = Path::new(&cfg.game_path);
    let args = build_command_args(cfg);
    let label = format!(
        "Сервер #{}: {}",
        cfg.selected_server_number, cfg.selected_server_ip
    );
    run_prelaunch_and_spawn(game_dir, cfg, &args, &label)
}

/// Обрабатывает прямой запуск через ярлык AIR 8.0 ("gta_sa.exe" -c -h ...) или --launch-server <N>
pub fn handle_cli_launch() -> Option<i32> {
    let raw_args: Vec<String> = std::env::args().skip(1).collect();
    if raw_args.is_empty() {
        return None;
    }

    // Вариант 1: --launch-server <number> (из Jump List панели задач или ярлыка)
    if let Some(pos) = raw_args.iter().position(|a| a == "--launch-server") {
        if let Some(num_str) = raw_args.get(pos + 1) {
            if let Ok(srv_num) = num_str.parse::<u32>() {
                let cfg = load_config();
                let official = load_cached_servers();
                let servers = merge_servers(&official, &cfg.custom_servers, &HashMap::new());
                let resolved = resolve_config_for_server(&cfg, srv_num, &servers);
                let res = launch_game(&resolved);
                return Some(if res.success { 0 } else { 1 });
            }
        }
    }

    // Вариант 2: Формат ярлыка AIR 8.0: "gta_sa.exe" -c -h <ip> -p <port> -n <nick> ...
    let is_direct_samp = raw_args.iter().any(|a| {
        let low = a.to_lowercase();
        low == "gta_sa.exe" || low == "-h" || low == "-c"
    });
    if !is_direct_samp {
        return None;
    }

    let cfg = load_config();
    let mut forwarded = Vec::with_capacity(raw_args.len());
    let mut iter = raw_args.into_iter().peekable();

    // Пропускаем первый аргумент, если это имя exe ("gta_sa.exe")
    if let Some(first) = iter.peek() {
        if first.to_lowercase().ends_with(".exe") {
            iter.next();
        }
    }

    while let Some(arg) = iter.next() {
        if arg == "-mem" {
            forwarded.push(arg);
            if let Some(val_str) = iter.next() {
                if let Ok(val) = val_str.parse::<u32>() {
                    forwarded.push(clamp_memory_mb(val).to_string());
                } else {
                    forwarded.push("4096".to_string());
                }
            }
        } else {
            forwarded.push(arg);
        }
    }

    let cfg_dir = PathBuf::from(&cfg.game_path);
    let game_dir = if cfg_dir.join("gta_sa.exe").exists() {
        cfg_dir
    } else {
        std::env::current_dir().unwrap_or(cfg_dir)
    };

    let res = run_prelaunch_and_spawn(&game_dir, &cfg, &forwarded, "Прямой запуск по ярлыку");
    Some(if res.success { 0 } else { 1 })
}

fn get_desktop_dir() -> Result<PathBuf, String> {
    let mut buf = [0u16; 260];
    let ok = unsafe { SHGetFolderPathW(None, CSIDL_DESKTOPDIRECTORY as i32, None, 0, &mut buf) };
    if ok.is_ok() {
        let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        let path_str = String::from_utf16_lossy(&buf[..len]);
        if !path_str.is_empty() {
            return Ok(PathBuf::from(path_str));
        }
    }

    std::env::var("USERPROFILE")
        .map(|p| PathBuf::from(p).join("Desktop"))
        .map_err(|e| e.to_string())
}

fn sanitize_filename(name: &str) -> String {
    name.chars()
        .map(|c| match c {
            '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            _ => c,
        })
        .collect()
}

fn create_shell_link_com(
    lnk_path: &Path,
    target: &Path,
    args: &str,
    workdir: &Path,
    icon_path: &Path,
    description: &str,
) -> Result<(), String> {
    unsafe {
        let co_hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let res = (|| -> windows::core::Result<()> {
            let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            let target_h = HSTRING::from(target.as_os_str());
            let args_h = HSTRING::from(args);
            let dir_h = HSTRING::from(workdir.as_os_str());
            let icon_h = HSTRING::from(icon_path.as_os_str());
            let desc_h = HSTRING::from(description);

            link.SetPath(&target_h)?;
            link.SetArguments(&args_h)?;
            link.SetWorkingDirectory(&dir_h)?;
            link.SetIconLocation(&icon_h, 0)?;
            link.SetDescription(&desc_h)?;

            let persist: IPersistFile = link.cast()?;
            let out_h = HSTRING::from(lnk_path.as_os_str());
            persist.Save(&out_h, BOOL::from(true))?;
            Ok(())
        })();
        if co_hr.is_ok() {
            CoUninitialize();
        }
        res.map_err(|e| format!("COM IShellLinkW error: {}", e))
    }
}

/// Создаёт ярлык (.lnk как в AIR Launcher 8.0) или .bat файл на Рабочем столе для входа в 1 клик
pub fn create_desktop_shortcut(
    cfg: &LauncherConfig,
    server_name: &str,
    kind: &str,
) -> Result<String, String> {
    let desktop = get_desktop_dir()?;
    let nick_clean = sanitize_filename(if cfg.nickname.trim().is_empty() {
        "Player"
    } else {
        cfg.nickname.trim()
    });
    let srv_clean = sanitize_filename(if server_name.trim().is_empty() {
        "Arizona"
    } else {
        server_name.trim()
    });

    let args_vec = build_command_args(cfg);
    let args_joined = args_vec.join(" ");
    let game_dir = Path::new(&cfg.game_path);
    let exe_name = find_game_exe(game_dir);
    let icon_exe = game_dir.join(exe_name);

    if kind == "bat" {
        let bat_name = format!(
            "{} - {}[{}].bat",
            nick_clean, srv_clean, cfg.selected_server_number
        );
        let bat_path = desktop.join(&bat_name);
        let content = format!(
            "@echo off\r\ncd /d \"{}\"\r\nstart \"\" \"{}\" {}\r\n",
            cfg.game_path, exe_name, args_joined
        );
        fs::write(&bat_path, content).map_err(|e| e.to_string())?;
        return Ok(format!("Батник создан на Рабочем столе: {}", bat_name));
    }

    let lnk_name = format!(
        "{} - {}[{}].lnk",
        nick_clean, srv_clean, cfg.selected_server_number
    );
    let lnk_path = desktop.join(&lnk_name);
    let self_exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let lnk_args = format!("\"gta_sa.exe\" {}", args_joined);
    let desc = format!(
        "Arizona RP — {} #{} ({})",
        srv_clean, cfg.selected_server_number, nick_clean
    );

    create_shell_link_com(
        &lnk_path,
        &self_exe,
        &lnk_args,
        game_dir,
        &icon_exe,
        &desc,
    )?;

    Ok(format!("Ярлык создан на Рабочем столе: {}", lnk_name))
}

pub fn set_app_user_model_id() {
    unsafe {
        let app_id = HSTRING::from(APP_USER_MODEL_ID);
        let _ = SetCurrentProcessExplicitAppUserModelID(&app_id);
    }
}

fn create_jumplist_task(
    exe_path: &Path,
    args: &str,
    workdir: &Path,
    icon_path: &Path,
    title: &str,
) -> windows::core::Result<IShellLinkW> {
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        let exe_h = HSTRING::from(exe_path.as_os_str());
        let args_h = HSTRING::from(args);
        let dir_h = HSTRING::from(workdir.as_os_str());
        let icon_h = HSTRING::from(icon_path.as_os_str());

        link.SetPath(&exe_h)?;
        link.SetArguments(&args_h)?;
        link.SetWorkingDirectory(&dir_h)?;
        if icon_path.exists() {
            link.SetIconLocation(&icon_h, 0)?;
        }

        let prop_store: IPropertyStore = link.cast()?;
        let pv = PROPVARIANT::from(title);
        prop_store.SetValue(&PKEY_Title, &pv)?;
        prop_store.Commit()?;
        Ok(link)
    }
}

/// Обновляет Jump List (меню при ПКМ на иконке лаунчера на Панели задач Windows)
pub fn update_taskbar_jumplist(cfg: &LauncherConfig, servers: &[ServerInfo]) {
    let cfg_clone = cfg.clone();
    let servers_clone = servers.to_vec();

    std::thread::spawn(move || unsafe {
        let exe_path = match std::env::current_exe() {
            Ok(p) => p,
            Err(_) => return,
        };
        let co_hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let _ = (|| -> windows::core::Result<()> {
            let dest_list: ICustomDestinationList =
                CoCreateInstance(&DestinationList, None, CLSCTX_INPROC_SERVER)?;
            let app_id_h = HSTRING::from(APP_USER_MODEL_ID);
            dest_list.SetAppID(&app_id_h)?;

            let mut min_slots: u32 = 10;
            let _removed: IObjectArray = dest_list.BeginList(&mut min_slots)?;

            let game_dir = Path::new(&cfg_clone.game_path);
            let icon_path = game_dir.join(find_game_exe(game_dir));

            if !cfg_clone.pinned_servers.is_empty() {
                let pinned_col: IObjectCollection =
                    CoCreateInstance(&EnumerableObjectCollection, None, CLSCTX_INPROC_SERVER)?;

                for &srv_num in &cfg_clone.pinned_servers {
                    let srv_name = cfg_clone
                        .custom_servers
                        .iter()
                        .find(|s| s.number == srv_num)
                        .map(|s| s.name.as_str())
                        .or_else(|| {
                            servers_clone
                                .iter()
                                .find(|s| s.number == srv_num)
                                .map(|s| s.name.as_str())
                        })
                        .unwrap_or("Server");

                    let title = format!("Играть: #{} {}", srv_num, srv_name);
                    let args = format!("--launch-server {}", srv_num);
                    if let Ok(task) =
                        create_jumplist_task(&exe_path, &args, game_dir, &icon_path, &title)
                    {
                        let unk: windows::core::IUnknown = task.cast()?;
                        pinned_col.AddObject(&unk)?;
                    }
                }

                let pinned_arr: IObjectArray = pinned_col.cast()?;
                let cat_h = HSTRING::from("Закреплённые сервера");
                dest_list.AppendCategory(PCWSTR(cat_h.as_ptr()), &pinned_arr)?;
            }

            let tasks_col: IObjectCollection =
                CoCreateInstance(&EnumerableObjectCollection, None, CLSCTX_INPROC_SERVER)?;
            let active_name = servers_clone
                .iter()
                .find(|s| s.number == cfg_clone.selected_server_number)
                .map(|s| s.name.as_str())
                .unwrap_or("Arizona");
            let active_title = format!(
                "Запустить текущий: #{} {}",
                cfg_clone.selected_server_number, active_name
            );
            let active_args = format!("--launch-server {}", cfg_clone.selected_server_number);
            if let Ok(task) =
                create_jumplist_task(&exe_path, &active_args, game_dir, &icon_path, &active_title)
            {
                let unk: windows::core::IUnknown = task.cast()?;
                tasks_col.AddObject(&unk)?;
            }
            let tasks_arr: IObjectArray = tasks_col.cast()?;
            dest_list.AddUserTasks(&tasks_arr)?;

            dest_list.CommitList()?;
            Ok(())
        })();

        if co_hr.is_ok() {
            CoUninitialize();
        }
    });
}

/// Починка игры (Обычная / Глубокая)
pub fn repair_game(game_path: &str, deep: bool) -> Result<String, String> {
    let game_dir = Path::new(game_path);
    if !game_dir.exists() {
        return Err(format!("Папка игры не найдена: {}", game_path));
    }

    // 1. Установка прав в реестре GameUX
    let reg_key = r"HKCR\Local Settings\Software\Microsoft\Windows\GameUX\ServiceLocation";
    let _ = Command::new("reg")
        .creation_flags(CREATE_NO_WINDOW)
        .args(["ADD", reg_key, "/v", "Games", "/t", "REG_SZ", "/f", "/d", ""])
        .output();

    // 2. Сброс пользовательских .set файлов ТОЛЬКО при глубокой починке,
    // чтобы при обычной починке не сбрасывались чувствительность мыши, управление и бинды клавиш.
    let mut actions = vec!["реестр GameUX"];

    if deep {
        if let Ok(profile) = std::env::var("USERPROFILE") {
            let user_files = PathBuf::from(profile)
                .join("Documents")
                .join("GTA San Andreas User Files");
            for set_file in ["gta_sa.set", "arizona.set"] {
                let p = user_files.join(set_file);
                if p.exists() {
                    let _ = fs::remove_file(p);
                }
            }
        }
        actions.push("сброс .set (чувствительность и управление)");

        // Восстановление отключенных системных .asi плагинов
        for core_asi in ["libcef.asi", "core.asi", "arizona.asi", "$fastman92limitAdjuster.asi"] {
            let disabled = game_dir.join(format!("{}.disabled", core_asi));
            let active = game_dir.join(core_asi);
            if disabled.exists() && !active.exists() {
                let _ = fs::rename(&disabled, &active);
            }
        }
        apply_auto_clean(game_dir);
        let d25 = game_dir.join("d3dx9_25.dll");
        let d43 = game_dir.join("d3dx9_43.dll");
        if !d25.exists() && d43.exists() {
            let _ = fs::copy(&d43, &d25);
        }
        actions.push("системные .asi и временные логи");
    }

    ensure_custom_server_environment(game_dir);
    actions.push("конфигурация лимитов fastman92 / other");

    let exe_ok = game_dir.join("gta_sa.exe").exists();
    if !exe_ok {
        return Err("Внимание: gta_sa.exe отсутствует в папке игры!".to_string());
    }

    Ok(format!(
        "{} починка завершена ({}).",
        if deep { "Глубокая" } else { "Обычная" },
        actions.join(", ")
    ))
}

/// Запуск установки драйверов из папки игры drivers/
pub fn install_drivers(game_path: &str) -> Result<String, String> {
    let drivers_dir = Path::new(game_path).join("drivers");
    if !drivers_dir.exists() {
        return Err(
            "Папка drivers не найдена в директории игры. Используйте официальный лаунчер для докачки."
                .to_string(),
        );
    }

    let installers = [
        ("dxwebsetup.exe", "/Q"),
        ("vcredist_x86_2010.exe", "/quiet /norestart"),
        ("vcredist_x86_2013.exe", "/quiet /norestart"),
        ("vc_redist17.x86.exe", "/quiet /norestart"),
        ("vc_redist17.x64.exe", "/quiet /norestart"),
    ];

    let mut cmds = Vec::new();
    let mut found_names = Vec::new();
    for (file, args) in installers {
        let p = drivers_dir.join(file);
        if p.exists() {
            found_names.push(file);
            cmds.push(format!("\"{}\" {}", p.display(), args));
        }
    }

    if cmds.is_empty() {
        let _ = Command::new("explorer.exe")
            .creation_flags(CREATE_NO_WINDOW)
            .arg(&drivers_dir)
            .spawn();
        return Ok("Открыта папка drivers/".to_string());
    }

    let chain = cmds.join(" & ");
    let ps_cmd = format!(
        "Start-Process -FilePath 'cmd.exe' -ArgumentList '/C {}' -Verb RunAs",
        chain.replace('\'', "''")
    );
    let _ = Command::new("powershell")
        .creation_flags(CREATE_NO_WINDOW)
        .args(["-NoProfile", "-Command", &ps_cmd])
        .spawn()
        .map_err(|e| e.to_string())?;

    Ok(format!(
        "Запущена установка библиотек ({}). Подтвердите UAC если появится.",
        found_names.join(", ")
    ))
}

pub fn is_autostart_enabled() -> bool {
    if let Ok(out) = Command::new("reg")
        .creation_flags(CREATE_NO_WINDOW)
        .args([
            "QUERY",
            r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
            "/v",
            "ArizonaLauncher",
        ])
        .output()
    {
        return out.status.success();
    }
    false
}

pub fn set_autostart(enabled: bool) -> Result<(), String> {
    let key = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
    if enabled {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let val = format!("\"{}\"", exe.display());
        let out = Command::new("reg")
            .creation_flags(CREATE_NO_WINDOW)
            .args(["ADD", key, "/v", "ArizonaLauncher", "/t", "REG_SZ", "/d", &val, "/f"])
            .output()
            .map_err(|e| e.to_string())?;
        if !out.status.success() {
            return Err("Не удалось добавить запись в автозагрузку".to_string());
        }
    } else {
        let _ = Command::new("reg")
            .creation_flags(CREATE_NO_WINDOW)
            .args(["DELETE", key, "/v", "ArizonaLauncher", "/f"])
            .output();
    }
    Ok(())
}
