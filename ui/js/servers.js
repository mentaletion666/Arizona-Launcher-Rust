let currentServerFilter = 'all';
const serverPingCache = {};

function findServerByNumber(num) {
    return (window.serversList || []).find((s) => s.number === num) || null;
}

window.updateOnlineSummary = function () {
    const badge = document.getElementById('totalOnlineBadge');
    if (!badge) return;
    const total = (window.serversList || []).reduce((acc, s) => acc + (Number(s.online) || 0), 0);
    badge.textContent = total.toLocaleString('ru-RU');
};

window.updateSelectedServerFooter = function () {
    const cfg = window.appConfig;
    const nameEl = document.getElementById('selectedServerName');
    const capEl = document.getElementById('selectedServerOnlineCaption');
    const dotEl = document.querySelector('#footerServerPicker .srv-online-dot');
    if (!cfg || !nameEl || !capEl) return;

    const srv = findServerByNumber(cfg.selected_server_number);
    if (srv) {
        const prefix = srv.is_custom ? '🌐 ' : '';
        nameEl.textContent = `${prefix}#${srv.number} ${srv.name}`;
        capEl.textContent = `Онлайн: ${srv.online} / ${srv.maxplayers}${srv.queue > 0 ? ` (очередь ${srv.queue})` : ''}`;
        if (dotEl) {
            dotEl.style.background = srv.maxplayers > 0 && srv.online === 0 ? '#facc15' : 'var(--global-accent)';
        }
    } else {
        nameEl.textContent = `#${cfg.selected_server_number} (${cfg.selected_server_ip})`;
        capEl.textContent = `Порт: ${cfg.selected_server_port}`;
    }
};

window.renderPinnedQuickChips = function () {
    const container = document.getElementById('pinnedQuickRow');
    const cfg = window.appConfig;
    if (!container || !cfg) return;

    const pinned = cfg.pinned_servers || [];
    if (pinned.length === 0) {
        container.innerHTML = '';
        return;
    }

    container.innerHTML = '';

    pinned.forEach((num) => {
        const srv = findServerByNumber(num);
        const name = srv ? srv.name : `Server ${num}`;
        const chip = document.createElement('button');
        chip.className = 'pinned-quick-chip';
        chip.type = 'button';
        chip.title = `ЛКМ — быстрый запуск #${num} ${name}\nПКМ — выбрать сервер в футере`;
        chip.textContent = `▶ #${num} ${name}`;
        chip.addEventListener('click', () => window.launchServer(num));
        chip.addEventListener('contextmenu', (e) => {
            e.preventDefault();
            if (srv) {
                window.selectServer(srv);
            } else {
                window.appConfig.selected_server_number = num;
                window.saveConfig(false);
            }
        });
        container.appendChild(chip);
    });
};

window.selectServer = async function (srv) {
    if (!window.appConfig || !srv) return;
    window.appConfig.selected_server_number = srv.number;
    window.appConfig.selected_server_ip = srv.ip;
    window.appConfig.selected_server_port = srv.port;

    window.closeServerPickerPopup();
    window.updateSelectedServerFooter();
    window.renderServersGrid();
    window.renderFooterServerPicker();
    await window.saveConfig(false);
};

window.toggleFavoriteServer = async function (srvNum) {
    if (!window.appConfig) return;
    const favs = window.appConfig.favorite_servers || [];
    const idx = favs.indexOf(srvNum);
    if (idx >= 0) {
        favs.splice(idx, 1);
    } else {
        favs.push(srvNum);
    }
    window.appConfig.favorite_servers = favs;
    window.renderServersGrid();
    await window.saveConfig(false);
};

window.togglePinServer = async function (srvNum, srvName) {
    try {
        const res = await window.apiPost('/api/servers/pin', { number: srvNum });
        if (res && res.ok) {
            if (window.appConfig) {
                window.appConfig.pinned_servers = res.pinned_servers || [];
            }
            window.renderServersGrid();
            window.renderPinnedQuickChips();
            window.showToast(
                res.pinned
                    ? `📌 #${srvNum} ${srvName} закреплён в трее и Панели задач`
                    : `Сервер #${srvNum} ${srvName} откреплён`
            );
        } else {
            window.showToast('Не удалось изменить закрепление сервера', true);
        }
    } catch {
        window.showToast('Ошибка изменения закрепления', true);
    }
};

