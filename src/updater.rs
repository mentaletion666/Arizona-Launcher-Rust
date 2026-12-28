use reqwest::blocking::Client;
use reqwest::header::{ACCEPT_RANGES, RANGE};
use reqwest::StatusCode;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, UNIX_EPOCH};

const MANIFEST_RELEASE_URL: &str = "https://pc.az-ins.com/release/game.json";
const BASE_RELEASE_URL: &str = "https://pc.az-ins.com/release/game/";
const MANIFEST_TEST_URL: &str = "https://pc.az-ins.com/test/game.json";
const BASE_TEST_URL: &str = "https://pc.az-ins.com/test/game/";

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct PendingUpdateFile {
    pub rel_path: String,
    pub size: u64,
    pub status: String, // "new" | "modified"
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct UpdateStatus {
    pub phase: String, // idle | checking | ready | downloading | done | error | cancelled
    pub percent: f32,
    pub status_text: String,
    pub total_files: usize,
    pub checked_files: usize,
    pub skipped_files: usize,
    pub changed_files: usize,
    pub downloaded_files: usize,
    pub total_bytes: u64,
    pub downloaded_bytes: u64,
    pub saved_bytes: u64,
    pub current_file: String,
    pub pending_files: Vec<PendingUpdateFile>,
    pub error: Option<String>,
}

impl Default for UpdateStatus {
    fn default() -> Self {
        Self {
            phase: "idle".to_string(),
            percent: 100.0,
            status_text: "Готово к запуску игры".to_string(),
            total_files: 0,
            checked_files: 0,
            skipped_files: 0,
            changed_files: 0,
            downloaded_files: 0,
            total_bytes: 0,
            downloaded_bytes: 0,
            saved_bytes: 0,
            current_file: String::new(),
            pending_files: Vec::new(),
            error: None,
        }
    }
}

struct PendingPlan {
    game_dir: PathBuf,
    base_url: &'static str,
    files: Vec<ManifestFile>,
    skipped_files: usize,
    saved_bytes: u64,
}

pub struct UpdaterHandle {
    pub status: Arc<Mutex<UpdateStatus>>,
    pub cancel_flag: Arc<AtomicBool>,
    pub running: Arc<AtomicBool>,
    pending_plan: Arc<Mutex<Option<PendingPlan>>>,
}

impl UpdaterHandle {
    pub fn new() -> Self {
        Self {
            status: Arc::new(Mutex::new(UpdateStatus::default())),
            cancel_flag: Arc::new(AtomicBool::new(false)),
            running: Arc::new(AtomicBool::new(false)),
            pending_plan: Arc::new(Mutex::new(None)),
        }
    }

    pub fn snapshot(&self) -> UpdateStatus {
        self.status.lock().unwrap().clone()
    }

    pub fn cancel(&self) {
        self.cancel_flag.store(true, Ordering::SeqCst);
        *self.pending_plan.lock().unwrap() = None;
        let mut st = self.status.lock().unwrap();
        if st.phase == "ready" {
            st.phase = "cancelled".to_string();
            st.status_text = "Обновление отменено".to_string();
            st.pending_files.clear();
        }
    }

    pub fn start_check(&self, game_path: String, test_branch: bool) -> Result<(), String> {
        if self.running.swap(true, Ordering::SeqCst) {
            return Err("Проверка или обновление уже выполняется".to_string());
        }
        self.cancel_flag.store(false, Ordering::SeqCst);
        *self.pending_plan.lock().unwrap() = None;

        let status = Arc::clone(&self.status);
        let cancel = Arc::clone(&self.cancel_flag);
        let running = Arc::clone(&self.running);
        let plan_ref = Arc::clone(&self.pending_plan);

        std::thread::spawn(move || {
            let res = run_check_phase(&game_path, test_branch, &status, &cancel, &plan_ref);
            if let Err(err) = res {
                let mut st = status.lock().unwrap();
                if cancel.load(Ordering::SeqCst) {
                    st.phase = "cancelled".to_string();
                    st.status_text = "Проверка отменена".to_string();
                    st.error = None;
                } else {
                    st.phase = "error".to_string();
                    st.status_text = format!("Ошибка проверки: {}", err);
                    st.error = Some(err);
                }
            }
            running.store(false, Ordering::SeqCst);
        });

        Ok(())
    }

    pub fn start_apply(&self, selected_paths: Option<Vec<String>>) -> Result<(), String> {
        if self.running.swap(true, Ordering::SeqCst) {
            return Err("Обновление уже выполняется".to_string());
        }
        let plan = self.pending_plan.lock().unwrap().take();
        let Some(plan) = plan else {
            self.running.store(false, Ordering::SeqCst);
            return Err("Нет подготовленного списка файлов. Сначала проверьте обновления.".to_string());
        };

        self.cancel_flag.store(false, Ordering::SeqCst);
        let status = Arc::clone(&self.status);
        let cancel = Arc::clone(&self.cancel_flag);
        let running = Arc::clone(&self.running);

        std::thread::spawn(move || {
            let res = run_download_phase(plan, selected_paths, &status, &cancel);
            if let Err(err) = res {
                let mut st = status.lock().unwrap();
                if cancel.load(Ordering::SeqCst) {
                    st.phase = "cancelled".to_string();
                    st.status_text = "Обновление отменено".to_string();
                    st.error = None;
                } else {
                    st.phase = "error".to_string();
                    st.status_text = format!("Ошибка обновления: {}", err);
                    st.error = Some(err);
                }
            }
            running.store(false, Ordering::SeqCst);
        });

        Ok(())
    }
}

#[derive(Clone, Debug)]
struct ManifestFile {
    rel_path: String,
    size: u64,
    hash: String,
    only_if_missing: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
struct HashCacheEntry {
    size: u64,
    mtime: u64,
    md5: String,
}

fn load_hash_cache(game_dir: &Path) -> HashMap<String, HashCacheEntry> {
    let p = game_dir.join(".arizona_updater_cache.json");
    fs::read_to_string(p)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save_hash_cache(game_dir: &Path, cache: &HashMap<String, HashCacheEntry>) {
    let p = game_dir.join(".arizona_updater_cache.json");
    if let Ok(json) = serde_json::to_vec(cache) {
        let _ = fs::write(p, json);
    }
}

fn file_mtime_secs(path: &Path) -> u64 {
    fs::metadata(path)
        .ok()
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn flatten_manifest(node: &serde_json::Value, prefix: &str, out: &mut Vec<ManifestFile>) {
    let Some(arr) = node.get("data").and_then(|v| v.as_array()) else {
        return;
    };
    for item in arr {
        let kind = item.get("type").and_then(|v| v.as_str()).unwrap_or("");
        let name = item.get("name").and_then(|v| v.as_str()).unwrap_or("");
        if name.is_empty() {
            continue;
        }
        let rel = if prefix.is_empty() {
            name.to_string()
        } else {
            format!("{}/{}", prefix, name)
        };
        if kind == "dir" {
            flatten_manifest(item, &rel, out);
        } else if kind == "file" || kind == "check" || kind == "res" {
            let size = item.get("size").and_then(|v| v.as_u64()).unwrap_or(0);
            let hash = item
                .get("hash")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if !hash.is_empty() {
                out.push(ManifestFile {
                    rel_path: rel,
                    size,
                    hash,
                    only_if_missing: kind == "res",
                });
            }
        }
    }
}

fn encode_url_path(rel_path: &str) -> String {
    let mut out = String::with_capacity(rel_path.len() + 16);
    for b in rel_path.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'/' => {
                out.push(b as char);
            }
            _ => {
                out.push_str(&format!("%{:02X}", b));
            }
        }
    }
    out
}

fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    let b = bytes as f64;
    if b >= GB {
        format!("{:.2} ГБ", b / GB)
    } else if b >= MB {
        format!("{:.1} МБ", b / MB)
    } else if b >= KB {
        format!("{:.0} КБ", b / KB)
    } else {
        format!("{} Б", bytes)
    }
}

fn build_http_client() -> Result<Client, String> {
    Client::builder()
        .user_agent("Arizona PC/0.0.144")
        .connect_timeout(Duration::from_secs(15))
        .pool_max_idle_per_host(16)
        .pool_idle_timeout(Duration::from_secs(60))
        .tcp_nodelay(true)
        .tcp_keepalive(Duration::from_secs(20))
        .build()
        .map_err(|e| format!("Не удалось создать HTTP-клиент: {}", e))
}

fn sleep_with_cancel(secs: u64, cancel: &Arc<AtomicBool>) -> bool {
    let steps = secs * 5;
    for _ in 0..steps {
        if cancel.load(Ordering::SeqCst) {
            return false;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    !cancel.load(Ordering::SeqCst)
}

fn fetch_manifest(test_branch: bool) -> Result<(Vec<ManifestFile>, &'static str), String> {
    let client = build_http_client()?;
    let candidates: &[(&str, &str)] = if test_branch {
        &[
            (MANIFEST_TEST_URL, BASE_TEST_URL),
            (MANIFEST_RELEASE_URL, BASE_RELEASE_URL),
        ]
    } else {
        &[(MANIFEST_RELEASE_URL, BASE_RELEASE_URL)]
    };

    for (manifest_url, base_url) in candidates {
        let resp = client
            .get(*manifest_url)
            .timeout(Duration::from_secs(20))
            .send();
        if let Ok(r) = resp {
            if r.status().is_success() {
                if let Ok(bytes) = r.bytes() {
                    if let Ok(json) = serde_json::from_slice::<serde_json::Value>(&bytes) {
                        let mut files = Vec::new();
                        flatten_manifest(&json, "", &mut files);
                        if !files.is_empty() {
                            return Ok((files, base_url));
                        }
                    }
                }
            }
        }
    }

    Err("Не удалось загрузить манифест обновлений Arizona Games".to_string())
}

fn format_speed(bytes_per_sec: f64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    if bytes_per_sec >= MB {
        format!("{:.2} МБ/с", bytes_per_sec / MB)
    } else if bytes_per_sec >= KB {
        format!("{:.0} КБ/с", bytes_per_sec / KB)
    } else {
        format!("{:.0} Б/с", bytes_per_sec)
    }
}

fn supports_byte_ranges(client: &Client, url: &str) -> bool {
    if let Ok(resp) = client.head(url).timeout(Duration::from_secs(10)).send() {
        if let Some(val) = resp.headers().get(ACCEPT_RANGES) {
            if let Ok(s) = val.to_str() {
                if s.eq_ignore_ascii_case("bytes") {
                    return true;
                }
            }
        }
    }
    false
}

fn download_file_single(
    client: &Client,
    url: &str,
    part_path: &Path,
    range_supported: bool,
    cancel: &Arc<AtomicBool>,
    dl_bytes: &Arc<AtomicU64>,
    attempt_bytes: &Arc<AtomicU64>,
) -> Result<(), String> {
    if let Some(parent) = part_path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }

    let mut existing = if range_supported {
        fs::metadata(part_path).map(|m| m.len()).unwrap_or(0)
    } else {
        0
    };

    let mut req = client.get(url);
    if existing > 0 {
        req = req.header(RANGE, format!("bytes={}-", existing));
    }

    let mut resp = req.send().map_err(|e| format!("HTTP ошибка: {}", e))?;

    let mut file = if existing > 0 && resp.status() == StatusCode::PARTIAL_CONTENT {
        OpenOptions::new()
            .append(true)
            .open(part_path)
            .map_err(|e| e.to_string())?
    } else {
        if !resp.status().is_success() {
            return Err(format!("HTTP ошибка загрузки (код {})", resp.status()));
        }
        if existing > 0 {
            let prev = attempt_bytes.swap(0, Ordering::Relaxed);
            dl_bytes.fetch_sub(prev, Ordering::Relaxed);
            existing = 0;
        }
        File::create(part_path).map_err(|e| e.to_string())?
    };

    let _ = existing;
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        if cancel.load(Ordering::SeqCst) {
            return Err("cancelled".to_string());
        }
        let n = resp.read(&mut buf).map_err(|e| format!("Ошибка чтения: {}", e))?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        dl_bytes.fetch_add(n as u64, Ordering::Relaxed);
        attempt_bytes.fetch_add(n as u64, Ordering::Relaxed);
    }
    file.flush().map_err(|e| e.to_string())?;
    Ok(())
}

fn download_file_multipart(
    client: &Client,
    url: &str,
    part_path: &Path,
    total_size: u64,
    parts: usize,
    cancel: &Arc<AtomicBool>,
    dl_bytes: &Arc<AtomicU64>,
    attempt_bytes: &Arc<AtomicU64>,
) -> Result<(), String> {
    if let Some(parent) = part_path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }

    {
        let f = File::create(part_path).map_err(|e| e.to_string())?;
        f.set_len(total_size).map_err(|e| e.to_string())?;
    }

    let chunk_size = (total_size + parts as u64 - 1) / parts as u64;
    let first_err: Mutex<Option<String>> = Mutex::new(None);

    std::thread::scope(|s| {
        for i in 0..parts {
            let start = i as u64 * chunk_size;
            if start >= total_size {
                break;
            }
            let end = ((i as u64 + 1) * chunk_size - 1).min(total_size - 1);
            let client = client.clone();
            let err_ref = &first_err;

            s.spawn(move || {
                let mut range_ok = false;
                let mut last_e = String::new();
                let expected = end - start + 1;
                let mut written = 0u64;
                let backoffs = [1u64, 2, 4, 6, 8, 10];

                for retry_idx in 0..backoffs.len() {
                    if cancel.load(Ordering::SeqCst) || err_ref.lock().unwrap().is_some() {
                        return;
                    }
                    if retry_idx > 0 {
                        if !sleep_with_cancel(backoffs[retry_idx - 1], cancel) {
                            return;
                        }
                    }
                    let cur_start = start + written;
                    if cur_start > end {
                        range_ok = true;
                        break;
                    }
                    let range_hdr = format!("bytes={}-{}", cur_start, end);
                    let resp_res = client.get(url).header(RANGE, range_hdr).send();
                    match resp_res {
                        Ok(mut resp) if resp.status() == StatusCode::PARTIAL_CONTENT => {
                            let file_res = OpenOptions::new().write(true).open(part_path);
                            let mut file = match file_res {
                                Ok(f) => f,
                                Err(e) => {
                                    last_e = e.to_string();
                                    continue;
                                }
                            };
                            if let Err(e) = file.seek(SeekFrom::Start(cur_start)) {
                                last_e = e.to_string();
                                continue;
                            }
                            let mut buf = vec![0u8; 64 * 1024];
                            let mut read_err = None;
                            loop {
                                if cancel.load(Ordering::SeqCst) || err_ref.lock().unwrap().is_some() {
                                    return;
                                }
                                match resp.read(&mut buf) {
                                    Ok(0) => break,
                                    Ok(n) => {
                                        if let Err(e) = file.write_all(&buf[..n]) {
                                            read_err = Some(e.to_string());
                                            break;
                                        }
                                        written += n as u64;
                                        dl_bytes.fetch_add(n as u64, Ordering::Relaxed);
                                        attempt_bytes.fetch_add(n as u64, Ordering::Relaxed);
                                    }
                                    Err(e) => {
                                        read_err = Some(format!("Ошибка чтения чанка: {}", e));
                                        break;
                                    }
                                }
                            }
                            if let Some(e) = read_err {
                                last_e = e;
                            } else if written == expected {
                                range_ok = true;
                                break;
                            } else {
                                last_e = format!("Неполный чанк ({} из {})", written, expected);
                            }
                        }
                        Ok(resp) => {
                            last_e = format!("Сервер вернул {} вместо 206", resp.status());
                        }
                        Err(e) => {
                            last_e = format!("HTTP ошибка чанка: {}", e);
                        }
                    }
                }
                if !range_ok {
                    let mut guard = err_ref.lock().unwrap();
                    if guard.is_none() {
                        *guard = Some(last_e);
                    }
                }
            });
        }
    });

    if cancel.load(Ordering::SeqCst) {
        return Err("cancelled".to_string());
    }
    if let Some(e) = first_err.into_inner().unwrap() {
        return Err(e);
    }
    Ok(())
}

