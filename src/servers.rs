use crate::config::{get_app_dir, CustomServer};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::net::{ToSocketAddrs, UdpSocket};
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;
use std::time::{Duration, Instant};

pub const CREATE_NO_WINDOW: u32 = 0x08000000;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct PlotPoint {
    pub online: u32,
    pub time: u64,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct ServerInfo {
    pub number: u32,
    pub name: String,
    pub ip: String,
    pub port: u16,
    pub online: u32,
    #[serde(default)]
    pub queue: u32,
    pub maxplayers: u32,
    #[serde(default)]
    pub password: bool,
    #[serde(default)]
    pub icon: String,
    #[serde(default)]
    pub recomend: bool,
    #[serde(default, rename = "donateMultiplier")]
    pub donate_multiplier: u32,
    #[serde(default, rename = "experienceMultiplier")]
    pub exp_multiplier: u32,
    #[serde(default, rename = "plotPoints")]
    pub plot_points: Vec<PlotPoint>,
    #[serde(default)]
    pub is_custom: bool,
}

fn get_servers_cache_path() -> PathBuf {
    get_app_dir().join("servers_cache.json")
}

/// Мгновенная загрузка серверов из локального кэша (без ожидания сети при старте)
pub fn load_cached_servers() -> Vec<ServerInfo> {
    let path = get_servers_cache_path();
    if let Ok(bytes) = fs::read(&path) {
        if let Ok(mut list) = serde_json::from_slice::<Vec<ServerInfo>>(&bytes) {
            if !list.is_empty() {
                list.sort_by_key(|s| s.number);
                return list;
            }
        }
    }
    fallback_servers()
}

pub fn save_cached_servers(list: &[ServerInfo]) {
    let official: Vec<&ServerInfo> = list.iter().filter(|s| !s.is_custom).collect();
    if official.is_empty() {
        return;
    }
    if let Ok(json) = serde_json::to_vec(&official) {
        let _ = fs::write(get_servers_cache_path(), json);
    }
}

/// Загружает список серверов с официального API Arizona Games через скрытый curl.exe (CREATE_NO_WINDOW)
pub fn fetch_official_servers_network() -> Option<Vec<ServerInfo>> {
    let urls = [
        "https://api.arizona-five.com/launcher/servers",
        "https://arz-api-reserve.s-amp.com/launcher/servers",
    ];

    for url in urls {
        if let Ok(output) = Command::new("curl.exe")
            .creation_flags(CREATE_NO_WINDOW)
            .args([
                "-s",
                "-L",
                "--max-time",
                "5",
                "-A",
                "Arizona PC/0.0.144",
                url,
            ])
            .output()
        {
            if output.status.success() {
                if let Ok(json) = serde_json::from_slice::<serde_json::Value>(&output.stdout) {
                    if let Some(arr) = json.get("arizona").and_then(|v| v.as_array()) {
                        let mut list: Vec<ServerInfo> = arr
                            .iter()
                            .filter_map(|item| {
                                serde_json::from_value::<ServerInfo>(item.clone()).ok()
                            })
                            .collect();
                        list.sort_by_key(|s| s.number);
                        if !list.is_empty() {
                            save_cached_servers(&list);
                            return Some(list);
                        }
                    }
                }
            }
        }
    }

    None
}

/// Запрашивает реальный онлайн/слоты/пароль у любого SAMP-сервера по UDP Query ('i')
pub fn query_samp_info(host: &str, port: u16) -> Option<(u32, u32, bool)> {
    let addr_str = format!("{}:{}", host, port);
    let addr = addr_str.to_socket_addrs().ok()?.next()?;

    let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
    socket
        .set_read_timeout(Some(Duration::from_millis(550)))
        .ok()?;
    socket
        .set_write_timeout(Some(Duration::from_millis(550)))
        .ok()?;

    let mut packet = Vec::with_capacity(11);
    packet.extend_from_slice(b"SAMP");
    if let std::net::SocketAddr::V4(v4) = addr {
        packet.extend_from_slice(&v4.ip().octets());
    } else {
        return None;
    }
    packet.extend_from_slice(&port.to_le_bytes());
    packet.push(b'i');

    socket.send_to(&packet, addr).ok()?;

    let mut buf = [0u8; 512];
    let (len, _) = socket.recv_from(&mut buf).ok()?;
    if len >= 16 && &buf[0..4] == b"SAMP" && buf[10] == b'i' {
        let password = buf[11] != 0;
        let players = u16::from_le_bytes([buf[12], buf[13]]) as u32;
        let maxplayers = u16::from_le_bytes([buf[14], buf[15]]) as u32;
        return Some((players, maxplayers.max(1), password));
    }
    None
}

pub fn refresh_custom_stats(custom: &[CustomServer]) -> HashMap<u32, (u32, u32, bool)> {
    let mut map = HashMap::new();
    if custom.is_empty() {
        return map;
    }

    let results: Vec<(u32, Option<(u32, u32, bool)>)> = std::thread::scope(|s| {
        let handles: Vec<_> = custom
            .iter()
            .map(|c| {
                let num = c.number;
                let ip = c.ip.clone();
                let port = c.port;
                s.spawn(move || (num, query_samp_info(&ip, port)))
            })
            .collect();
        handles.into_iter().filter_map(|h| h.join().ok()).collect()
    });

    for (num, info) in results {
        if let Some(val) = info {
            map.insert(num, val);
        }
    }
    map
}

pub fn merge_servers(
    official: &[ServerInfo],
    custom: &[CustomServer],
    custom_stats: &HashMap<u32, (u32, u32, bool)>,
) -> Vec<ServerInfo> {
    let mut out = official.to_vec();
    for c in custom {
        let (online, maxplayers, password) = custom_stats
            .get(&c.number)
            .copied()
            .unwrap_or((0, 1000, c.password.as_ref().is_some_and(|p| !p.is_empty())));
        out.push(ServerInfo {
            number: c.number,
            name: c.name.clone(),
            ip: c.ip.clone(),
            port: c.port,
            online,
            queue: 0,
            maxplayers,
            password,
            icon: String::new(),
            recomend: false,
            donate_multiplier: 1,
            exp_multiplier: 1,
            plot_points: vec![],
            is_custom: true,
        });
    }
    out
}

/// Прямой замер пинга до сервера по протоколу SAMP UDP Query
pub fn ping_server(host: &str, port: u16) -> Option<u32> {
    let addr_str = format!("{}:{}", host, port);
    let addr = addr_str.to_socket_addrs().ok()?.next()?;

    let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
    socket
        .set_read_timeout(Some(Duration::from_millis(800)))
        .ok()?;
    socket
        .set_write_timeout(Some(Duration::from_millis(800)))
        .ok()?;

    // Формируем SAMP Query пакет 'p' (Ping)
    let mut packet = Vec::with_capacity(15);
    packet.extend_from_slice(b"SAMP");
    if let std::net::SocketAddr::V4(v4) = addr {
        packet.extend_from_slice(&v4.ip().octets());
    } else {
        packet.extend_from_slice(&[127, 0, 0, 1]);
    }
    packet.extend_from_slice(&port.to_le_bytes());
    packet.push(b'p');
    packet.extend_from_slice(&[0x41, 0x52, 0x5A, 0x31]);

    let start = Instant::now();
    socket.send_to(&packet, addr).ok()?;

    let mut buf = [0u8; 64];
    let (len, _) = socket.recv_from(&mut buf).ok()?;
    if len >= 11 && &buf[0..4] == b"SAMP" {
        return Some(start.elapsed().as_millis() as u32);
    }
    None
}

fn fallback_servers() -> Vec<ServerInfo> {
    let names = [
        (1, "Phoenix", "phoenix.arizona-rp.com"),
        (2, "Tucson", "tucson.arizona-rp.com"),
        (3, "Scottdale", "scottdale.arizona-rp.com"),
        (4, "Chandler", "chandler.arizona-rp.com"),
        (5, "Brainburg", "brainburg.arizona-rp.com"),
        (6, "Saint-Rose", "saintrose.arizona-rp.com"),
        (7, "Mesa", "mesa.arizona-rp.com"),
        (8, "Red-Rock", "redrock.arizona-rp.com"),
        (9, "Yuma", "yuma.arizona-rp.com"),
        (10, "Surprise", "surprise.arizona-rp.com"),
        (11, "Prescott", "prescott.arizona-rp.com"),
        (12, "Glendale", "glendale.arizona-rp.com"),
        (13, "Kingman", "kingman.arizona-rp.com"),
        (14, "Winslow", "winslow.arizona-rp.com"),
        (15, "Payson", "payson.arizona-rp.com"),
        (16, "Gilbert", "gilbert.arizona-rp.com"),
        (17, "Show-Low", "showlow.arizona-rp.com"),
        (18, "Casa-Grande", "casagrande.arizona-rp.com"),
        (19, "Page", "page.arizona-rp.com"),
        (20, "Sun-City", "suncity.arizona-rp.com"),
        (21, "Queen-Creek", "queencreek.arizona-rp.com"),
        (22, "Sedona", "sedona.arizona-rp.com"),
        (23, "Holiday", "holiday.arizona-rp.com"),
        (24, "Wednesday", "wednesday.arizona-rp.com"),
        (25, "Yava", "yava.arizona-rp.com"),
        (26, "Faraway", "faraway.arizona-rp.com"),
        (27, "Bumble Bee", "bumblebee.arizona-rp.com"),
        (28, "Christmas", "christmas.arizona-rp.com"),
        (29, "Mirage", "mirage.arizona-rp.com"),
        (30, "Love", "love.arizona-rp.com"),
        (31, "Drake", "drake.arizona-rp.com"),
        (32, "Space", "space.arizona-rp.com"),
        (33, "Home", "home.arizona-rp.com"),
    ];

    names
        .iter()
        .map(|(num, name, ip)| ServerInfo {
            number: *num,
            name: name.to_string(),
            ip: ip.to_string(),
            port: 7777,
            online: 0,
            queue: 0,
            maxplayers: 1000,
            password: false,
            icon: String::new(),
            recomend: false,
            donate_multiplier: 1,
            exp_multiplier: 1,
            plot_points: vec![],
            is_custom: false,
        })
        .collect()
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct NewsItem {
    pub title: String,
    #[serde(rename = "imageUrl")]
    pub image_url: String,
    pub url: String,
    #[serde(default)]
    pub date: String,
    #[serde(default)]
    pub description: String,
}

pub fn fallback_news() -> Vec<NewsItem> {
    vec![
        NewsItem {
            title: "Эпицентр Зла".to_string(),
            image_url: "https://rod-pc.react-group.tech/resource/web/arizona/news/32_newpreviewhalloween.webp".to_string(),
            url: "https://arizona-rp.com/posts/epicentr_zla".to_string(),
            date: "1 ноября 2026".to_string(),
            description: "Тематическое хэллоуинское обновление уже в игре!".to_string(),
        },
        NewsItem {
            title: "Мобильный движок AE 2.0".to_string(),
            image_url: "https://rod-pc.react-group.tech/resource/web/arizona/news/31_preview_ae2.webp".to_string(),
            url: "https://arizona-rp.com/posts/mobilnyj_dvizhok_ae_20".to_string(),
            date: "20 октября 2026".to_string(),
            description: "Он уже доступен в Google Play — Arizona Engine 2.0!".to_string(),
        },
        NewsItem {
            title: "Осенний календарь".to_string(),
            image_url: "https://rod-pc.react-group.tech/resource/web/arizona/news/30_previewarzstrv2.webp".to_string(),
            url: "https://arizona-rp.com/posts/osennij_kalendar".to_string(),
            date: "1 октября 2026".to_string(),
            description: "Награды за вход в игру доступны каждый день!".to_string(),
        },
        NewsItem {
            title: "Сезон Крафта".to_string(),
            image_url: "https://rod-pc.react-group.tech/resource/web/arizona/news/29_%C3%90%C2%B2%C3%90%C2%B0%C3%90%C2%B2%C3%90%C2%B0%C3%90%C2%B2%C3%90%C2%B0%C3%90%C2%B2%C3%90%C2%B0%C3%90%C2%B2%C3%91%C2%8B%C3%90%C2%B2%C3%90%C2%B0.webp".to_string(),
            url: "https://arizona-rp.com/posts/sezon_krafta".to_string(),
            date: "28 августа 2026".to_string(),
            description: "Специальный ивент по крафту лимитированных предметов!".to_string(),
        },
    ]
}

pub fn fetch_official_news_network() -> Option<Vec<NewsItem>> {
    let urls = [
        "https://api.arizona-five.com/launcher/projects",
        "https://arz-api-reserve.s-amp.com/launcher/projects",
    ];

    for url in urls {
        if let Ok(output) = Command::new("curl.exe")
            .creation_flags(CREATE_NO_WINDOW)
            .args([
                "-s",
                "-L",
                "--max-time",
                "5",
                "-A",
                "Arizona PC/0.0.144",
                url,
            ])
            .output()
        {
            if output.status.success() {
                if let Ok(json) = serde_json::from_slice::<serde_json::Value>(&output.stdout) {
                    if let Some(arr) = json.as_array() {
                        for project in arr {
                            if project.get("gameId").and_then(|g| g.as_str()) == Some("arizona") {
                                if let Some(news_arr) = project.get("news").and_then(|n| n.as_array()) {
                                    let items: Vec<NewsItem> = news_arr
                                        .iter()
                                        .filter_map(|it| serde_json::from_value::<NewsItem>(it.clone()).ok())
                                        .collect();
                                    if !items.is_empty() {
                                        return Some(items);
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    None
}
