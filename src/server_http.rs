use crate::config::{
    clamp_memory_mb, get_app_dir, load_config, reset_config, save_config, CustomServer,
    LauncherConfig,
};
use crate::launcher::{
    build_command_args, create_desktop_shortcut, install_drivers, is_autostart_enabled,
    launch_game, repair_game, resolve_config_for_server, set_autostart, update_taskbar_jumplist,
};
use crate::mods::{open_in_system, scan_mods, toggle_mod};
use crate::servers::{
    fallback_news, fetch_official_news_network, fetch_official_servers_network,
    load_cached_servers, merge_servers, ping_server, query_samp_info, refresh_custom_stats,
    NewsItem, ServerInfo, CREATE_NO_WINDOW,
};
use crate::self_update::{check_launcher_update, download_and_apply_launcher_update};
use crate::updater::UpdaterHandle;
use std::collections::HashMap;
use std::fs;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use tao::event_loop::EventLoopProxy;
use tiny_http::{Header, Method, Request, Response, Server};

#[derive(Clone, Debug)]
pub enum UserWindowEvent {
    Minimize,
    MaximizeToggle,
    CloseToTray,
    ShowWindow,
    ExitApp,
    StartDrag,
    RebuildTrayMenu,
    QuickLaunchServer(u32),
}

pub struct ServersState {
    pub official: Vec<ServerInfo>,
    pub custom_stats: HashMap<u32, (u32, u32, bool)>,
    pub news: Vec<NewsItem>,
}

impl ServersState {
    pub fn merged(&self, cfg: &LauncherConfig) -> Vec<ServerInfo> {
        merge_servers(&self.official, &cfg.custom_servers, &self.custom_stats)
    }
}

pub type SharedConfig = Arc<Mutex<LauncherConfig>>;
pub type SharedServers = Arc<Mutex<ServersState>>;

pub fn start_server(
    port: u16,
    proxy: EventLoopProxy<UserWindowEvent>,
) -> (Arc<Server>, SharedConfig, SharedServers) {
    let addr = format!("127.0.0.1:{}", port);
    let server = Arc::new(Server::http(&addr).expect("Не удалось запустить локальный сервер UI"));
    let srv_clone = Arc::clone(&server);

    let initial_cfg = load_config();
    let initial_official = load_cached_servers();

    let config_state: SharedConfig = Arc::new(Mutex::new(initial_cfg.clone()));
    let servers_state: SharedServers = Arc::new(Mutex::new(ServersState {
        official: initial_official.clone(),
        custom_stats: HashMap::new(),
        news: fallback_news(),
    }));

    let asset_cache: Arc<Mutex<HashMap<String, Vec<u8>>>> = Arc::new(Mutex::new(HashMap::new()));
    let updater_state = Arc::new(UpdaterHandle::new());

    // Фоновое обновление онлайна, списка серверов и новостей при старте без задержки открытия окна
    {
        let cfg_bg = Arc::clone(&config_state);
        let srv_bg = Arc::clone(&servers_state);
        let proxy_bg = proxy.clone();
        std::thread::spawn(move || {
            if let Some(news) = fetch_official_news_network() {
                srv_bg.lock().unwrap().news = news;
            }
            if let Some(live) = fetch_official_servers_network() {
                srv_bg.lock().unwrap().official = live;
            }
            let custom_list = cfg_bg.lock().unwrap().custom_servers.clone();
            if !custom_list.is_empty() {
                let stats = refresh_custom_stats(&custom_list);
                srv_bg.lock().unwrap().custom_stats = stats;
            }
            let cfg_snap = cfg_bg.lock().unwrap().clone();
            let merged = srv_bg.lock().unwrap().merged(&cfg_snap);
            update_taskbar_jumplist(&cfg_snap, &merged);
            let _ = proxy_bg.send_event(UserWindowEvent::RebuildTrayMenu);
        });
    }

    let cfg_http = Arc::clone(&config_state);
    let srv_http = Arc::clone(&servers_state);

    std::thread::spawn(move || {
        for request in srv_clone.incoming_requests() {
            let cfg_lock = Arc::clone(&cfg_http);
            let srv_lock = Arc::clone(&srv_http);
            let cache_lock = Arc::clone(&asset_cache);
            let upd_lock = Arc::clone(&updater_state);
            let proxy_clone = proxy.clone();
            std::thread::spawn(move || {
                handle_request(request, cfg_lock, srv_lock, cache_lock, upd_lock, proxy_clone);
            });
        }
    });

    (server, config_state, servers_state)
}

