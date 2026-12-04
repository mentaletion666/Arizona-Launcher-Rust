use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

fn default_true() -> bool {
    true
}

fn default_pinned_servers() -> Vec<u32> {
    vec![16, 11]
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct CustomServer {
    pub number: u32,
    pub name: String,
    pub ip: String,
    pub port: u16,
    #[serde(default)]
    pub nickname: Option<String>,
    #[serde(default)]
    pub password: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct LaunchFlags {
    #[serde(default = "default_true")]
    pub wide_screen: bool,
    #[serde(default = "default_true")]
    pub auto_login: bool,
    #[serde(default)]
    pub preload: bool,
    #[serde(default = "default_true")]
    pub windowed: bool,
    #[serde(default = "default_true")]
    pub modern_scale: bool,
    #[serde(default)]
    pub cef_dirty_rects: bool,
    #[serde(default = "default_true")]
    pub auth_cef: bool,
    #[serde(default)]
    pub grass: bool,
    #[serde(default)]
    pub old_resolution: bool,
    #[serde(default)]
    pub hdr_resolution: bool,
    #[serde(default)]
    pub shit_pc: bool,
    #[serde(default)]
    pub trees_new: bool,
    #[serde(default)]
    pub auto_clean: bool,
    #[serde(default)]
    pub test_branch: bool,
    // AIR 8.0 Extra options
    #[serde(default)]
    pub off_cef: bool,
    #[serde(default)]
    pub dialog_id: bool,
    #[serde(default)]
    pub d3dx9_patch: bool,
    #[serde(default)]
    pub old_window: bool,
    #[serde(default)]
    pub check_files_upd: bool,
    // Rust Boost options
    #[serde(default = "default_true")]
    pub high_priority: bool,
    #[serde(default = "default_true")]
    pub kill_existing: bool,
    #[serde(default = "default_true")]
    pub fix_registry: bool,
    #[serde(default = "default_true")]
    pub minimize_to_tray_on_close: bool,
}

impl Default for LaunchFlags {
    fn default() -> Self {
        Self {
            wide_screen: true,
            auto_login: true,
            preload: false,
            windowed: true,
            modern_scale: true,
            cef_dirty_rects: false,
            auth_cef: true,
            grass: false,
            old_resolution: false,
            hdr_resolution: false,
            shit_pc: false,
            trees_new: false,
            auto_clean: false,
            test_branch: false,
            off_cef: false,
            dialog_id: false,
            d3dx9_patch: false,
            old_window: false,
            check_files_upd: false,
            high_priority: true,
            kill_existing: true,
            fix_registry: true,
            minimize_to_tray_on_close: true,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct LauncherConfig {
    pub nickname: String,
    pub password: String,
    pub game_path: String,
    pub memory_mb: u32,
    pub cdn_mode: String, // "0,0,0" (Don't use), "0,0,1", "1,1,1"
    pub selected_server_number: u32,
    pub selected_server_ip: String,
    pub selected_server_port: u16,
    pub custom_args: String,
    pub favorite_servers: Vec<u32>,
    #[serde(default)]
    pub custom_servers: Vec<CustomServer>,
    #[serde(default = "default_pinned_servers")]
    pub pinned_servers: Vec<u32>,
    #[serde(default)]
    pub custom_bg_path: String,
    #[serde(default)]
    pub custom_char_path: String,
    #[serde(default)]
    pub custom_logo_path: String,
    #[serde(default)]
    pub hide_character: bool,
    #[serde(default = "default_true")]
    pub show_news: bool,
    #[serde(default)]
    pub flags: LaunchFlags,
}

impl Default for LauncherConfig {
    fn default() -> Self {
        let mut nickname = String::from("Vladimir_McPutin");
        let mut selected_server_number = 11;

        if let Ok(appdata) = std::env::var("APPDATA") {
            let orig_path = PathBuf::from(appdata)
                .join("arizona-launcher")
                .join("settings.json");
            if let Ok(text) = fs::read_to_string(orig_path) {
                if let Ok(val) = serde_json::from_str::<serde_json::Value>(&text) {
                    if let Some(u) = val
                        .get("arizona")
                        .and_then(|a| a.get("userName"))
                        .and_then(|u| u.as_str())
                    {
                        if !u.is_empty() {
                            nickname = u.to_string();
                        }
                    }
                    if let Some(srv) = val
                        .get("arizona")
                        .and_then(|a| a.get("lastSelectedServerId"))
                        .and_then(|s| s.as_u64())
                    {
                        selected_server_number = srv as u32;
                    }
                }
            }
        }

        Self {
            nickname,
            password: String::new(),
            game_path: String::from(r"C:\Games\Arizona Games Launcher\bin\arizona"),
            memory_mb: 4096,
            cdn_mode: String::from("0,0,0"),
            selected_server_number,
            selected_server_ip: String::from("prescott.arizona-rp.com"),
            selected_server_port: 7777,
            custom_args: String::new(),
            favorite_servers: vec![selected_server_number],
            custom_servers: Vec::new(),
            pinned_servers: default_pinned_servers(),
            custom_bg_path: String::new(),
            custom_char_path: String::new(),
            custom_logo_path: String::new(),
            hide_character: false,
            show_news: true,
            flags: LaunchFlags::default(),
        }
    }
}

pub fn clamp_memory_mb(mem: u32) -> u32 {
    mem.clamp(1024, 4096)
}

pub fn get_app_dir() -> PathBuf {
    if let Ok(custom_dir) = std::env::var("ARIZONA_LAUNCHER_APP_DIR") {
        let p = PathBuf::from(custom_dir);
        if p.exists() {
            return p;
        }
    }

    let mut dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|p| p.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."));

    if dir.ends_with("release") || dir.ends_with("debug") {
        let mut cur = dir.parent().map(|p| p.to_path_buf());
        while let Some(p) = cur {
            if p.ends_with("target") {
                if let Some(proj) = p.parent() {
                    dir = proj.to_path_buf();
                }
                break;
            }
            cur = p.parent().map(|pp| pp.to_path_buf());
        }
    }
    dir
}

pub fn get_config_path() -> PathBuf {
    get_app_dir().join("launcher_config.json")
}

pub fn load_config() -> LauncherConfig {
    let path = get_config_path();
    if let Ok(content) = fs::read_to_string(&path) {
        if let Ok(mut cfg) = serde_json::from_str::<LauncherConfig>(&content) {
            cfg.memory_mb = clamp_memory_mb(cfg.memory_mb);
            return cfg;
        }
    }
    let cfg = LauncherConfig::default();
    let _ = save_config(&cfg);
    cfg
}

pub fn save_config(cfg: &LauncherConfig) -> Result<(), String> {
    let path = get_config_path();
    let mut normalized = cfg.clone();
    normalized.memory_mb = clamp_memory_mb(normalized.memory_mb);
    let json = serde_json::to_string_pretty(&normalized).map_err(|e| e.to_string())?;
    fs::write(path, json).map_err(|e| e.to_string())
}

pub fn reset_config() -> LauncherConfig {
    let cfg = LauncherConfig::default();
    let _ = save_config(&cfg);
    cfg
}
