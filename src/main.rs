#![windows_subsystem = "windows"]

mod config;
mod embedded_ui;
mod launcher;
mod mods;
mod self_update;
mod server_http;
mod servers;
mod updater;

use config::LauncherConfig;
use server_http::{get_ui_dir, start_server, UserWindowEvent};
use servers::ServerInfo;
use tao::{
    dpi::LogicalSize,
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder},
    window::{Icon as WindowIcon, WindowBuilder},
};
use tray_icon::{
    menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem},
    Icon as TrayIconImg, TrayIconBuilder, TrayIconEvent,
};
use wry::WebViewBuilder;

fn load_app_icons() -> Option<(WindowIcon, TrayIconImg)> {
    let ico_path = get_ui_dir().join("assets").join("favicon.ico");
    let bytes = std::fs::read(ico_path)
        .ok()
        .or_else(|| embedded_ui::get_embedded_ui("assets/favicon.ico").map(|b| b.to_vec()))?;
    let img = image::load_from_memory(&bytes).ok()?.into_rgba8();
    let (w, h) = img.dimensions();
    let rgba = img.into_raw();
    let win_icon = WindowIcon::from_rgba(rgba.clone(), w, h).ok()?;
    let tray_icon = TrayIconImg::from_rgba(rgba, w, h).ok()?;
    Some((win_icon, tray_icon))
}

fn find_srv_name<'a>(num: u32, cfg: &'a LauncherConfig, servers: &'a [ServerInfo]) -> &'a str {
    cfg.custom_servers
        .iter()
        .find(|s| s.number == num)
        .map(|s| s.name.as_str())
        .or_else(|| {
            servers
                .iter()
                .find(|s| s.number == num)
                .map(|s| s.name.as_str())
        })
        .unwrap_or("Arizona")
}

fn build_tray_menu(cfg: &LauncherConfig, servers: &[ServerInfo]) -> Menu {
    let menu = Menu::new();

    let active_name = find_srv_name(cfg.selected_server_number, cfg, servers);
    let play_label = format!(
        "▶ Играть: #{} {} ({})",
        cfg.selected_server_number, active_name, cfg.nickname
    );
    let play_item = MenuItem::with_id("launch_current", play_label, true, None);
    let _ = menu.append(&play_item);
    let _ = menu.append(&PredefinedMenuItem::separator());

    if !cfg.pinned_servers.is_empty() {
        for &srv_num in &cfg.pinned_servers {
            let srv_name = find_srv_name(srv_num, cfg, servers);
            let item = MenuItem::with_id(
                format!("launch:{}", srv_num),
                format!("📌 Запустить #{} {}", srv_num, srv_name),
                true,
                None,
            );
            let _ = menu.append(&item);
        }
        let _ = menu.append(&PredefinedMenuItem::separator());
    }

    let show_item = MenuItem::with_id("show", "Открыть Arizona Launcher", true, None);
    let quit_item = MenuItem::with_id("quit", "Закрыть полностью", true, None);
    let _ = menu.append(&show_item);
    let _ = menu.append(&quit_item);

    menu
}