pub fn get_ui_dir() -> PathBuf {
    get_app_dir().join("ui")
}

fn json_response<T: serde::Serialize>(data: &T, status: u16) -> Response<std::io::Cursor<Vec<u8>>> {
    let body = serde_json::to_vec(data).unwrap_or_default();
    let header =
        Header::from_bytes(&b"Content-Type"[..], &b"application/json; charset=utf-8"[..]).unwrap();
    let cors = Header::from_bytes(&b"Access-Control-Allow-Origin"[..], &b"*"[..]).unwrap();
    Response::from_data(body)
        .with_status_code(status)
        .with_header(header)
        .with_header(cors)
}

fn read_body(req: &mut Request) -> String {
    let mut content = String::new();
    let _ = req.as_reader().read_to_string(&mut content);
    content
}

fn find_server_name(srv_num: u32, cfg: &LauncherConfig, servers: &[ServerInfo]) -> String {
    if let Some(c) = cfg.custom_servers.iter().find(|s| s.number == srv_num) {
        return c.name.clone();
    }
    if let Some(s) = servers.iter().find(|s| s.number == srv_num) {
        return s.name.clone();
    }
    format!("Server{}", srv_num)
}

fn resolve_theme_file(cfg: &LauncherConfig, kind: &str) -> Option<PathBuf> {
    let custom_raw = match kind {
        "bg" => cfg.custom_bg_path.trim(),
        "character" => cfg.custom_char_path.trim(),
        "logo" => cfg.custom_logo_path.trim(),
        _ => return None,
    };
    if !custom_raw.is_empty() {
        let p = PathBuf::from(custom_raw);
        if p.is_file() {
            return Some(p);
        }
    }

    if let Ok(appdata) = std::env::var("APPDATA") {
        let theme_dir = PathBuf::from(appdata)
            .join("arizona-launcher")
            .join("theme-assets");
        let manifest_path = theme_dir.join("manifest.json");
        if let Ok(text) = fs::read_to_string(manifest_path) {
            if let Ok(val) = serde_json::from_str::<serde_json::Value>(&text) {
                if let Some(rel_name) = val
                    .get("arizona")
                    .and_then(|a| a.get(kind))
                    .and_then(|v| v.as_str())
                {
                    let asset_path = theme_dir.join(rel_name);
                    if asset_path.is_file() {
                        return Some(asset_path);
                    }
                }
            }
        }
    }

    let assets_dir = get_ui_dir().join("assets");
    match kind {
        "bg" => {
            let p = assets_dir.join("3f41b5176da2298229ee.png");
            p.is_file().then_some(p)
        }
        "character" => {
            let p = assets_dir.join("66e6fc77e3943231ad6f.png");
            p.is_file().then_some(p)
        }
        "logo" => {
            for candidate in ["logo.webp", "dd93c2f3307960f8fda0.png"] {
                let p = assets_dir.join(candidate);
                if p.is_file() {
                    return Some(p);
                }
            }
            None
        }
        _ => None,
    }
}

fn mime_for_path(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .as_deref()
    {
        Some("html") => "text/html; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("js") => "application/javascript; charset=utf-8",
        Some("ico") => "image/x-icon",
        Some("png") => "image/png",
        Some("jpg") | Some("jpeg") => "image/jpeg",
        Some("webp") => "image/webp",
        Some("gif") => "image/gif",
        Some("svg") => "image/svg+xml",
        _ => "application/octet-stream",
    }
}