fn download_file_fast(
    client: &Client,
    url: &str,
    part_path: &Path,
    expected_size: u64,
    range_supported: bool,
    cancel: &Arc<AtomicBool>,
    dl_bytes: &Arc<AtomicU64>,
    attempt_bytes: &Arc<AtomicU64>,
) -> Result<(), String> {
    const MULTIPART_THRESHOLD: u64 = 4 * 1024 * 1024; // 4 MB
    if range_supported && expected_size >= MULTIPART_THRESHOLD {
        let parts = if expected_size >= 32 * 1024 * 1024 { 8 } else { 4 };
        if download_file_multipart(
            client,
            url,
            part_path,
            expected_size,
            parts,
            cancel,
            dl_bytes,
            attempt_bytes,
        )
        .is_ok()
        {
            return Ok(());
        }
        // Rollback partial bytes before falling back to single-stream
        let prev = attempt_bytes.swap(0, Ordering::Relaxed);
        dl_bytes.fetch_sub(prev, Ordering::Relaxed);
        let _ = fs::remove_file(part_path);
    }

    download_file_single(
        client,
        url,
        part_path,
        range_supported,
        cancel,
        dl_bytes,
        attempt_bytes,
    )
}

fn run_check_phase(
    game_path: &str,
    test_branch: bool,
    status: &Arc<Mutex<UpdateStatus>>,
    cancel: &Arc<AtomicBool>,
    plan_ref: &Arc<Mutex<Option<PendingPlan>>>,
) -> Result<(), String> {
    let game_dir = PathBuf::from(game_path);
    if !game_dir.exists() {
        fs::create_dir_all(&game_dir)
            .map_err(|e| format!("Не удалось создать папку игры: {}", e))?;
    }

    {
        let mut st = status.lock().unwrap();
        *st = UpdateStatus {
            phase: "checking".to_string(),
            percent: 0.0,
            status_text: "Получение списка файлов обновления...".to_string(),
            ..Default::default()
        };
    }

    let (manifest_files, base_url) = fetch_manifest(test_branch)?;
    let total_files = manifest_files.len();

    {
        let mut st = status.lock().unwrap();
        st.total_files = total_files;
        st.status_text = format!("Проверка файлов (0 / {})...", total_files);
    }

    let mut cache = load_hash_cache(&game_dir);
    let mut to_download: Vec<ManifestFile> = Vec::new();
    let mut pending_ui: Vec<PendingUpdateFile> = Vec::new();
    let mut skipped_files = 0usize;
    let mut saved_bytes = 0u64;
    let mut total_download_bytes = 0u64;

    for (idx, mf) in manifest_files.iter().enumerate() {
        if cancel.load(Ordering::SeqCst) {
            return Err("cancelled".to_string());
        }

        let local_path = game_dir.join(mf.rel_path.replace('/', "\\"));
        let mut is_up_to_date = false;
        let local_exists = local_path.is_file();

        if let Ok(meta) = fs::metadata(&local_path) {
            if meta.is_file() {
                if mf.only_if_missing {
                    is_up_to_date = true;
                } else if meta.len() == mf.size {
                    let mtime = file_mtime_secs(&local_path);
                    if let Some(entry) = cache.get(&mf.rel_path) {
                        if entry.size == mf.size && entry.mtime == mtime && entry.md5 == mf.hash {
                            is_up_to_date = true;
                        }
                    }
                    if !is_up_to_date {
                        if let Ok(local_md5) = compute_file_md5(&local_path) {
                            cache.insert(
                                mf.rel_path.clone(),
                                HashCacheEntry {
                                    size: mf.size,
                                    mtime,
                                    md5: local_md5.clone(),
                                },
                            );
                            if local_md5 == mf.hash {
                                is_up_to_date = true;
                            }
                        }
                    }
                }
            }
        }

        if is_up_to_date {
            skipped_files += 1;
            saved_bytes += mf.size;
        } else {
            total_download_bytes += mf.size;
            pending_ui.push(PendingUpdateFile {
                rel_path: mf.rel_path.clone(),
                size: mf.size,
                status: if local_exists {
                    "modified".to_string()
                } else {
                    "new".to_string()
                },
            });
            to_download.push(mf.clone());
        }

        if idx % 15 == 0 || idx + 1 == total_files {
            let pct = ((idx + 1) as f32 / total_files.max(1) as f32) * 100.0;
            let mut st = status.lock().unwrap();
            st.checked_files = idx + 1;
            st.skipped_files = skipped_files;
            st.saved_bytes = saved_bytes;
            st.changed_files = to_download.len();
            st.total_bytes = total_download_bytes;
            st.current_file = mf.rel_path.clone();
            st.percent = pct;
            st.status_text = format!(
                "Проверка файлов: {}/{} (без изменений: {}, сэкономлено {})",
                idx + 1,
                total_files,
                skipped_files,
                format_bytes(saved_bytes)
            );
        }
    }

    save_hash_cache(&game_dir, &cache);

    if to_download.is_empty() {
        let mut st = status.lock().unwrap();
        st.phase = "done".to_string();
        st.percent = 100.0;
        st.current_file.clear();
        st.pending_files.clear();
        st.status_text = format!(
            "Игра актуальна! Пропущено {} неизменённых файлов ({})",
            skipped_files,
            format_bytes(saved_bytes)
        );
        return Ok(());
    }

    *plan_ref.lock().unwrap() = Some(PendingPlan {
        game_dir,
        base_url,
        files: to_download,
        skipped_files,
        saved_bytes,
    });

    let mut st = status.lock().unwrap();
    st.phase = "ready".to_string();
    st.percent = 100.0;
    st.current_file.clear();
    st.pending_files = pending_ui;
    st.status_text = format!(
        "Найдено {} изменённых файлов ({}). Выберите файлы для обновления",
        st.changed_files,
        format_bytes(total_download_bytes)
    );
    Ok(())
}