fn main() {
    // Мгновенный запуск игры без GUI при открытии ярлыка (.lnk) AIR 8.0 или задачи из Панели задач
    if let Some(code) = launcher::handle_cli_launch() {
        std::process::exit(code);
    }

    launcher::set_app_user_model_id();

    let event_loop = EventLoopBuilder::<UserWindowEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let port = 17777;
    let (_server, config_state, servers_state) = start_server(port, proxy.clone());
    let url = format!("http://127.0.0.1:{}", port);

    let icons = load_app_icons();

    // 1. Нативное безрамочное окно с иконкой на Панели задач
    let mut wb = WindowBuilder::new()
        .with_title("Arizona Games Launcher")
        .with_inner_size(LogicalSize::new(1280.0, 760.0))
        .with_min_inner_size(LogicalSize::new(980.0, 620.0))
        .with_decorations(false);

    if let Some((ref win_ico, _)) = icons {
        wb = wb.with_window_icon(Some(win_ico.clone()));
    }

    let window = wb.build(&event_loop).expect("Не удалось создать окно");

    // 2. Иконка в системном трее с закреплёнными серверами + Jump List Панели задач
    let init_cfg = config_state.lock().unwrap().clone();
    let init_servers = servers_state.lock().unwrap().merged(&init_cfg);
    let tray_menu = build_tray_menu(&init_cfg, &init_servers);
    launcher::update_taskbar_jumplist(&init_cfg, &init_servers);

    let tray_icon = if let Some((_, tray_ico)) = icons {
        TrayIconBuilder::new()
            .with_menu(Box::new(tray_menu))
            .with_tooltip("Arizona Games Launcher")
            .with_icon(tray_ico)
            .build()
            .ok()
    } else {
        None
    };

    let proxy_menu = proxy.clone();
    MenuEvent::set_event_handler(Some(move |event: MenuEvent| {
        let id = event.id.0.as_str();
        if id == "show" {
            let _ = proxy_menu.send_event(UserWindowEvent::ShowWindow);
        } else if id == "quit" {
            let _ = proxy_menu.send_event(UserWindowEvent::ExitApp);
        } else if id == "launch_current" {
            let _ = proxy_menu.send_event(UserWindowEvent::QuickLaunchServer(0));
        } else if let Some(num_str) = id.strip_prefix("launch:") {
            if let Ok(num) = num_str.parse::<u32>() {
                let _ = proxy_menu.send_event(UserWindowEvent::QuickLaunchServer(num));
            }
        }
    }));

    let proxy_tray = proxy.clone();
    TrayIconEvent::set_event_handler(Some(move |event: TrayIconEvent| {
        if let TrayIconEvent::Click {
            button: tray_icon::MouseButton::Left,
            ..
        } = event
        {
            let _ = proxy_tray.send_event(UserWindowEvent::ShowWindow);
        }
    }));

    // 3. Встроенный WebView2 с тёмным фоном #1C1E26 (без белой вспышки при старте)
    let _webview = WebViewBuilder::new()
        .with_background_color((28, 30, 38, 255))
        .with_url(&url)
        .build(&window)
        .expect("Не удалось инициализировать WebView2");

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;

        match event {
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                let to_tray = config_state.lock().unwrap().flags.minimize_to_tray_on_close;
                if to_tray {
                    window.set_visible(false);
                } else {
                    *control_flow = ControlFlow::Exit;
                }
            }
            Event::UserEvent(user_ev) => match user_ev {
                UserWindowEvent::Minimize => {
                    window.set_minimized(true);
                }
                UserWindowEvent::MaximizeToggle => {
                    window.set_maximized(!window.is_maximized());
                }
                UserWindowEvent::CloseToTray => {
                    window.set_visible(false);
                }
                UserWindowEvent::ShowWindow => {
                    window.set_visible(true);
                    window.set_minimized(false);
                    window.set_focus();
                }
                UserWindowEvent::StartDrag => {
                    let _ = window.drag_window();
                }
                UserWindowEvent::RebuildTrayMenu => {
                    if let Some(ref tray) = tray_icon {
                        let cfg = config_state.lock().unwrap().clone();
                        let merged = servers_state.lock().unwrap().merged(&cfg);
                        tray.set_menu(Some(Box::new(build_tray_menu(&cfg, &merged))));
                    }
                }
                UserWindowEvent::QuickLaunchServer(srv_num) => {
                    let cfg = config_state.lock().unwrap().clone();
                    let merged = servers_state.lock().unwrap().merged(&cfg);
                    let target_num = if srv_num == 0 {
                        cfg.selected_server_number
                    } else {
                        srv_num
                    };
                    let resolved = launcher::resolve_config_for_server(&cfg, target_num, &merged);
                    std::thread::spawn(move || {
                        let _ = launcher::launch_game(&resolved);
                    });
                }
                UserWindowEvent::ExitApp => {
                    *control_flow = ControlFlow::Exit;
                }
            },
            _ => {}
        }
    });
}
