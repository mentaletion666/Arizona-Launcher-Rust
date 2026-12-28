window.appConfig = null;
window.serversList = [];
window.autostartEnabled = false;
let lastThemeSig = '';
let themeVersion = 0;

window.escapeHtml = function (str) {
    return String(str ?? '')
        .replace(/&/g, '&amp;')
        .replace(/</g, '&lt;')
        .replace(/>/g, '&gt;')
        .replace(/"/g, '&quot;')
        .replace(/'/g, '&#39;');
};

window.clampRamMb = function (val) {
    const n = parseInt(val, 10);
    if (!Number.isFinite(n) || n <= 1024) return 1024;
    if (n <= 2048) return 2048;
    if (n <= 3072) return 3072;
    return 4096;
};

window.showToast = function (message, isError = false) {
    const container = document.getElementById('toastContainer');
    if (!container) return;
    const toast = document.createElement('div');
    toast.className = 'toast';
    if (isError) {
        toast.style.borderLeftColor = '#ef4444';
    }
    toast.textContent = message;
    container.appendChild(toast);
    setTimeout(() => {
        toast.style.opacity = '0';
        toast.style.transform = 'translateY(8px)';
        toast.style.transition = '0.2s ease';
        setTimeout(() => toast.remove(), 220);
    }, 3200);
};

window.apiGet = async function (url) {
    const res = await fetch(url);
    if (!res.ok) throw new Error(`HTTP ${res.status}`);
    return res.json();
};

window.apiPost = async function (url, payload = {}) {
    const res = await fetch(url, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify(payload),
    });
    const text = await res.text();
    try {
        return JSON.parse(text);
    } catch {
        return { ok: res.ok, message: text };
    }
};

window.syncTopbarInputs = function () {
    const cfg = window.appConfig;
    if (!cfg) return;

    cfg.memory_mb = window.clampRamMb(cfg.memory_mb);

    const nickEl = document.getElementById('nicknameInput');
    if (nickEl && document.activeElement !== nickEl) {
        nickEl.value = cfg.nickname || '';
    }
};

window.applyThemeVisuals = function (forceRefresh = false) {
    const cfg = window.appConfig || {};
    const sig = JSON.stringify([
        cfg.custom_bg_path || '',
        cfg.custom_char_path || '',
        cfg.custom_logo_path || '',
    ]);
    if (forceRefresh || sig !== lastThemeSig) {
        lastThemeSig = sig;
        themeVersion += 1;
    }

    const q = `?t=${themeVersion}`;
    const winEl = document.querySelector('.arz-window');
    if (winEl) {
        winEl.style.backgroundImage = `linear-gradient(240deg, rgba(8, 9, 13, 0.74) 0%, rgba(8, 9, 13, 0.96) 65%), url('/api/theme/bg${q}')`;
        winEl.classList.toggle('char-disabled', !!cfg.hide_character);
    }

    const charEl = document.querySelector('.arz-character-bg');
    if (charEl) {
        charEl.style.backgroundImage = `url('/api/theme/character${q}')`;
    }

    const headerLogoEl = document.getElementById('headerLogoImg');
    if (headerLogoEl && (forceRefresh || headerLogoEl.dataset.ver !== String(themeVersion))) {
        headerLogoEl.dataset.ver = String(themeVersion);
        headerLogoEl.src = `/api/theme/logo${q}`;
    }

    const logoEl = document.getElementById('homeHeroLogo');
    const titleFallback = document.getElementById('homeTitleFallback');
    const hasCustomLogo = !!(cfg.custom_logo_path && cfg.custom_logo_path.trim().length > 0);
    if (logoEl && titleFallback) {
        if (hasCustomLogo) {
            if (forceRefresh || logoEl.dataset.ver !== String(themeVersion)) {
                logoEl.dataset.ver = String(themeVersion);
                logoEl.src = `/api/theme/logo${q}`;
            }
            logoEl.style.display = '';
            titleFallback.style.display = 'none';
        } else {
            logoEl.style.display = 'none';
            titleFallback.style.display = '';
        }
    }

    const newsSec = document.getElementById('newsSection');
    if (newsSec) {
        newsSec.classList.toggle('hidden', cfg.show_news === false);
    }
};

let NEWS_ITEMS = [
    {
        title: 'Эпицентр Зла',
        imageUrl: 'https://rod-pc.react-group.tech/resource/web/arizona/news/32_newpreviewhalloween.webp',
        url: 'https://arizona-rp.com/posts/epicentr_zla',
    },
    {
        title: 'Мобильный движок AE 2.0',
        imageUrl: 'https://rod-pc.react-group.tech/resource/web/arizona/news/31_preview_ae2.webp',
        url: 'https://arizona-rp.com/posts/mobilnyj_dvizhok_ae_20',
    },
    {
        title: 'Осенний календарь',
        imageUrl: 'https://rod-pc.react-group.tech/resource/web/arizona/news/30_previewarzstrv2.webp',
        url: 'https://arizona-rp.com/posts/osennij_kalendar',
    },
    {
        title: 'Сезон Крафта',
        imageUrl: 'https://rod-pc.react-group.tech/resource/web/arizona/news/29_%C3%90%C2%B2%C3%90%C2%B0%C3%90%C2%B2%C3%90%C2%B0%C3%90%C2%B2%C3%90%C2%B0%C3%90%C2%B2%C3%90%C2%B0%C3%90%C2%B2%C3%91%C2%8B%C3%90%C2%B2%C3%90%C2%B0.webp',
        url: 'https://arizona-rp.com/posts/sezon_krafta',
    },
];
let newsPage = 0;

window.fetchNewsList = async function () {
    try {
        const data = await window.apiGet('/api/news');
        if (Array.isArray(data) && data.length > 0) {
            NEWS_ITEMS = data;
            window.renderNewsCarousel();
        }
    } catch (e) {
        console.warn('fetchNewsList error, using defaults:', e);
    }
};

window.renderNewsCarousel = function () {
    const grid = document.getElementById('newsGrid');
    const dots = document.getElementById('newsDots');
    if (!grid || !dots) return;

    const perPage = 2;
    const totalPages = Math.max(1, Math.ceil(NEWS_ITEMS.length / perPage));
    if (newsPage >= totalPages) newsPage = 0;

    const slice = NEWS_ITEMS.slice(newsPage * perPage, newsPage * perPage + perPage);
    grid.innerHTML = '';
    slice.forEach((item) => {
        const card = document.createElement('button');
        card.type = 'button';
        card.className = 'news-card';
        card.title = item.title;

        const img = document.createElement('img');
        img.className = 'news-card-img';
        img.src = item.imageUrl || item.image;
        img.alt = item.title;
        img.loading = 'lazy';
        img.onerror = function () {
            // fallback if an image fails to load
            img.style.opacity = '0.3';
        };

        const overlay = document.createElement('div');
        overlay.className = 'news-card-overlay';

        const titleEl = document.createElement('span');
        titleEl.className = 'news-card-title';
        titleEl.textContent = item.title;

        overlay.appendChild(titleEl);
        card.appendChild(img);
        card.appendChild(overlay);
        card.addEventListener('click', () => {
            window.apiPost('/api/open', { relative_path: item.url });
        });
        grid.appendChild(card);
    });

    dots.innerHTML = '';
    for (let i = 0; i < totalPages; i++) {
        const dot = document.createElement('button');
        dot.type = 'button';
        dot.className = 'news-dot' + (i === newsPage ? ' active' : '');
        dot.setAttribute('aria-label', `Страница новостей ${i + 1}`);
        dot.addEventListener('click', () => {
            newsPage = i;
            window.renderNewsCarousel();
        });
        dots.appendChild(dot);
    }
};

window.loadConfig = async function () {
    try {
        const data = await window.apiGet('/api/config');
        if (data && data.config) {
            window.appConfig = data.config;
            window.appConfig.memory_mb = window.clampRamMb(window.appConfig.memory_mb);
            window.autostartEnabled = !!data.autostart;

            window.syncTopbarInputs();
            window.applyThemeVisuals();
            if (window.renderSettingsAll) window.renderSettingsAll();
            if (window.updateSelectedServerFooter) window.updateSelectedServerFooter();
            if (window.renderPinnedQuickChips) window.renderPinnedQuickChips();
            if (window.renderServersGrid) window.renderServersGrid();
        }
    } catch (e) {
        console.error('loadConfig error:', e);
        window.showToast('Ошибка загрузки конфигурации', true);
    }
};

window.saveConfig = async function (notify = false) {
    if (!window.appConfig) return;
    window.appConfig.memory_mb = window.clampRamMb(window.appConfig.memory_mb);

    try {
        const res = await window.apiPost('/api/config', window.appConfig);
        if (res && res.ok) {
            if (res.config) {
                window.appConfig = res.config;
                window.appConfig.memory_mb = window.clampRamMb(window.appConfig.memory_mb);
            }
            window.syncTopbarInputs();
            window.applyThemeVisuals();
            if (window.updateSelectedServerFooter) window.updateSelectedServerFooter();
            if (window.renderPinnedQuickChips) window.renderPinnedQuickChips();
            if (notify) {
                window.showToast('Настройки сохранены');
            }
        } else {
            window.showToast(res?.error || 'Не удалось сохранить настройки', true);
        }
    } catch (e) {
        window.showToast('Ошибка сохранения настроек', true);
    }
};

window.createShortcutForServer = async function (kind, serverNumber = null, serverName = null) {
    if (!window.appConfig) return;
    const srvNum = serverNumber ?? window.appConfig.selected_server_number;
    const srv = (window.serversList || []).find((s) => s.number === srvNum);
    const srvName = serverName ?? srv?.name ?? `Server${srvNum}`;

    try {
        const res = await window.apiPost('/api/shortcut', {
            kind,
            server_number: srvNum,
            server_name: srvName,
        });
        if (res && res.ok) {
            window.showToast(res.message || 'Файл создан на Рабочем столе');
        } else {
            window.showToast(res?.message || 'Ошибка создания файла быстрого запуска', true);
        }
    } catch (e) {
        window.showToast('Не удалось создать ярлык/батник', true);
    }
};

window.launchServer = async function (serverNumber = null) {
    const playBtn = document.getElementById('playBtn');
    const statusEl = document.getElementById('footerStatusText');
    if (playBtn) playBtn.disabled = true;
    if (statusEl) statusEl.textContent = 'Запуск gta_sa.exe...';

    try {
        const payload = serverNumber != null ? { server_number: serverNumber } : {};
        const res = await window.apiPost('/api/launch', payload);
        if (res && res.success) {
            if (statusEl) statusEl.textContent = res.message || 'Игра запущена';
            window.showToast(res.message || 'Игра запущена!');
        } else {
            if (statusEl) statusEl.textContent = res?.message || 'Ошибка запуска игры';
            window.showToast(res?.message || 'Ошибка запуска игры', true);
        }
    } catch (e) {
        if (statusEl) statusEl.textContent = 'Ошибка соединения при запуске';
        window.showToast('Ошибка запуска игры', true);
    } finally {
        if (playBtn) playBtn.disabled = false;
    }
};

window.openSettingsDrawer = function () {
    window.closeServerPickerPopup();
    if (window.renderSettingsAll) window.renderSettingsAll();
    document.getElementById('drawerBackdrop')?.classList.add('open');
    document.getElementById('preferencesDrawer')?.classList.add('open');
};

window.closeSettingsDrawer = function () {
    document.getElementById('drawerBackdrop')?.classList.remove('open');
    document.getElementById('preferencesDrawer')?.classList.remove('open');
};

window.openServerPickerPopup = function () {
    const popup = document.getElementById('serverPickerPopup');
    const trigger = document.getElementById('footerServerPicker');
    if (!popup || !trigger) return;
    popup.classList.add('open');
    trigger.classList.add('popup-open');
    if (window.renderFooterServerPicker) window.renderFooterServerPicker();
    setTimeout(() => document.getElementById('pickerSearchInput')?.focus(), 20);
};

window.closeServerPickerPopup = function () {
    document.getElementById('serverPickerPopup')?.classList.remove('open');
    document.getElementById('footerServerPicker')?.classList.remove('popup-open');
};

window.openCustomServerModal = function () {
    window.closeServerPickerPopup();
    const modal = document.getElementById('customServerModal');
    if (!modal) return;
    document.getElementById('csNameInput').value = '';
    document.getElementById('csIpInput').value = '';
    document.getElementById('csPortInput').value = '7777';
    document.getElementById('csNickInput').value = '';
    document.getElementById('csPassInput').value = '';
    modal.classList.add('open');
    setTimeout(() => document.getElementById('csNameInput')?.focus(), 30);
};

window.closeCustomServerModal = function () {
    document.getElementById('customServerModal')?.classList.remove('open');
};

window.openRepairModal = function () {
    document.getElementById('repairModal')?.classList.add('open');
};

window.closeRepairModal = function () {
    document.getElementById('repairModal')?.classList.remove('open');
};

window.switchTab = function (tabName) {
    window.closeServerPickerPopup();

    document.querySelectorAll('.top-nav-item').forEach((btn) => {
        btn.classList.toggle('active', btn.dataset.tab === tabName);
    });
    document.querySelectorAll('.tab-pane').forEach((pane) => {
        pane.classList.toggle('active', pane.id === `tab-${tabName}`);
    });

    const winEl = document.querySelector('.arz-window');
    if (winEl) {
        winEl.classList.toggle('hide-char', tabName !== 'home');
    }

    if (tabName === 'servers' && window.renderServersGrid) {
        window.renderServersGrid();
    } else if (tabName === 'mods' && window.loadMods) {
        window.loadMods();
    } else if (tabName === 'settings' && window.renderSettingsAll) {
        window.renderSettingsAll();
    }
};

function setupAppListeners() {
    // Перетаскивание безрамочного окна за шапку
    const titlebar = document.getElementById('titlebarDragArea');
    if (titlebar) {
        titlebar.addEventListener('mousedown', (e) => {
            if (e.button !== 0) return;
            if (e.target.closest('button, input, select, a, .arz-top-nav, .titlebar-right')) return;
            window.apiPost('/api/window/drag');
        });
    }

    document.getElementById('winMinBtn')?.addEventListener('click', () => window.apiPost('/api/window/minimize'));
    document.getElementById('winMaxBtn')?.addEventListener('click', () => window.apiPost('/api/window/maximize'));
    document.getElementById('winCloseBtn')?.addEventListener('click', () => window.apiPost('/api/window/close'));

    document.getElementById('openGameFolderBtn')?.addEventListener('click', () => {
        window.apiPost('/api/open', { relative_path: '' });
    });

    // Навигация по вкладкам
    document.querySelectorAll('.top-nav-item').forEach((btn) => {
        btn.addEventListener('click', () => window.switchTab(btn.dataset.tab));
    });

    // Выдвижная панель настроек
    document.getElementById('openSettingsDrawerBtn')?.addEventListener('click', window.openSettingsDrawer);
    document.getElementById('homeOpenDrawerBtn')?.addEventListener('click', window.openSettingsDrawer);
    document.getElementById('closeSettingsDrawerBtn')?.addEventListener('click', window.closeSettingsDrawer);
    document.getElementById('drawerBackdrop')?.addEventListener('click', window.closeSettingsDrawer);

    // Социальные ссылки
    document.querySelectorAll('.social-link[data-url]').forEach((btn) => {
        btn.addEventListener('click', () => {
            window.apiPost('/api/open', { relative_path: btn.dataset.url });
        });
    });

    // Ник, память, CDN, пароль на главной
    let nickTimer = null;
    document.getElementById('nicknameInput')?.addEventListener('input', (e) => {
        if (!window.appConfig) return;
        window.appConfig.nickname = e.target.value.trim();
        clearTimeout(nickTimer);
        nickTimer = setTimeout(() => window.saveConfig(false), 350);
    });
    document.getElementById('nicknameInput')?.addEventListener('change', (e) => {
        if (!window.appConfig) return;
        clearTimeout(nickTimer);
        window.appConfig.nickname = e.target.value.trim();
        window.saveConfig(false);
    });

    // Быстрое создание ярлыков
    document.getElementById('createLnkBtn')?.addEventListener('click', () => {
        window.createShortcutForServer('lnk');
    });
    document.getElementById('createBatBtn')?.addEventListener('click', () => {
        window.createShortcutForServer('bat');
    });

    // Выпадающий выбор сервера в футере
    document.getElementById('footerServerPicker')?.addEventListener('click', (e) => {
        e.stopPropagation();
        const popup = document.getElementById('serverPickerPopup');
        if (popup?.classList.contains('open')) {
            window.closeServerPickerPopup();
        } else {
            window.openServerPickerPopup();
        }
    });

    document.getElementById('pickerSearchInput')?.addEventListener('input', () => {
        if (window.renderFooterServerPicker) window.renderFooterServerPicker();
    });
    document.getElementById('pickerAddCustomBtn')?.addEventListener('click', window.openCustomServerModal);
    document.getElementById('pickerAllTabBtn')?.addEventListener('click', () => {
        window.closeServerPickerPopup();
        window.switchTab('servers');
    });

    document.addEventListener('click', (e) => {
        const pickerWrap = document.querySelector('.footer-server-picker-wrap');
        if (pickerWrap && !pickerWrap.contains(e.target)) {
            window.closeServerPickerPopup();
        }
    });

    // Модалка добавления своего сервера
    document.getElementById('addCustomServerBtn')?.addEventListener('click', window.openCustomServerModal);
    document.getElementById('closeCustomModalBtn')?.addEventListener('click', window.closeCustomServerModal);
    document.getElementById('cancelCustomServerBtn')?.addEventListener('click', window.closeCustomServerModal);
    document.getElementById('customServerModal')?.addEventListener('click', (e) => {
        if (e.target.id === 'customServerModal') window.closeCustomServerModal();
    });

    document.getElementById('csIpInput')?.addEventListener('input', (e) => {
        const val = e.target.value.trim();
        const match = val.match(/^(.+):(\d{1,5})$/);
        if (match) {
            const p = parseInt(match[2], 10);
            if (p >= 1 && p <= 65535) {
                document.getElementById('csPortInput').value = String(p);
            }
        }
    });

    document.getElementById('saveCustomServerBtn')?.addEventListener('click', async () => {
        const name = document.getElementById('csNameInput').value.trim();
        let ipRaw = document.getElementById('csIpInput').value.trim();
        let port = parseInt(document.getElementById('csPortInput').value, 10) || 7777;
        const nickname = document.getElementById('csNickInput').value.trim();
        const password = document.getElementById('csPassInput').value;

        const colonMatch = ipRaw.match(/^(.+):(\d{1,5})$/);
        if (colonMatch) {
            ipRaw = colonMatch[1].trim();
            const parsedPort = parseInt(colonMatch[2], 10);
            if (parsedPort >= 1 && parsedPort <= 65535) {
                port = parsedPort;
            }
        }

        if (!name || !ipRaw) {
            window.showToast('Укажите название и IP сервера', true);
            return;
        }

        const btn = document.getElementById('saveCustomServerBtn');
        const oldText = btn.textContent;
        btn.disabled = true;
        btn.textContent = 'Проверка...';

        try {
            const res = await window.apiPost('/api/servers/custom', {
                name,
                ip: ipRaw,
                port,
                nickname: nickname || null,
                password: password || null,
            });
            if (res && res.ok) {
                if (res.servers) window.serversList = res.servers;
                if (res.config) window.appConfig = res.config;
                if (window.appConfig && res.number) {
                    window.appConfig.selected_server_number = res.number;
                    window.appConfig.selected_server_ip = ipRaw;
                    window.appConfig.selected_server_port = port;
                    await window.saveConfig(false);
                }
                const pill = document.getElementById('srvCountPill');
                if (pill) pill.textContent = String((window.serversList || []).length);
                if (window.updateOnlineSummary) window.updateOnlineSummary();
                if (window.updateSelectedServerFooter) window.updateSelectedServerFooter();
                if (window.renderPinnedQuickChips) window.renderPinnedQuickChips();
                if (window.renderServersGrid) window.renderServersGrid();
                if (window.renderFooterServerPicker) window.renderFooterServerPicker();
                window.closeCustomServerModal();
                window.showToast(`Сервер «${name}» добавлен и выбран`);
            } else {
                window.showToast(res?.error || 'Не удалось добавить сервер', true);
            }
        } catch (e) {
            window.showToast('Ошибка добавления сервера', true);
        } finally {
            btn.disabled = false;
            btn.textContent = oldText;
        }
    });

    // Модалка починки игры
    document.getElementById('closeRepairModalBtn')?.addEventListener('click', window.closeRepairModal);
    document.getElementById('repairModal')?.addEventListener('click', (e) => {
        if (e.target.id === 'repairModal') window.closeRepairModal();
    });

    const runRepair = async (deep) => {
        window.closeRepairModal();
        const statusEl = document.getElementById('footerStatusText');
        if (statusEl) statusEl.textContent = deep ? 'Выполняется глубокая починка...' : 'Выполняется обычная починка...';
        try {
            const res = await window.apiPost('/api/repair', { deep });
            if (statusEl) statusEl.textContent = res?.message || 'Готово к запуску игры';
            window.showToast(res?.message || 'Починка завершена', !(res && res.ok));
        } catch {
            if (statusEl) statusEl.textContent = 'Ошибка при починке игры';
            window.showToast('Не удалось выполнить починку', true);
        }
    };
    document.getElementById('repairNormalBtn')?.addEventListener('click', () => runRepair(false));
    document.getElementById('repairDeepBtn')?.addEventListener('click', () => runRepair(true));

    // Инкрементальное обновление игры + единая кнопка ИГРАТЬ / ОБНОВИТЬ (как в оригинальном лаунчере)
    let updatePollTimer = null;
    let updateRunning = false;
    let updatePhase = 'idle';
    let launchAfterUpdate = false;
    let silentCheckMode = false;
    let pendingFilesData = [];
    let selectedFilePaths = new Set();

    const syncPlayButtonUI = () => {
        const playBtn = document.getElementById('playBtn');
        if (!playBtn) return;
        const span = playBtn.querySelector('span') || playBtn;
        if (updatePhase === 'ready') {
            span.textContent = 'ОБНОВИТЬ >';
        } else if (updatePhase === 'checking') {
            span.textContent = 'ПРОВЕРКА...';
        } else if (updatePhase === 'downloading') {
            span.textContent = 'ОТМЕНИТЬ';
        } else {
            span.textContent = 'ИГРАТЬ';
        }
    };

    const startApplyAllAndLaunch = async () => {
        launchAfterUpdate = true;
        const res = await window.apiPost('/api/update/apply', { selected_files: null });
        if (res && res.ok) {
            updateRunning = true;
            updatePhase = 'downloading';
            syncPlayButtonUI();
            if (updatePollTimer) clearInterval(updatePollTimer);
            await pollUpdateStatus();
            updatePollTimer = setInterval(pollUpdateStatus, 350);
        } else {
            launchAfterUpdate = false;
            window.showToast(res?.error || 'Не удалось запустить загрузку', true);
        }
    };

    // Единая кнопка ИГРАТЬ / ОБНОВИТЬ / ОТМЕНИТЬ
    document.getElementById('playBtn')?.addEventListener('click', async () => {
        if (updatePhase === 'ready') {
            await startApplyAllAndLaunch();
            return;
        }
        if (updatePhase === 'checking' || updatePhase === 'downloading') {
            launchAfterUpdate = false;
            await window.apiPost('/api/update/cancel', {});
            return;
        }
        window.launchServer(null);
    });

    const formatBytesJs = (b) => {
        if (b >= 1073741824) return `${(b / 1073741824).toFixed(2)} ГБ`;
        if (b >= 1048576) return `${(b / 1048576).toFixed(1)} МБ`;
        if (b >= 1024) return `${Math.round(b / 1024)} КБ`;
        return `${b} Б`;
    };

    const updateApplyBtnLabel = () => {
        const btn = document.getElementById('applySelectedUpdateBtn');
        if (!btn) return;
        let totalB = 0;
        let count = 0;
        for (const f of pendingFilesData) {
            if (selectedFilePaths.has(f.rel_path)) {
                count += 1;
                totalB += f.size || 0;
            }
        }
        btn.textContent = count > 0
            ? `Скачать выбранные (${count} шт., ${formatBytesJs(totalB)})`
            : 'Пропустить все файлы';
    };

    const renderUpdateFilesList = () => {
        const listEl = document.getElementById('updFilesList');
        if (!listEl) return;
        const q = (document.getElementById('updFileSearch')?.value || '').trim().toLowerCase();
        const filtered = pendingFilesData.filter((f) => !q || f.rel_path.toLowerCase().includes(q));

        listEl.innerHTML = '';
        if (filtered.length === 0) {
            const empty = document.createElement('div');
            empty.className = 'upd-empty';
            empty.textContent = 'Файлы по фильтру не найдены';
            listEl.appendChild(empty);
            return;
        }

        const frag = document.createDocumentFragment();
        for (const f of filtered) {
            const row = document.createElement('label');
            row.className = 'upd-file-row';

            const cb = document.createElement('input');
            cb.type = 'checkbox';
            cb.checked = selectedFilePaths.has(f.rel_path);
            cb.addEventListener('change', () => {
                if (cb.checked) selectedFilePaths.add(f.rel_path);
                else selectedFilePaths.delete(f.rel_path);
                updateApplyBtnLabel();
            });

            const badge = document.createElement('span');
            badge.className = `upd-badge ${f.status === 'new' ? 'upd-badge-new' : 'upd-badge-mod'}`;
            badge.textContent = f.status === 'new' ? 'НОВЫЙ' : 'ИЗМЕНЁН';

            const pathEl = document.createElement('span');
            pathEl.className = 'upd-file-path';
            pathEl.textContent = f.rel_path;

            const sizeEl = document.createElement('span');
            sizeEl.className = 'upd-file-size';
            sizeEl.textContent = formatBytesJs(f.size || 0);

            row.appendChild(cb);
            row.appendChild(badge);
            row.appendChild(pathEl);
            row.appendChild(sizeEl);
            frag.appendChild(row);
        }
        listEl.appendChild(frag);
        updateApplyBtnLabel();
    };

    const openUpdatePreviewModal = (st) => {
        pendingFilesData = st.pending_files || [];
        selectedFilePaths = new Set(pendingFilesData.map((f) => f.rel_path));
        const sumEl = document.getElementById('updSummaryBar');
        if (sumEl) {
            sumEl.textContent = `Изменено/новых: ${pendingFilesData.length} • Пропущено неизменённых: ${st.skipped_files || 0} (сэкономлено ${formatBytesJs(st.saved_bytes || 0)})`;
        }
        const searchEl = document.getElementById('updFileSearch');
        if (searchEl) searchEl.value = '';
        renderUpdateFilesList();
        document.getElementById('updatePreviewModal')?.classList.add('open');
    };

    const closeUpdatePreviewModal = () => {
        document.getElementById('updatePreviewModal')?.classList.remove('open');
    };

    document.getElementById('updFileSearch')?.addEventListener('input', renderUpdateFilesList);
    document.getElementById('updSelectAllBtn')?.addEventListener('click', () => {
        selectedFilePaths = new Set(pendingFilesData.map((f) => f.rel_path));
        renderUpdateFilesList();
    });
    document.getElementById('updDeselectAllBtn')?.addEventListener('click', () => {
        selectedFilePaths.clear();
        renderUpdateFilesList();
    });
    const cancelPreview = async () => {
        closeUpdatePreviewModal();
        await window.apiPost('/api/update/cancel', {});
    };
    document.getElementById('closeUpdatePreviewBtn')?.addEventListener('click', cancelPreview);
    document.getElementById('cancelUpdatePreviewBtn')?.addEventListener('click', cancelPreview);
    document.getElementById('applySelectedUpdateBtn')?.addEventListener('click', async () => {
        closeUpdatePreviewModal();
        const selected = Array.from(selectedFilePaths);
        const res = await window.apiPost('/api/update/apply', { selected_files: selected });
        if (res && res.ok) {
            updateRunning = true;
            if (updatePollTimer) clearInterval(updatePollTimer);
            await pollUpdateStatus();
            updatePollTimer = setInterval(pollUpdateStatus, 350);
        } else {
            window.showToast(res?.error || 'Не удалось запустить загрузку', true);
        }
    });

    const applyUpdateStatusUI = (st) => {
        const pctEl = document.getElementById('footerPercent');
        const fillEl = document.getElementById('footerBarFill');
        const textEl = document.getElementById('footerStatusText');
        const btnEl = document.getElementById('checkUpdateBtn');

        updatePhase = st.phase || 'idle';
        const isReady = updatePhase === 'ready';
        const pct = isReady ? 0 : Math.max(0, Math.min(100, Math.round(st.percent ?? 100)));
        if (pctEl) pctEl.textContent = `${pct}%`;
        if (fillEl) fillEl.style.width = `${pct}%`;
        if (textEl) {
            if (isReady) {
                textEl.textContent = `Требуется обновить (${st.changed_files || 0} файлов, ${formatBytesJs(st.total_bytes || 0)})`;
            } else if (st.status_text) {
                textEl.textContent = st.status_text;
            }
        }

        const active = updatePhase === 'checking' || updatePhase === 'downloading';
        updateRunning = active;
        if (btnEl) {
            btnEl.textContent = active ? '⏹ Отменить обнову' : '⚡ Обновить игру';
        }
        syncPlayButtonUI();
        return active;
    };

    const pollUpdateStatus = async () => {
        try {
            const st = await window.apiGet('/api/update/status');
            const active = applyUpdateStatusUI(st);
            if (!active) {
                clearInterval(updatePollTimer);
                updatePollTimer = null;
                if (st.phase === 'ready') {
                    if (!silentCheckMode) {
                        openUpdatePreviewModal(st);
                    }
                    silentCheckMode = false;
                } else if (st.phase === 'done') {
                    const shouldLaunch = launchAfterUpdate;
                    launchAfterUpdate = false;
                    silentCheckMode = false;
                    if (shouldLaunch) {
                        window.showToast('Обновление завершено! Запускаем игру...');
                        window.launchServer(null);
                    } else if (st.changed_files > 0) {
                        window.showToast(st.status_text || 'Игра обновлена!');
                    }
                } else if (st.phase === 'error') {
                    launchAfterUpdate = false;
                    if (!silentCheckMode) {
                        window.showToast(st.status_text || 'Ошибка обновления', true);
                    }
                    silentCheckMode = false;
                } else if (st.phase === 'cancelled') {
                    launchAfterUpdate = false;
                    silentCheckMode = false;
                    window.showToast('Обновление отменено');
                }
            }
        } catch {
            clearInterval(updatePollTimer);
            updatePollTimer = null;
            updateRunning = false;
            launchAfterUpdate = false;
            silentCheckMode = false;
        }
    };

    const startGameUpdateCheck = async (silent = false) => {
        if (updateRunning) return;
        silentCheckMode = silent;
        try {
            const res = await window.apiPost('/api/update/check', {});
            if (res && res.ok) {
                updateRunning = true;
                updatePhase = 'checking';
                syncPlayButtonUI();
                if (updatePollTimer) clearInterval(updatePollTimer);
                await pollUpdateStatus();
                updatePollTimer = setInterval(pollUpdateStatus, 350);
            } else if (!silent) {
                window.showToast(res?.error || 'Не удалось запустить проверку', true);
            }
        } catch {
            if (!silent) {
                window.showToast('Ошибка проверки обновлений', true);
            }
        }
    };
    window.checkGameUpdateSilent = () => startGameUpdateCheck(true);

    document.getElementById('checkUpdateBtn')?.addEventListener('click', async () => {
        if (updateRunning) {
            launchAfterUpdate = false;
            await window.apiPost('/api/update/cancel', {});
            return;
        }
        await startGameUpdateCheck(false);
    });

    // Самообновление лаунчера с GitHub Releases
    let cachedLauncherUpdate = null;
    const launcherUpdBtn = document.getElementById('launcherSelfUpdateBtn');

    const checkLauncherUpdateSilent = async (showUpToDateToast = false) => {
        try {
            const res = await window.apiGet('/api/launcher/update/check');
            if (res && res.ok && res.info) {
                cachedLauncherUpdate = res.info;
                if (res.info.update_available && launcherUpdBtn) {
                    launcherUpdBtn.textContent = `⬆ Обновить лаунчер v${res.info.latest_version}`;
                    launcherUpdBtn.style.borderColor = '#22c55e';
                    launcherUpdBtn.style.color = '#86efac';
                    window.showToast(`Доступна новая версия лаунчера: v${res.info.latest_version}`);
                } else if (showUpToDateToast) {
                    window.showToast(`У вас последняя версия лаунчера (v${res.info.current_version})`);
                }
                return res.info;
            } else if (showUpToDateToast) {
                window.showToast(res?.error || 'Не удалось проверить обновления лаунчера', true);
            }
        } catch {
            if (showUpToDateToast) {
                window.showToast('Ошибка проверки обновлений лаунчера', true);
            }
        }
        return null;
    };

    launcherUpdBtn?.addEventListener('click', async () => {
        const info = cachedLauncherUpdate?.update_available
            ? cachedLauncherUpdate
            : await checkLauncherUpdateSilent(true);
        if (!info || !info.update_available) return;

        const oldText = launcherUpdBtn.textContent;
        launcherUpdBtn.disabled = true;
        launcherUpdBtn.textContent = '⏳ Скачивание...';
        const statusEl = document.getElementById('footerStatusText');
        if (statusEl) statusEl.textContent = `Скачивание лаунчера v${info.latest_version}...`;

        try {
            const res = await window.apiPost('/api/launcher/update/apply', {
                download_url: info.download_url,
            });
            if (res && res.ok) {
                if (statusEl) statusEl.textContent = res.message || 'Перезапуск лаунчера...';
                window.showToast(res.message || 'Перезапуск лаунчера...');
            } else {
                window.showToast(res?.error || 'Не удалось обновить лаунчер', true);
                launcherUpdBtn.disabled = false;
                launcherUpdBtn.textContent = oldText;
            }
        } catch {
            window.showToast('Ошибка при обновлении лаунчера', true);
            launcherUpdBtn.disabled = false;
            launcherUpdBtn.textContent = oldText;
        }
    });

    window.checkLauncherUpdateSilent = checkLauncherUpdateSilent;

    // Escape закрывает попапы/модалки/панель
    document.addEventListener('keydown', (e) => {
        if (e.key === 'Escape') {
            window.closeServerPickerPopup();
            window.closeCustomServerModal();
            window.closeRepairModal();
            window.closeSettingsDrawer();
        }
    });
}

document.addEventListener('DOMContentLoaded', async () => {
    setupAppListeners();
    if (window.renderNewsCarousel) {
        window.renderNewsCarousel();
    }
    await Promise.all([
        window.loadConfig(),
        window.fetchServersList ? window.fetchServersList() : Promise.resolve(),
        window.fetchNewsList ? window.fetchNewsList() : Promise.resolve(),
    ]);
    if (window.loadMods) {
        window.loadMods();
    }
    if (window.checkLauncherUpdateSilent) {
        window.checkLauncherUpdateSilent(false);
    }
    if (window.checkGameUpdateSilent) {
        window.checkGameUpdateSilent();
    }
    if (window.pingVisibleServers) {
        window.pingVisibleServers(true);
        setInterval(() => window.pingVisibleServers(true), 60000);
    }
});