fn handle_request(
    mut req: Request,
    cfg_state: SharedConfig,
    srv_state: SharedServers,
    asset_cache: Arc<Mutex<HashMap<String, Vec<u8>>>>,
    updater_state: Arc<UpdaterHandle>,
    proxy: EventLoopProxy<UserWindowEvent>,
) {
    let url = req.url().to_string();
    let clean_path = url.split('?').next().unwrap_or("/");
    let method = req.method().clone();

    // --- API ДИНАМИЧЕСКИХ И СВОИХ ТЕМ ОФОРМЛЕНИЯ ---
    if method == Method::Get && clean_path.starts_with("/api/theme/") {
        let kind = clean_path.trim_start_matches("/api/theme/");
        let cfg = cfg_state.lock().unwrap().clone();
        if let Some(file_path) = resolve_theme_file(&cfg, kind) {
            if let Ok(bytes) = fs::read(&file_path) {
                let mime = mime_for_path(&file_path);
                let header = Header::from_bytes(&b"Content-Type"[..], mime.as_bytes()).unwrap();
                let cache_hdr =
                    Header::from_bytes(&b"Cache-Control"[..], &b"no-cache"[..]).unwrap();
                let _ = req.respond(
                    Response::from_data(bytes)
                        .with_header(header)
                        .with_header(cache_hdr),
                );
                return;
            }
        }
        let _ = req.respond(Response::from_string("Theme asset not found").with_status_code(404));
        return;
    }

    if clean_path == "/api/theme/pick" && method == Method::Post {
        let body = read_body(&mut req);
        let target = serde_json::from_str::<serde_json::Value>(&body)
            .ok()
            .and_then(|v| {
                v.get("target")
                    .and_then(|t| t.as_str())
                    .map(|s| s.to_string())
            })
            .unwrap_or_else(|| "bg".to_string());

        let ps_cmd = "Add-Type -AssemblyName System.Windows.Forms; \
            $dlg = New-Object System.Windows.Forms.OpenFileDialog; \
            $dlg.Filter = 'Images (*.png;*.jpg;*.jpeg;*.webp;*.gif)|*.png;*.jpg;*.jpeg;*.webp;*.gif|All files (*.*)|*.*'; \
            if ($dlg.ShowDialog() -eq 'OK') { \
                [Console]::OutputEncoding = [System.Text.Encoding]::UTF8; \
                [Console]::Out.Write($dlg.FileName) \
            }";

        let picked = std::process::Command::new("powershell")
            .creation_flags(CREATE_NO_WINDOW)
            .args(["-NoProfile", "-STA", "-Command", ps_cmd])
            .output()
            .ok()
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
            .unwrap_or_default();

        if picked.is_empty() {
            let _ = req.respond(json_response(
                &serde_json::json!({ "ok": false, "cancelled": true }),
                200,
            ));
            return;
        }

        let updated_cfg = {
            let mut cfg = cfg_state.lock().unwrap();
            match target.as_str() {
                "bg" => cfg.custom_bg_path = picked.clone(),
                "character" => cfg.custom_char_path = picked.clone(),
                "logo" => cfg.custom_logo_path = picked.clone(),
                _ => {}
            }
            let _ = save_config(&cfg);
            cfg.clone()
        };

        let _ = req.respond(json_response(
            &serde_json::json!({
                "ok": true,
                "path": picked,
                "config": updated_cfg
            }),
            200,
        ));
        return;
    }

    // --- УПРАВЛЕНИЕ НАТИВНЫМ ОКНОМ ИЗ UI ---
    if url.starts_with("/api/window/") && method == Method::Post {
        let action = url.trim_start_matches("/api/window/");
        match action {
            "minimize" => {
                let _ = proxy.send_event(UserWindowEvent::Minimize);
            }
            "maximize" => {
                let _ = proxy.send_event(UserWindowEvent::MaximizeToggle);
            }
            "close" => {
                let to_tray = cfg_state.lock().unwrap().flags.minimize_to_tray_on_close;
                if to_tray {
                    let _ = proxy.send_event(UserWindowEvent::CloseToTray);
                } else {
                    let _ = proxy.send_event(UserWindowEvent::ExitApp);
                }
            }
            "drag" => {
                let _ = proxy.send_event(UserWindowEvent::StartDrag);
            }
            "exit" => {
                let _ = proxy.send_event(UserWindowEvent::ExitApp);
            }
            _ => {}
        }
        let _ = req.respond(json_response(&serde_json::json!({ "ok": true }), 200));
        return;
    }

    // --- API КОНФИГА ---
    if url == "/api/config" && method == Method::Get {
        let cfg = cfg_state.lock().unwrap().clone();
        let cmd_preview = format!("gta_sa.exe {}", build_command_args(&cfg).join(" "));
        let resp = serde_json::json!({
            "config": cfg,
            "cmd_preview": cmd_preview,
            "autostart": is_autostart_enabled()
        });
        let _ = req.respond(json_response(&resp, 200));
        return;
    }

    if url == "/api/config" && method == Method::Post {
        let body = read_body(&mut req);
        if let Ok(mut new_cfg) = serde_json::from_str::<LauncherConfig>(&body) {
            new_cfg.memory_mb = clamp_memory_mb(new_cfg.memory_mb);
            let _ = save_config(&new_cfg);
            let cmd_preview = format!("gta_sa.exe {}", build_command_args(&new_cfg).join(" "));
            *cfg_state.lock().unwrap() = new_cfg.clone();

            let merged = srv_state.lock().unwrap().merged(&new_cfg);
            update_taskbar_jumplist(&new_cfg, &merged);
            let _ = proxy.send_event(UserWindowEvent::RebuildTrayMenu);

            let resp = serde_json::json!({
                "ok": true,
                "config": new_cfg,
                "cmd_preview": cmd_preview
            });
            let _ = req.respond(json_response(&resp, 200));
        } else {
            let err = serde_json::json!({ "ok": false, "error": "Неверный формат JSON конфига" });
            let _ = req.respond(json_response(&err, 400));
        }
        return;
    }

    if url == "/api/config/reset" && method == Method::Post {
        let cfg = reset_config();
        let cmd_preview = format!("gta_sa.exe {}", build_command_args(&cfg).join(" "));
        *cfg_state.lock().unwrap() = cfg.clone();

        let merged = srv_state.lock().unwrap().merged(&cfg);
        update_taskbar_jumplist(&cfg, &merged);
        let _ = proxy.send_event(UserWindowEvent::RebuildTrayMenu);

        let resp = serde_json::json!({
            "ok": true,
            "config": cfg,
            "cmd_preview": cmd_preview
        });
        let _ = req.respond(json_response(&resp, 200));
        return;
    }

    // --- API ЯРЛЫКОВ (.lnk / .bat) ---
    if url == "/api/shortcut" && method == Method::Post {
        let body = read_body(&mut req);
        let val = serde_json::from_str::<serde_json::Value>(&body).unwrap_or_default();
        let kind = val.get("kind").and_then(|v| v.as_str()).unwrap_or("lnk");
        let req_srv_num = val
            .get("server_number")
            .and_then(|v| v.as_u64())
            .map(|n| n as u32);
        let req_srv_name = val
            .get("server_name")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());

        let base_cfg = cfg_state.lock().unwrap().clone();
        let servers = srv_state.lock().unwrap().merged(&base_cfg);
        let srv_num = req_srv_num.unwrap_or(base_cfg.selected_server_number);
        let resolved_cfg = resolve_config_for_server(&base_cfg, srv_num, &servers);
        let srv_name = req_srv_name.unwrap_or_else(|| find_server_name(srv_num, &base_cfg, &servers));

        match create_desktop_shortcut(&resolved_cfg, &srv_name, kind) {
            Ok(msg) => {
                let _ = req.respond(json_response(
                    &serde_json::json!({ "ok": true, "message": msg }),
                    200,
                ));
            }
            Err(e) => {
                let _ = req.respond(json_response(
                    &serde_json::json!({ "ok": false, "message": e }),
                    400,
                ));
            }
        }
        return;
    }

    // --- API СЕРВЕРОВ ---
    if url == "/api/servers" && method == Method::Get {
        let cfg = cfg_state.lock().unwrap().clone();
        let servers = srv_state.lock().unwrap().merged(&cfg);
        let _ = req.respond(json_response(&servers, 200));
        return;
    }

    if url == "/api/servers/refresh" && method == Method::Post {
        if let Some(live) = fetch_official_servers_network() {
            srv_state.lock().unwrap().official = live;
        }
        let cfg = cfg_state.lock().unwrap().clone();
        let stats = refresh_custom_stats(&cfg.custom_servers);
        {
            let mut st = srv_state.lock().unwrap();
            st.custom_stats = stats;
            let merged = st.merged(&cfg);
            let _ = req.respond(json_response(&merged, 200));
        }
        return;
    }

    if url == "/api/servers/custom" && method == Method::Post {
        let body = read_body(&mut req);
        if let Ok(val) = serde_json::from_str::<serde_json::Value>(&body) {
            let name = val
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim()
                .to_string();
            let raw_ip = val
                .get("ip")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim()
                .to_string();
            let mut port = val.get("port").and_then(|v| v.as_u64()).unwrap_or(0) as u16;
            let mut ip = raw_ip.clone();
            if let Some((host_part, port_part)) = raw_ip.rsplit_once(':') {
                ip = host_part.trim().to_string();
                if port == 0 {
                    if let Ok(p) = port_part.trim().parse::<u16>() {
                        port = p;
                    }
                }
            }
            if port == 0 {
                port = 7777;
            }

            if name.is_empty() || ip.is_empty() {
                let _ = req.respond(json_response(
                    &serde_json::json!({ "ok": false, "error": "Укажите название и IP сервера" }),
                    400,
                ));
                return;
            }

            let nickname = val
                .get("nickname")
                .and_then(|v| v.as_str())
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
            let password = val
                .get("password")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string())
                .filter(|s| !s.is_empty());

            let req_num = val
                .get("number")
                .and_then(|v| v.as_u64())
                .unwrap_or(0) as u32;

            let updated_cfg = {
                let mut cfg = cfg_state.lock().unwrap();
                let assign_num = if req_num > 0 {
                    req_num
                } else {
                    let max_custom = cfg
                        .custom_servers
                        .iter()
                        .map(|s| s.number)
                        .max()
                        .unwrap_or(100);
                    max_custom.max(100) + 1
                };

                let entry = CustomServer {
                    number: assign_num,
                    name,
                    ip: ip.clone(),
                    port,
                    nickname,
                    password,
                };

                if let Some(existing) = cfg
                    .custom_servers
                    .iter_mut()
                    .find(|s| s.number == assign_num)
                {
                    *existing = entry.clone();
                } else {
                    cfg.custom_servers.push(entry.clone());
                }

                let _ = save_config(&cfg);
                (cfg.clone(), assign_num)
            };

            let (cfg_snap, srv_num) = updated_cfg;
            if let Some(info) = query_samp_info(&ip, port) {
                srv_state.lock().unwrap().custom_stats.insert(srv_num, info);
            }
            let merged = srv_state.lock().unwrap().merged(&cfg_snap);
            update_taskbar_jumplist(&cfg_snap, &merged);
            let _ = proxy.send_event(UserWindowEvent::RebuildTrayMenu);

            let _ = req.respond(json_response(
                &serde_json::json!({
                    "ok": true,
                    "number": srv_num,
                    "servers": merged,
                    "config": cfg_snap
                }),
                200,
            ));
            return;
        }
        let _ = req.respond(json_response(
            &serde_json::json!({ "ok": false, "error": "Неверный формат запроса" }),
            400,
        ));
        return;
    }

    if url == "/api/servers/custom/delete" && method == Method::Post {
        let body = read_body(&mut req);
        if let Ok(val) = serde_json::from_str::<serde_json::Value>(&body) {
            let num = val.get("number").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
            let cfg_snap = {
                let mut cfg = cfg_state.lock().unwrap();
                cfg.custom_servers.retain(|s| s.number != num);
                cfg.favorite_servers.retain(|&n| n != num);
                cfg.pinned_servers.retain(|&n| n != num);
                let _ = save_config(&cfg);
                cfg.clone()
            };
            srv_state.lock().unwrap().custom_stats.remove(&num);
            let merged = srv_state.lock().unwrap().merged(&cfg_snap);
            update_taskbar_jumplist(&cfg_snap, &merged);
            let _ = proxy.send_event(UserWindowEvent::RebuildTrayMenu);

            let _ = req.respond(json_response(
                &serde_json::json!({
                    "ok": true,
                    "servers": merged,
                    "config": cfg_snap
                }),
                200,
            ));
            return;
        }
    }

    if url == "/api/servers/pin" && method == Method::Post {
        let body = read_body(&mut req);
        if let Ok(val) = serde_json::from_str::<serde_json::Value>(&body) {
            let num = val.get("number").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
            if num > 0 {
                let (cfg_snap, pinned_now) = {
                    let mut cfg = cfg_state.lock().unwrap();
                    let pinned_now = if let Some(pos) =
                        cfg.pinned_servers.iter().position(|&n| n == num)
                    {
                        cfg.pinned_servers.remove(pos);
                        false
                    } else {
                        cfg.pinned_servers.push(num);
                        true
                    };
                    let _ = save_config(&cfg);
                    (cfg.clone(), pinned_now)
                };
                let merged = srv_state.lock().unwrap().merged(&cfg_snap);
                update_taskbar_jumplist(&cfg_snap, &merged);
                let _ = proxy.send_event(UserWindowEvent::RebuildTrayMenu);

                let _ = req.respond(json_response(
                    &serde_json::json!({
                        "ok": true,
                        "pinned": pinned_now,
                        "pinned_servers": cfg_snap.pinned_servers
                    }),
                    200,
                ));
                return;
            }
        }
    }

    if url == "/api/news" && method == Method::Get {
        let news = srv_state.lock().unwrap().news.clone();
        let _ = req.respond(json_response(&news, 200));
        return;
    }

    if url.starts_with("/api/ping") && method == Method::Post {
        let body = read_body(&mut req);
        if let Ok(val) = serde_json::from_str::<serde_json::Value>(&body) {
            let ip = val.get("ip").and_then(|v| v.as_str()).unwrap_or("");
            let port = val.get("port").and_then(|v| v.as_u64()).unwrap_or(7777) as u16;
            let ping = ping_server(ip, port);
            let resp = serde_json::json!({ "ping": ping });
            let _ = req.respond(json_response(&resp, 200));
            return;
        }
    }

    // --- API САМООБНОВЛЕНИЯ ЛАУНЧЕРА (GITHUB RELEASES) ---
    if url == "/api/launcher/update/check" && method == Method::Get {
        match check_launcher_update() {
            Ok(info) => {
                let _ = req.respond(json_response(
                    &serde_json::json!({ "ok": true, "info": info }),
                    200,
                ));
            }
            Err(e) => {
                let _ = req.respond(json_response(
                    &serde_json::json!({ "ok": false, "error": e }),
                    200,
                ));
            }
        }
        return;
    }

    if url == "/api/launcher/update/apply" && method == Method::Post {
        let body = read_body(&mut req);
        let mut dl_url = serde_json::from_str::<serde_json::Value>(&body)
            .ok()
            .and_then(|v| v.get("download_url").and_then(|u| u.as_str()).map(|s| s.to_string()))
            .unwrap_or_default();

        if dl_url.is_empty() {
            if let Ok(info) = check_launcher_update() {
                dl_url = info.download_url;
            }
        }

        match download_and_apply_launcher_update(&dl_url) {
            Ok(msg) => {
                let _ = req.respond(json_response(
                    &serde_json::json!({ "ok": true, "message": msg }),
                    200,
                ));
                let _ = proxy.send_event(UserWindowEvent::ExitApp);
            }
            Err(e) => {
                let _ = req.respond(json_response(
                    &serde_json::json!({ "ok": false, "error": e }),
                    400,
                ));
            }
        }
        return;
    }

    // --- API ПОЧИНКИ / ДРАЙВЕРОВ / АВТОЗАПУСКА / ДЕЛЬТА-ОБНОВЛЕНИЯ ---
    if url == "/api/update/status" && method == Method::Get {
        let snap = updater_state.snapshot();
        let _ = req.respond(json_response(&snap, 200));
        return;
    }

    if (url == "/api/update/start" || url == "/api/update/check") && method == Method::Post {
        let cfg = cfg_state.lock().unwrap().clone();
        match updater_state.start_check(cfg.game_path, cfg.flags.test_branch) {
            Ok(()) => {
                let _ = req.respond(json_response(
                    &serde_json::json!({ "ok": true }),
                    200,
                ));
            }
            Err(e) => {
                let _ = req.respond(json_response(
                    &serde_json::json!({ "ok": false, "error": e }),
                    400,
                ));
            }
        }
        return;
    }

    if url == "/api/update/apply" && method == Method::Post {
        let body = read_body(&mut req);
        let selected: Option<Vec<String>> = serde_json::from_str::<serde_json::Value>(&body)
            .ok()
            .and_then(|v| v.get("selected_files").cloned())
            .and_then(|arr| serde_json::from_value(arr).ok());

        match updater_state.start_apply(selected) {
            Ok(()) => {
                let _ = req.respond(json_response(
                    &serde_json::json!({ "ok": true }),
                    200,
                ));
            }
            Err(e) => {
                let _ = req.respond(json_response(
                    &serde_json::json!({ "ok": false, "error": e }),
                    400,
                ));
            }
        }
        return;
    }

    if url == "/api/update/cancel" && method == Method::Post {
        updater_state.cancel();
        let _ = req.respond(json_response(&serde_json::json!({ "ok": true }), 200));
        return;
    }

    if url == "/api/repair" && method == Method::Post {
        let body = read_body(&mut req);
        let deep = serde_json::from_str::<serde_json::Value>(&body)
            .ok()
            .and_then(|v| v.get("deep").and_then(|d| d.as_bool()))
            .unwrap_or(false);
        let game_path = cfg_state.lock().unwrap().game_path.clone();
        match repair_game(&game_path, deep) {
            Ok(msg) => {
                let _ = req.respond(json_response(
                    &serde_json::json!({ "ok": true, "message": msg }),
                    200,
                ));
            }
            Err(e) => {
                let _ = req.respond(json_response(
                    &serde_json::json!({ "ok": false, "message": e }),
                    400,
                ));
            }
        }
        return;
    }

    if url == "/api/drivers" && method == Method::Post {
        let game_path = cfg_state.lock().unwrap().game_path.clone();
        match install_drivers(&game_path) {
            Ok(msg) => {
                let _ = req.respond(json_response(
                    &serde_json::json!({ "ok": true, "message": msg }),
                    200,
                ));
            }
            Err(e) => {
                let _ = req.respond(json_response(
                    &serde_json::json!({ "ok": false, "message": e }),
                    400,
                ));
            }
        }
        return;
    }

    if url == "/api/autostart" && method == Method::Get {
        let _ = req.respond(json_response(
            &serde_json::json!({ "enabled": is_autostart_enabled() }),
            200,
        ));
        return;
    }

    if url == "/api/autostart" && method == Method::Post {
        let body = read_body(&mut req);
        let enabled = serde_json::from_str::<serde_json::Value>(&body)
            .ok()
            .and_then(|v| v.get("enabled").and_then(|e| e.as_bool()))
            .unwrap_or_else(|| !is_autostart_enabled());
        match set_autostart(enabled) {
            Ok(_) => {
                let _ = req.respond(json_response(
                    &serde_json::json!({ "ok": true, "enabled": enabled }),
                    200,
                ));
            }
            Err(e) => {
                let _ = req.respond(json_response(
                    &serde_json::json!({ "ok": false, "error": e }),
                    400,
                ));
            }
        }
        return;
    }

    // --- API МОДОВ ---
    if url == "/api/mods" && method == Method::Get {
        let game_path = cfg_state.lock().unwrap().game_path.clone();
        let mods = scan_mods(&game_path);
        let _ = req.respond(json_response(&mods, 200));
        return;
    }

    if url == "/api/mods/toggle" && method == Method::Post {
        let body = read_body(&mut req);
        let game_path = cfg_state.lock().unwrap().game_path.clone();
        if let Ok(val) = serde_json::from_str::<serde_json::Value>(&body) {
            let rel = val.get("relative_path").and_then(|v| v.as_str()).unwrap_or("");
            match toggle_mod(&game_path, rel) {
                Ok(_) => {
                    let updated = scan_mods(&game_path);
                    let resp = serde_json::json!({ "ok": true, "mods": updated });
                    let _ = req.respond(json_response(&resp, 200));
                }
                Err(e) => {
                    let resp = serde_json::json!({ "ok": false, "error": e });
                    let _ = req.respond(json_response(&resp, 400));
                }
            }
            return;
        }
    }

    if url == "/api/open" && method == Method::Post {
        let body = read_body(&mut req);
        let game_path = cfg_state.lock().unwrap().game_path.clone();
        if let Ok(val) = serde_json::from_str::<serde_json::Value>(&body) {
            let rel = val.get("relative_path").and_then(|v| v.as_str()).unwrap_or("");
            if rel.starts_with("http://") || rel.starts_with("https://") {
                let _ = std::process::Command::new("cmd")
                    .creation_flags(CREATE_NO_WINDOW)
                    .args(["/C", "start", "", rel])
                    .spawn();
                let _ = req.respond(json_response(&serde_json::json!({ "ok": true }), 200));
                return;
            }
            match open_in_system(&game_path, rel) {
                Ok(_) => {
                    let _ = req.respond(json_response(&serde_json::json!({ "ok": true }), 200));
                }
                Err(e) => {
                    let _ = req.respond(json_response(
                        &serde_json::json!({ "ok": false, "error": e }),
                        400,
                    ));
                }
            }
            return;
        }
    }

    if url == "/api/launch" && method == Method::Post {
        let body = read_body(&mut req);
        let req_srv_num = serde_json::from_str::<serde_json::Value>(&body)
            .ok()
            .and_then(|v| v.get("server_number").and_then(|n| n.as_u64()))
            .map(|n| n as u32);

        let cfg = cfg_state.lock().unwrap().clone();
        let launch_cfg = if let Some(srv_num) = req_srv_num {
            let servers = srv_state.lock().unwrap().merged(&cfg);
            resolve_config_for_server(&cfg, srv_num, &servers)
        } else {
            cfg
        };
        let res = launch_game(&launch_cfg);
        let _ = req.respond(json_response(&res, 200));
        return;
    }

    if url == "/api/logs" && method == Method::Get {
        let game_path = cfg_state.lock().unwrap().game_path.clone();
        let base = Path::new(&game_path);
        let log_files = [
            ("moonloader.log", base.join("moonloader").join("moonloader.log")),
            ("!GAMELOG.txt", base.join("!GAMELOG.txt")),
            ("arizona.log", base.join("arizona.log")),
            ("crashes.log", base.join("crashes.log")),
        ];
        let mut logs_out = serde_json::Map::new();
        for (name, path) in log_files {
            if let Ok(bytes) = fs::read(&path) {
                let text = String::from_utf8_lossy(&bytes);
                let lines: Vec<&str> = text.lines().rev().take(80).collect();
                let tail: Vec<&str> = lines.into_iter().rev().collect();
                logs_out.insert(
                    name.to_string(),
                    serde_json::Value::String(tail.join("\n")),
                );
            }
        }
        let _ = req.respond(json_response(&logs_out, 200));
        return;
    }

    // --- СТАТИЧЕСКИЕ ФАЙЛЫ ИЗ ПАПКИ ui/ ---
    let clean_path = url.split('?').next().unwrap_or("/");
    let rel = if clean_path == "/" {
        "index.html"
    } else {
        clean_path.trim_start_matches('/')
    };

    let is_asset = rel.starts_with("assets/");
    let file_path = get_ui_dir().join(rel.replace('/', "\\"));
    let maybe_bytes = if is_asset {
        let cached = asset_cache.lock().unwrap().get(rel).cloned();
        if let Some(b) = cached {
            Some(b)
        } else if file_path.exists() && file_path.is_file() {
            if let Ok(b) = fs::read(&file_path) {
                asset_cache.lock().unwrap().insert(rel.to_string(), b.clone());
                Some(b)
            } else {
                None
            }
        } else {
            crate::embedded_ui::get_embedded_ui(rel).map(|b| b.to_vec())
        }
    } else if file_path.exists() && file_path.is_file() {
        fs::read(&file_path).ok()
    } else {
        crate::embedded_ui::get_embedded_ui(rel).map(|b| b.to_vec())
    };

    if let Some(bytes) = maybe_bytes {
        let mime = match file_path.extension().and_then(|e| e.to_str()).unwrap_or("") {
            "html" => "text/html; charset=utf-8",
            "css" => "text/css; charset=utf-8",
            "js" => "application/javascript; charset=utf-8",
            "ico" => "image/x-icon",
            "png" => "image/png",
            "webp" => "image/webp",
            "svg" => "image/svg+xml",
            _ => "application/octet-stream",
        };
        let header = Header::from_bytes(&b"Content-Type"[..], mime.as_bytes()).unwrap();
        let cache_hdr = if is_asset {
            Header::from_bytes(&b"Cache-Control"[..], &b"public, max-age=86400"[..]).unwrap()
        } else {
            Header::from_bytes(&b"Cache-Control"[..], &b"no-store"[..]).unwrap()
        };
        let _ = req.respond(
            Response::from_data(bytes)
                .with_header(header)
                .with_header(cache_hdr),
        );
        return;
    }

    let _ = req.respond(Response::from_string("404 Not Found").with_status_code(404));
}