window.deleteCustomServer = async function (srvNum, srvName) {
    try {
        const res = await window.apiPost('/api/servers/custom/delete', { number: srvNum });
        if (res && res.ok) {
            if (res.servers) window.serversList = res.servers;
            if (res.config) window.appConfig = res.config;

            if (window.appConfig && window.appConfig.selected_server_number === srvNum) {
                const fallback =
                    (window.serversList || []).find((s) => s.number === 11) ||
                    (window.serversList || [])[0];
                if (fallback) {
                    window.appConfig.selected_server_number = fallback.number;
                    window.appConfig.selected_server_ip = fallback.ip;
                    window.appConfig.selected_server_port = fallback.port;
                    await window.saveConfig(false);
                }
            }

            const pill = document.getElementById('srvCountPill');
            if (pill) pill.textContent = String((window.serversList || []).length);

            window.updateOnlineSummary();
            window.updateSelectedServerFooter();
            window.renderPinnedQuickChips();
            window.renderServersGrid();
            window.renderFooterServerPicker();
            window.showToast(`Свой сервер «${srvName}» удалён`);
        }
    } catch {
        window.showToast('Не удалось удалить сервер', true);
    }
};

window.renderFooterServerPicker = function () {
    const listEl = document.getElementById('serverPickerList');
    if (!listEl) return;

    const query = (document.getElementById('pickerSearchInput')?.value || '').trim().toLowerCase();
    const cfg = window.appConfig || {};
    const favs = cfg.favorite_servers || [];
    const pinned = cfg.pinned_servers || [];

    const filtered = (window.serversList || []).filter((s) => {
        if (!query) return true;
        return (
            s.name.toLowerCase().includes(query) ||
            String(s.number).includes(query) ||
            s.ip.toLowerCase().includes(query)
        );
    });

    // Свои, закреплённые и избранные выше в списке
    filtered.sort((a, b) => {
        const aScore = (a.is_custom ? 4 : 0) + (pinned.includes(a.number) ? 2 : 0) + (favs.includes(a.number) ? 1 : 0);
        const bScore = (b.is_custom ? 4 : 0) + (pinned.includes(b.number) ? 2 : 0) + (favs.includes(b.number) ? 1 : 0);
        if (aScore !== bScore) return bScore - aScore;
        return a.number - b.number;
    });

    listEl.innerHTML = '';
    if (filtered.length === 0) {
        const empty = document.createElement('div');
        empty.style.cssText = 'padding:14px;text-align:center;font-size:12px;color:var(--global-text-secondary);';
        empty.textContent = 'Ничего не найдено';
        listEl.appendChild(empty);
        return;
    }

    filtered.forEach((srv) => {
        const item = document.createElement('div');
        item.className = 'sp-item' + (cfg.selected_server_number === srv.number ? ' selected' : '');

        const left = document.createElement('div');
        left.className = 'sp-item-left';

        const numEl = document.createElement('span');
        numEl.className = 'sp-item-num';
        numEl.textContent = `#${srv.number}`;

        const nameEl = document.createElement('span');
        nameEl.className = 'sp-item-name';
        nameEl.textContent = `${srv.is_custom ? '🌐 ' : ''}${srv.name}`;

        left.appendChild(numEl);
        left.appendChild(nameEl);

        const right = document.createElement('div');
        right.className = 'sp-item-right';
        right.textContent = `${srv.online}/${srv.maxplayers}`;
        if (pinned.includes(srv.number)) {
            const pinMark = document.createElement('span');
            pinMark.textContent = '📌';
            right.prepend(pinMark);
        }

        item.appendChild(left);
        item.appendChild(right);
        item.addEventListener('click', () => window.selectServer(srv));
        listEl.appendChild(item);
    });
};