fn run_download_phase(
    plan: PendingPlan,
    selected_paths: Option<Vec<String>>,
    status: &Arc<Mutex<UpdateStatus>>,
    cancel: &Arc<AtomicBool>,
) -> Result<(), String> {
    let PendingPlan {
        game_dir,
        base_url,
        files,
        skipped_files,
        saved_bytes,
    } = plan;

    let selected_set: Option<std::collections::HashSet<String>> =
        selected_paths.map(|v| v.into_iter().collect());

    let mut to_download = Vec::new();
    let mut user_skipped = 0usize;
    let mut total_download_bytes = 0u64;

    for mf in files {
        let keep = match &selected_set {
            Some(set) => set.contains(&mf.rel_path),
            None => true,
        };
        if keep {
            total_download_bytes += mf.size;
            to_download.push(mf);
        } else {
            user_skipped += 1;
        }
    }

    if to_download.is_empty() {
        let mut st = status.lock().unwrap();
        st.phase = "done".to_string();
        st.percent = 100.0;
        st.pending_files.clear();
        st.status_text = format!("Обновление пропущено (отклонено {} файлов)", user_skipped);
        return Ok(());
    }

    let total_changed = to_download.len();
    {
        let mut st = status.lock().unwrap();
        st.phase = "downloading".to_string();
        st.percent = 0.0;
        st.changed_files = total_changed;
        st.downloaded_files = 0;
        st.downloaded_bytes = 0;
        st.total_bytes = total_download_bytes;
        st.pending_files.clear();
        st.status_text = format!(
            "Скачивание выбранных файлов: 0/{} (0 / {})",
            total_changed,
            format_bytes(total_download_bytes)
        );
    }

    let client = build_http_client()?;
    let range_supported = to_download
        .iter()
        .find(|mf| mf.size >= 4 * 1024 * 1024)
        .map(|mf| {
            let probe_url = format!("{}{}", base_url, encode_url_path(&mf.rel_path));
            supports_byte_ranges(&client, &probe_url)
        })
        .unwrap_or(false);

    let cache = load_hash_cache(&game_dir);
    let queue = Arc::new(Mutex::new(VecDeque::from(to_download)));
    let cache_shared = Arc::new(Mutex::new(cache));
    let downloaded_files = Arc::new(AtomicUsize::new(0));
    let downloaded_bytes = Arc::new(AtomicU64::new(0));
    let first_error: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));
    let progress_done = Arc::new(AtomicBool::new(false));

    // Real-time progress & speed reporter thread
    let reporter_handle = {
        let st_ref = Arc::clone(status);
        let dl_files = Arc::clone(&downloaded_files);
        let dl_bytes = Arc::clone(&downloaded_bytes);
        let done_flag = Arc::clone(&progress_done);
        let cancel_ref = Arc::clone(cancel);
        std::thread::spawn(move || {
            let mut last_time = Instant::now();
            let mut last_bytes = 0u64;
            let mut smooth_speed = 0.0f64;

            while !done_flag.load(Ordering::Relaxed) && !cancel_ref.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_millis(200));
                if done_flag.load(Ordering::Relaxed) || cancel_ref.load(Ordering::Relaxed) {
                    break;
                }
                let now = Instant::now();
                let dt = now.duration_since(last_time).as_secs_f64();
                let cur_bytes = dl_bytes.load(Ordering::Relaxed);
                let cur_files = dl_files.load(Ordering::Relaxed);

                if dt >= 0.15 {
                    let delta = cur_bytes.saturating_sub(last_bytes) as f64;
                    let inst_speed = delta / dt;
                    smooth_speed = if smooth_speed == 0.0 {
                        inst_speed
                    } else {
                        smooth_speed * 0.6 + inst_speed * 0.4
                    };
                    last_time = now;
                    last_bytes = cur_bytes;
                }

                let pct = if total_download_bytes > 0 {
                    (cur_bytes as f64 / total_download_bytes as f64 * 100.0).min(100.0) as f32
                } else {
                    (cur_files as f32 / total_changed.max(1) as f32 * 100.0).min(100.0)
                };

                let mut st = st_ref.lock().unwrap();
                if st.phase != "downloading" {
                    break;
                }
                st.downloaded_files = cur_files;
                st.downloaded_bytes = cur_bytes;
                st.percent = pct;
                let cur_file = st.current_file.clone();
                st.status_text = format!(
                    "Обновление: {}/{} ({} / {}, {}) — {}",
                    cur_files,
                    total_changed,
                    format_bytes(cur_bytes),
                    format_bytes(total_download_bytes),
                    format_speed(smooth_speed),
                    cur_file
                );
            }
        })
    };

    let workers = 8usize.min(total_changed.max(1));
    let mut handles = Vec::with_capacity(workers);

    for _ in 0..workers {
        let client_w = client.clone();
        let q = Arc::clone(&queue);
        let st_ref = Arc::clone(status);
        let cancel_ref = Arc::clone(cancel);
        let cache_ref = Arc::clone(&cache_shared);
        let dl_files = Arc::clone(&downloaded_files);
        let dl_bytes = Arc::clone(&downloaded_bytes);
        let err_ref = Arc::clone(&first_error);
        let gdir = game_dir.clone();
        let burl = base_url;

        handles.push(std::thread::spawn(move || loop {
            if cancel_ref.load(Ordering::SeqCst) || err_ref.lock().unwrap().is_some() {
                break;
            }
            let next = q.lock().unwrap().pop_front();
            let Some(mf) = next else {
                break;
            };

            {
                let mut st = st_ref.lock().unwrap();
                st.current_file = mf.rel_path.clone();
            }

            let target_path = gdir.join(mf.rel_path.replace('/', "\\"));
            let part_path = PathBuf::from(format!("{}.azpart", target_path.to_string_lossy()));
            let url = format!("{}{}", burl, encode_url_path(&mf.rel_path));

            let mut ok = false;
            let mut last_err = String::new();
            let attempt_bytes = Arc::new(AtomicU64::new(0));
            let retry_delays = [0u64, 2, 4, 6, 8, 10];
            for (attempt, &delay_secs) in retry_delays.iter().enumerate() {
                if cancel_ref.load(Ordering::SeqCst) {
                    return;
                }
                if delay_secs > 0 && !sleep_with_cancel(delay_secs, &cancel_ref) {
                    return;
                }
                if attempt == 0 {
                    let _ = fs::remove_file(&part_path);
                }
                let use_range = range_supported && attempt == 0;
                match download_file_fast(
                    &client_w,
                    &url,
                    &part_path,
                    mf.size,
                    use_range,
                    &cancel_ref,
                    &dl_bytes,
                    &attempt_bytes,
                ) {
                    Ok(()) => {
                        let md5_ok = compute_file_md5(&part_path)
                            .map(|h| h == mf.hash)
                            .unwrap_or(false);
                        if md5_ok {
                            if target_path.exists() {
                                let _ = fs::remove_file(&target_path);
                            }
                            if let Err(e) = fs::rename(&part_path, &target_path) {
                                last_err = format!("Ошибка замены {}: {}", mf.rel_path, e);
                            } else {
                                let mtime = file_mtime_secs(&target_path);
                                cache_ref.lock().unwrap().insert(
                                    mf.rel_path.clone(),
                                    HashCacheEntry {
                                        size: mf.size,
                                        mtime,
                                        md5: mf.hash.clone(),
                                    },
                                );
                                ok = true;
                                break;
                            }
                        } else {
                            last_err = format!("Не совпал MD5 файла {}", mf.rel_path);
                            let _ = fs::remove_file(&part_path);
                            let added = attempt_bytes.swap(0, Ordering::Relaxed);
                            dl_bytes.fetch_sub(added, Ordering::Relaxed);
                        }
                    }
                    Err(e) => {
                        last_err = format!("{}: {}", mf.rel_path, e);
                    }
                }
            }

            if !ok {
                let mut eguard = err_ref.lock().unwrap();
                if eguard.is_none() {
                    *eguard = Some(last_err);
                }
                break;
            }

            dl_files.fetch_add(1, Ordering::SeqCst);
        }));
    }

    for h in handles {
        let _ = h.join();
    }
    progress_done.store(true, Ordering::Relaxed);
    let _ = reporter_handle.join();

    let final_cache = cache_shared.lock().unwrap().clone();
    save_hash_cache(&game_dir, &final_cache);

    if cancel.load(Ordering::SeqCst) {
        return Err("cancelled".to_string());
    }
    if let Some(err) = first_error.lock().unwrap().take() {
        return Err(err);
    }

    let mut st = status.lock().unwrap();
    st.phase = "done".to_string();
    st.percent = 100.0;
    st.current_file.clear();
    st.status_text = format!(
        "Обновлено {} файлов ({}). Пропущено {} неизменённых ({})",
        total_changed,
        format_bytes(total_download_bytes),
        skipped_files,
        format_bytes(saved_bytes)
    );
    Ok(())
}

// --- Pure-Rust streaming MD5 (zero external dependencies) ---

struct Md5Hasher {
    state: [u32; 4],
    count: u64,
    buf: [u8; 64],
    buf_len: usize,
}

impl Md5Hasher {
    fn new() -> Self {
        Self {
            state: [0x67452301, 0xefcdab89, 0x98badcfe, 0x10325476],
            count: 0,
            buf: [0u8; 64],
            buf_len: 0,
        }
    }

    fn update(&mut self, mut input: &[u8]) {
        self.count += input.len() as u64;
        if self.buf_len > 0 {
            let need = 64 - self.buf_len;
            if input.len() < need {
                self.buf[self.buf_len..self.buf_len + input.len()].copy_from_slice(input);
                self.buf_len += input.len();
                return;
            }
            self.buf[self.buf_len..64].copy_from_slice(&input[..need]);
            let block = self.buf;
            self.transform(&block);
            self.buf_len = 0;
            input = &input[need..];
        }
        while input.len() >= 64 {
            let mut block = [0u8; 64];
            block.copy_from_slice(&input[..64]);
            self.transform(&block);
            input = &input[64..];
        }
        if !input.is_empty() {
            self.buf[..input.len()].copy_from_slice(input);
            self.buf_len = input.len();
        }
    }