window.renderServersGrid = function () {
    const grid = document.getElementById('serversGrid');
    if (!grid) return;

    const cfg = window.appConfig || {};
    const favs = cfg.favorite_servers || [];
    const pinned = cfg.pinned_servers || [];
    const query = (document.getElementById('serverSearchInput')?.value || '').trim().toLowerCase();

    const filtered = (window.serversList || []).filter((s) => {
        if (currentServerFilter === 'fav' && !favs.includes(s.number)) return false;
        if (currentServerFilter === 'pinned' && !pinned.includes(s.number)) return false;
        if (currentServerFilter === 'custom' && !s.is_custom) return false;
        if (query) {
            const match =
                s.name.toLowerCase().includes(query) ||
                String(s.number).includes(query) ||
                s.ip.toLowerCase().includes(query);
            if (!match) return false;
        }
        return true;
    });

    grid.innerHTML = '';
    if (filtered.length === 0) {
        const empty = document.createElement('div');
        empty.className = 'loading-state';
        empty.textContent =
            currentServerFilter === 'custom'
                ? 'Свои сервера пока не добавлены. Нажмите «➕ Добавить сервер» сверху.'
                : 'Сервера по заданному фильтру не найдены.';
        grid.appendChild(empty);
        return;
    }

    filtered.forEach((srv) => {
        const isSel = cfg.selected_server_number === srv.number;
        const isFav = favs.includes(srv.number);
        const isPin = pinned.includes(srv.number);
        const pct = srv.maxplayers > 0 ? Math.min(100, Math.round((srv.online / srv.maxplayers) * 100)) : 0;

        const pingVal = serverPingCache[srv.number];
        let pingText = '— ms';
        let pingCls = '';
        if (typeof pingVal === 'number') {
            pingText = `${pingVal} ms`;
            pingCls = pingVal <= 65 ? 'ping-good' : pingVal <= 120 ? 'ping-med' : 'ping-bad';
        } else if (pingVal === 'timeout') {
            pingText = 'timeout';
            pingCls = 'ping-bad';
        }

        const hasX = (srv.donateMultiplier > 1 || srv.experienceMultiplier > 1);
        const xBadge = hasX
            ? `<span class="x2-badge">x${Math.max(srv.donateMultiplier || 1, srv.experienceMultiplier || 1)}</span>`
            : '';

        const card = document.createElement('div');
        card.className = 'server-card' + (isSel ? ' selected' : '');
        card.innerHTML = `
            <div class="srv-card-top">
                <div class="srv-title-group">
                    <span class="srv-num">#${srv.number}</span>
                    <span class="srv-name">${window.escapeHtml(srv.name)}</span>
                </div>
                <div class="srv-badges">
                    ${srv.is_custom ? '<span class="srv-custom-tag">СВОЙ</span>' : ''}
                    ${xBadge}
                    <button class="pin-btn ${isPin ? 'active' : ''}" type="button" title="Закрепить в трее, на Главной и в Панели задач">📌</button>
                    <button class="fav-btn ${isFav ? 'active' : ''}" type="button" title="Добавить в избранное">${isFav ? '★' : '☆'}</button>
                </div>
            </div>
            <div class="srv-card-mid">
                <span class="srv-ip">${window.escapeHtml(srv.ip)}:${srv.port}</span>
                <span class="srv-ping ${pingCls}">${pingText}</span>
            </div>
            <div class="srv-card-bot">
                <div class="srv-bar-bg">
                    <div class="srv-bar-fill" style="width:${pct}%"></div>
                </div>
                <div class="srv-online-row">
                    <span>Онлайн: ${srv.online} / ${srv.maxplayers}</span>
                    ${srv.queue > 0 ? `<span class="srv-queue">Очередь: ${srv.queue}</span>` : ''}
                </div>
            </div>
            <div class="srv-card-tools">
                <button class="srv-tool-btn srv-lnk-btn" type="button" title="Создать ярлык .lnk на Рабочем столе">🔗 Ярлык .lnk</button>
                <button class="srv-tool-btn srv-bat-btn" type="button" title="Создать батник .bat на Рабочем столе">📄 .bat</button>
                ${srv.is_custom ? '<button class="srv-del-btn" type="button" title="Удалить свой сервер">🗑️</button>' : ''}
            </div>
        `;

        card.addEventListener('click', (e) => {
            if (e.target.closest('button')) return;
            window.selectServer(srv);
        });

        card.querySelector('.fav-btn')?.addEventListener('click', (e) => {
            e.stopPropagation();
            window.toggleFavoriteServer(srv.number);
        });

        card.querySelector('.pin-btn')?.addEventListener('click', (e) => {
            e.stopPropagation();
            window.togglePinServer(srv.number, srv.name);
        });

        card.querySelector('.srv-lnk-btn')?.addEventListener('click', (e) => {
            e.stopPropagation();
            window.createShortcutForServer('lnk', srv.number, srv.name);
        });

        card.querySelector('.srv-bat-btn')?.addEventListener('click', (e) => {
            e.stopPropagation();
            window.createShortcutForServer('bat', srv.number, srv.name);
        });

        card.querySelector('.srv-del-btn')?.addEventListener('click', (e) => {
            e.stopPropagation();
            window.deleteCustomServer(srv.number, srv.name);
        });

        grid.appendChild(card);
    });
};

window.fetchServersList = async function () {
    try {
        const list = await window.apiGet('/api/servers');
        if (Array.isArray(list)) {
            window.serversList = list;
            const pill = document.getElementById('srvCountPill');
            if (pill) pill.textContent = String(list.length);
            window.updateOnlineSummary();
            window.updateSelectedServerFooter();
            window.renderPinnedQuickChips();
            window.renderServersGrid();
            window.renderFooterServerPicker();
        }
    } catch (e) {
        console.error('fetchServersList error:', e);
        const grid = document.getElementById('serversGrid');
        if (grid) grid.innerHTML = '<div class="loading-state">Не удалось загрузить список серверов.</div>';
    }
};

window.refreshServersLive = async function () {
    const btn = document.getElementById('refreshServersBtn');
    const oldText = btn ? btn.textContent : '';
    if (btn) {
        btn.disabled = true;
        btn.textContent = '⏳ Обновление...';
    }
    try {
        const list = await window.apiPost('/api/servers/refresh', {});
        if (Array.isArray(list)) {
            window.serversList = list;
            const pill = document.getElementById('srvCountPill');
            if (pill) pill.textContent = String(list.length);
            window.updateOnlineSummary();
            window.updateSelectedServerFooter();
            window.renderPinnedQuickChips();
            window.renderServersGrid();
            window.renderFooterServerPicker();
            window.showToast('Онлайн серверов обновлён');
        }
    } catch {
        window.showToast('Не удалось обновить список серверов', true);
    } finally {
        if (btn) {
            btn.disabled = false;
            btn.textContent = oldText || '🔄 Обновить';
        }
    }
};

let isPingingServers = false;

window.pingVisibleServers = async function (silent = false) {
    if (isPingingServers) return;
    const list = window.serversList || [];
    if (list.length === 0) return;

    isPingingServers = true;
    const btn = document.getElementById('pingAllBtn');
    const oldText = btn ? btn.textContent : '';
    if (btn && !silent) {
        btn.disabled = true;
        btn.textContent = '⏳ Замер...';
    }

    try {
        // Ограниченная параллельность (пачками по 8) чтобы быстро замерить пинг всех серверов
        const batchSize = 8;
        for (let i = 0; i < list.length; i += batchSize) {
            const chunk = list.slice(i, i + batchSize);
            await Promise.all(
                chunk.map(async (srv) => {
                    try {
                        const res = await window.apiPost('/api/ping', { ip: srv.ip, port: srv.port });
                        serverPingCache[srv.number] = typeof res?.ping === 'number' ? res.ping : 'timeout';
                    } catch {
                        serverPingCache[srv.number] = 'timeout';
                    }
                })
            );
            window.renderServersGrid();
        }
        if (!silent) {
            window.showToast('Замер пинга завершён');
        }
    } finally {
        isPingingServers = false;
        if (btn && !silent) {
            btn.disabled = false;
            btn.textContent = oldText || '📡 Пинг';
        }
    }
};

document.addEventListener('DOMContentLoaded', () => {
    document.getElementById('serverSearchInput')?.addEventListener('input', () => {
        window.renderServersGrid();
    });

    document.querySelectorAll('[data-srv-filter]').forEach((btn) => {
        btn.addEventListener('click', () => {
            document.querySelectorAll('[data-srv-filter]').forEach((b) => b.classList.remove('active'));
            btn.classList.add('active');
            currentServerFilter = btn.dataset.srvFilter;
            window.renderServersGrid();
        });
    });

    document.getElementById('refreshServersBtn')?.addEventListener('click', window.refreshServersLive);
    document.getElementById('pingAllBtn')?.addEventListener('click', window.pingVisibleServers);
});