    fn finalize(mut self) -> String {
        let bit_len = self.count.wrapping_mul(8);
        self.update(&[0x80]);
        let pad_len = if self.buf_len <= 56 {
            56 - self.buf_len
        } else {
            120 - self.buf_len
        };
        let zeros = [0u8; 64];
        if pad_len <= 64 {
            self.update(&zeros[..pad_len]);
        } else {
            self.update(&zeros[..64]);
            self.update(&zeros[..pad_len - 64]);
        }
        self.update(&bit_len.to_le_bytes());

        let mut hex = String::with_capacity(32);
        for word in self.state {
            for b in word.to_le_bytes() {
                hex.push_str(&format!("{:02x}", b));
            }
        }
        hex
    }

    fn transform(&mut self, block: &[u8; 64]) {
        const S: [u32; 64] = [
            7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 5, 9, 14, 20, 5, 9, 14, 20,
            5, 9, 14, 20, 5, 9, 14, 20, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23,
            6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
        ];
        const K: [u32; 64] = [
            0xd76aa478, 0xe8c7b756, 0x242070db, 0xc1bdceee, 0xf57c0faf, 0x4787c62a, 0xa8304613,
            0xfd469501, 0x698098d8, 0x8b44f7af, 0xffff5bb1, 0x895cd7be, 0x6b901122, 0xfd987193,
            0xa679438e, 0x49b40821, 0xf61e2562, 0xc040b340, 0x265e5a51, 0xe9b6c7aa, 0xd62f105d,
            0x02441453, 0xd8a1e681, 0xe7d3fbc8, 0x21e1cde6, 0xc33707d6, 0xf4d50d87, 0x455a14ed,
            0xa9e3e905, 0xfcefa3f8, 0x676f02d9, 0x8d2a4c8a, 0xfffa3942, 0x8771f681, 0x6d9d6122,
            0xfde5380c, 0xa4beea44, 0x4bdecfa9, 0xf6bb4b60, 0xbebfbc70, 0x289b7ec6, 0xeaa127fa,
            0xd4ef3085, 0x04881d05, 0xd9d4d039, 0xe6db99e5, 0x1fa27cf8, 0xc4ac5665, 0xf4292244,
            0x432aff97, 0xab9423a7, 0xfc93a039, 0x655b59c3, 0x8f0ccc92, 0xffeff47d, 0x85845dd1,
            0x6fa87e4f, 0xfe2ce6e0, 0xa3014314, 0x4e0811a1, 0xf7537e82, 0xbd3af235, 0x2ad7d2bb,
            0xeb86d391,
        ];

        let mut m = [0u32; 16];
        for i in 0..16 {
            m[i] = u32::from_le_bytes([
                block[i * 4],
                block[i * 4 + 1],
                block[i * 4 + 2],
                block[i * 4 + 3],
            ]);
        }

        let [mut a, mut b, mut c, mut d] = self.state;
        for i in 0..64 {
            let (f, g) = match i {
                0..=15 => ((b & c) | ((!b) & d), i),
                16..=31 => ((d & b) | ((!d) & c), (5 * i + 1) % 16),
                32..=47 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | (!d)), (7 * i) % 16),
            };
            let temp = d;
            d = c;
            c = b;
            b = b.wrapping_add(
                a.wrapping_add(f)
                    .wrapping_add(K[i])
                    .wrapping_add(m[g])
                    .rotate_left(S[i]),
            );
            a = temp;
        }

        self.state[0] = self.state[0].wrapping_add(a);
        self.state[1] = self.state[1].wrapping_add(b);
        self.state[2] = self.state[2].wrapping_add(c);
        self.state[3] = self.state[3].wrapping_add(d);
    }
}

fn compute_file_md5(path: &Path) -> Result<String, String> {
    let mut file = File::open(path).map_err(|e| e.to_string())?;
    let mut hasher = Md5Hasher::new();
    let mut buf = vec![0u8; 256 * 1024];
    loop {
        let n = file.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hasher.finalize())
}
