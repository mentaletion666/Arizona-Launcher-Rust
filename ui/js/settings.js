const OFFICIAL_PARAMS = [
    {
        key: 'wide_screen',
        label: 'Широкий экран',
        desc: 'Расширяет угол обзора и адаптирует интерфейс под современные мониторы.\n*Рекомендуется включить',
    },
    {
        key: 'auto_login',
        label: 'Автологин',
        desc: 'Сохраняет пароль и выполняет автоматический вход в аккаунт.',
    },
    {
        key: 'shit_pc',
        label: 'Слабый ПК',
        desc: 'Отключает эффекты и снижает качество текстур.\n*Рекомендуется для очень слабых ПК',
    },
    {
        key: 'old_resolution',
        label: 'Устаревшие разрешения',
        desc: 'Отключает 32-bit режим экрана, снижая качество и увеличивая задержку.\n*Включайте только при отсутствии поддержки 32-bit видеокартой',
    },
    {
        key: 'hdr_resolution',
        label: 'Поддержка HDR',
        desc: 'Активирует вывод изображения в HDR.\n*[BETA] Используйте только при поддержке монитором HDR. Возможны искажения цветов.',
    },
    {
        key: 'grass',
        label: 'Дополнительная растительность',
        desc: 'Повышает детализацию травы, листвы и других элементов окружения.\n*Может снизить производительность',
    },
    {
        key: 'trees_new',
        label: 'Новые текстуры',
        desc: 'Современные текстуры растительности, новые модели оружия и другое',
    },
    {
        key: 'auto_clean',
        label: 'Автоочистка',
        desc: 'Удаляет временные краш-логи и кэш при запуске (пользовательские моды .lua/.asi/.cs сохраняются).',
    },
    {
        key: 'preload',
        label: 'Предзагрузка',
        desc: 'Оптимизирует загрузку моделей и компонентов для снижения нагрузки на диск.\n*Может вызвать подлагивания при движении',
    },
    {
        key: 'windowed',
        label: 'Запуск в окне',
        desc: 'Запускает игру в изменяемом окне (зависит от разрешения экрана в настройках игры).\n*При отключении используется полноэкранный режим',
    },
    {
        key: 'auth_cef',
        label: 'Новая авторизация',
        desc: 'Включает обновлённую систему и вид входа в игру.\n*Рекомендуется включить',
    },
    {
        key: 'cef_dirty_rects',
        label: 'Оптимизация интерфейсов',
        desc: 'Перерисовывает только изменённые участки CEF для повышения производительности и FPS.',
    },
    {
        key: 'test_branch',
        label: 'Тестовая ветка',
        desc: 'Активирует тестовый режим (-test) и передачу пароля (-z) при входе на тестовые сервера.\n*Доступно только во время публичных тестов',
    },
];

const EXTRA_PARAMS = [
    {
        key: 'modern_scale',
        label: 'Modern Scale (-modern_scale)',
        desc: 'Корректное масштабирование интерфейсов и худа на FullHD / 2K / 4K экранах.',
    },
    {
        key: 'old_window',
        label: 'Old Window (-old_window)',
        desc: 'Классический оконный режим GTA SA без современного заголовка.',
    },
    {
        key: 'off_cef',
        label: 'Off CEF (откл. libcef.asi)',
        desc: 'Временно отключает libcef.asi для снижения нагрузки на ОЗУ/FPS или обхода зависаний CEF.',
    },
    {
        key: 'dialog_id',
        label: 'DialogId (-dialogid)',
        desc: 'Отображает числовой ID в заголовках игровых диалогов SAMP.',
    },
    {
        key: 'd3dx9_patch',
        label: 'D3DX9 25 => 43 (патч DirectX)',
        desc: 'Подменяет старый d3dx9_25.dll на оптимизированный d3dx9_43.dll при запуске.',
    },
    {
        key: 'check_files_upd',
        label: 'Проверка базовых файлов',
        desc: 'Проверяет наличие обязательных файлов игры (gta_sa.exe, core.asi) перед запуском.',
    },
    {
        key: 'high_priority',
        label: 'Высокий приоритет gta_sa.exe',
        desc: 'Автоматически повышает приоритет процесса игры сразу после запуска для плавного FPS.',
    },
    {
        key: 'kill_existing',
        label: 'Закрывать зависшую GTA',
        desc: 'Перед запуском принудительно завершает зависший процесс gta_sa.exe.',
    },
    {
        key: 'fix_registry',
        label: 'Фикс реестра SAMP / GameUX',
        desc: 'Перед каждым стартом обновляет путь к GTA и настройки SAMP в реестре Windows.',
    },
    {
        key: 'minimize_to_tray_on_close',
        label: 'Сворачивать в трей при закрытии',
        desc: 'При нажатии на крестик (✕) окно скрывается в системный трей для быстрого запуска закреплённых серверов.',
    },
];

const RAM_OPTIONS = [
    { mb: 1024, label: '1 ГБ' },
    { mb: 2048, label: '2 ГБ' },
    { mb: 3072, label: '3 ГБ' },
    { mb: 4096, label: '4 ГБ' },
];

let globalHelpEl = null;

function ensureGlobalHelpTooltip() {
    if (!globalHelpEl) {
        globalHelpEl = document.createElement('div');
        globalHelpEl.style.cssText = [
            'display:none',
            'position:fixed',
            'width:255px',
            'padding:9px 11px',
            'background:#0d0f14',
            'border:1px solid rgba(255,255,255,0.18)',
            'border-radius:8px',
            'color:#e2e8f0',
            'font-size:11px',
            'font-weight:500',
            'line-height:1.4',
            'white-space:pre-line',
            'box-shadow:0 12px 30px rgba(0,0,0,0.85)',
            'z-index:9999',
            'pointer-events:none',
        ].join(';');
        document.body.appendChild(globalHelpEl);
    }
    return globalHelpEl;
}

function showFloatingTooltip(anchor, text) {
    const tip = ensureGlobalHelpTooltip();
    tip.textContent = text;
    tip.style.display = 'block';

    const rect = anchor.getBoundingClientRect();
    const tipW = 255;
    const tipH = tip.offsetHeight || 60;

    let left = rect.left - tipW - 10;
    if (left < 10) {
        left = Math.min(window.innerWidth - tipW - 10, rect.right + 10);
    }
    let top = rect.top + rect.height / 2 - tipH / 2;
    top = Math.max(10, Math.min(window.innerHeight - tipH - 10, top));

    tip.style.left = `${Math.round(left)}px`;
    tip.style.top = `${Math.round(top)}px`;
}

function hideFloatingTooltip() {
    if (globalHelpEl) {
        globalHelpEl.style.display = 'none';
    }
}

function buildSwitchRow(checked, labelText, helpText, onChange) {
    const row = document.createElement('div');
    row.className = 'pref-param-row';

    const switchLabel = document.createElement('label');
    switchLabel.className = 'pref-switch';

    const checkbox = document.createElement('input');
    checkbox.type = 'checkbox';
    checkbox.checked = !!checked;

    const slider = document.createElement('span');
    slider.className = 'pref-slider';

    switchLabel.appendChild(checkbox);
    switchLabel.appendChild(slider);

    const textLabel = document.createElement('span');
    textLabel.className = 'pref-param-label';
    textLabel.textContent = labelText;
    textLabel.addEventListener('click', () => {
        checkbox.checked = !checkbox.checked;
        onChange(checkbox.checked, checkbox);
    });

    checkbox.addEventListener('change', () => {
        onChange(checkbox.checked, checkbox);
    });

    row.appendChild(switchLabel);
    row.appendChild(textLabel);

    if (helpText) {
        const helpBtn = document.createElement('span');
        helpBtn.className = 'pref-help-btn';
        helpBtn.textContent = '?';
        helpBtn.addEventListener('mouseenter', () => showFloatingTooltip(helpBtn, helpText));
        helpBtn.addEventListener('mouseleave', hideFloatingTooltip);
        row.appendChild(helpBtn);
    }

    return row;
}

function buildParamsList(items) {
    const list = document.createElement('div');
    list.className = 'pref-params-list';
    const flags = window.appConfig?.flags || {};

    items.forEach((item) => {
        const row = buildSwitchRow(flags[item.key], item.label, item.desc, async (val) => {
            if (!window.appConfig) return;
            window.appConfig.flags[item.key] = val;
            await window.saveConfig(false);
            window.renderSettingsAll();
        });
        list.appendChild(row);
    });

    return list;
}

function buildSystemActionsBlock() {
    const wrap = document.createElement('div');
    wrap.className = 'pref-actions-col';

    const repairBtn = document.createElement('button');
    repairBtn.className = 'pref-action-btn';
    repairBtn.type = 'button';
    repairBtn.innerHTML = '🔧 Починить игру';
    repairBtn.addEventListener('click', () => window.openRepairModal());

    const driversBtn = document.createElement('button');
    driversBtn.className = 'pref-action-btn';
    driversBtn.type = 'button';
    driversBtn.innerHTML = '📦 Установить драйвера';
    driversBtn.addEventListener('click', async () => {
        driversBtn.disabled = true;
        const old = driversBtn.innerHTML;
        driversBtn.innerHTML = '⏳ Установка...';
        try {
            const res = await window.apiPost('/api/drivers', {});
            window.showToast(res?.message || 'Установка драйверов запущена', !(res && res.ok));
        } catch {
            window.showToast('Ошибка запуска установщика драйверов', true);
        } finally {
            driversBtn.disabled = false;
            driversBtn.innerHTML = old;
        }
    });

    const autostartRow = buildSwitchRow(
        window.autostartEnabled,
        'Автозапуск приложения',
        'Автоматически запускать Arizona Games Launcher вместе с Windows (свёрнутым в систему).',
        async (val, cb) => {
            try {
                const res = await window.apiPost('/api/autostart', { enabled: val });
                if (res && res.ok) {
                    window.autostartEnabled = !!res.enabled;
                    window.renderSettingsAll();
                    window.showToast(window.autostartEnabled ? 'Автозапуск включён' : 'Автозапуск отключён');
                } else {
                    cb.checked = !val;
                    window.showToast(res?.error || 'Не удалось изменить автозапуск', true);
                }
            } catch {
                cb.checked = !val;
                window.showToast('Ошибка настройки автозапуска', true);
            }
        }
    );
    autostartRow.style.marginTop = '4px';

    wrap.appendChild(repairBtn);
    wrap.appendChild(driversBtn);
    wrap.appendChild(autostartRow);
    return wrap;
}

function buildGamePathBlock() {
    const cfg = window.appConfig;
    const box = document.createElement('div');
    box.className = 'pref-field-box';

    const label = document.createElement('div');
    label.className = 'pref-section-label';
    label.textContent = 'Путь установки игры';

    const row = document.createElement('div');
    row.className = 'pref-input-group';

    const input = document.createElement('input');
    input.className = 'pref-input';
    input.type = 'text';
    input.value = cfg.game_path || '';
    input.placeholder = 'C:\\Games\\Arizona Games Launcher\\bin\\arizona';
    input.addEventListener('change', async () => {
        if (!window.appConfig) return;
        window.appConfig.game_path = input.value.trim();
        await window.saveConfig(true);
        window.renderSettingsAll();
    });

    const openBtn = document.createElement('button');
    openBtn.className = 'pref-small-btn';
    openBtn.type = 'button';
    openBtn.title = 'Открыть папку с игрой в Проводнике';
    openBtn.textContent = '📂';
    openBtn.addEventListener('click', () => window.apiPost('/api/open', { relative_path: '' }));

    row.appendChild(input);
    row.appendChild(openBtn);
    box.appendChild(label);
    box.appendChild(row);
    return box;
}

function buildRamBlock() {
    const cfg = window.appConfig;
    const activeRam = window.clampRamMb(cfg.memory_mb);

    const box = document.createElement('div');
    box.className = 'pref-field-box';

    const label = document.createElement('div');
    label.className = 'pref-section-label';
    label.textContent = 'Выделение памяти (-mem, макс. 4 ГБ)';

    const grid = document.createElement('div');
    grid.className = 'pref-ram-grid';

    RAM_OPTIONS.forEach((opt) => {
        const pill = document.createElement('button');
        pill.type = 'button';
        pill.className = 'pref-ram-pill' + (activeRam === opt.mb ? ' active' : '');
        pill.textContent = `${opt.mb} MB`;
        pill.title = `${opt.label} (${opt.mb} МБ)`;
        pill.addEventListener('click', async () => {
            if (!window.appConfig) return;
            window.appConfig.memory_mb = opt.mb;
            await window.saveConfig(false);
            window.renderSettingsAll();
        });
        grid.appendChild(pill);
    });

    box.appendChild(label);
    box.appendChild(grid);
    return box;
}

function buildAirAdvancedBlock() {
    const cfg = window.appConfig;
    const wrap = document.createElement('div');
    wrap.style.cssText = 'display:flex;flex-direction:column;gap:10px;';

    // Пароль и CDN
    const cdnBox = document.createElement('div');
    cdnBox.className = 'pref-field-box';
    const cdnLabel = document.createElement('div');
    cdnLabel.className = 'pref-section-label';
    cdnLabel.textContent = 'Select a CDN и пароль (-z)';

    const row = document.createElement('div');
    row.className = 'pref-input-group';

    const cdnSel = document.createElement('select');
    cdnSel.className = 'pref-input';
    [
        { val: '0,0,0', text: "Don't use (0,0,0)" },
        { val: '0,0,1', text: 'Reserve CDN (0,0,1)' },
        { val: '1,1,1', text: 'Main CDN (1,1,1)' },
    ].forEach((o) => {
        const opt = document.createElement('option');
        opt.value = o.val;
        opt.textContent = o.text;
        cdnSel.appendChild(opt);
    });
    cdnSel.value = cfg.cdn_mode || '0,0,0';
    cdnSel.addEventListener('change', async () => {
        if (!window.appConfig) return;
        window.appConfig.cdn_mode = cdnSel.value;
        await window.saveConfig(false);
        window.renderSettingsAll();
    });

    const passIn = document.createElement('input');
    passIn.className = 'pref-input';
    passIn.type = 'password';
    passIn.placeholder = 'Пароль (-z)';
    passIn.value = cfg.password || '';
    passIn.addEventListener('change', async () => {
        if (!window.appConfig) return;
        window.appConfig.password = passIn.value;
        await window.saveConfig(false);
        window.renderSettingsAll();
    });

    row.appendChild(cdnSel);
    row.appendChild(passIn);
    cdnBox.appendChild(cdnLabel);
    cdnBox.appendChild(row);

    // Custom args
    const argsBox = document.createElement('div');
    argsBox.className = 'pref-field-box';
    const argsLabel = document.createElement('div');
    argsLabel.className = 'pref-section-label';
    argsLabel.textContent = 'Дополнительные аргументы запуска';

    const argsIn = document.createElement('input');
    argsIn.className = 'pref-input';
    argsIn.type = 'text';
    argsIn.placeholder = 'Например: -threads 4';
    argsIn.value = cfg.custom_args || '';
    argsIn.addEventListener('change', async () => {
        if (!window.appConfig) return;
        window.appConfig.custom_args = argsIn.value.trim();
        await window.saveConfig(false);
        window.renderSettingsAll();
    });
    argsBox.appendChild(argsLabel);
    argsBox.appendChild(argsIn);

    // Quick shortcuts
    const shortcutRow = document.createElement('div');
    shortcutRow.className = 'pref-btn-row';

    const lnkBtn = document.createElement('button');
    lnkBtn.type = 'button';
    lnkBtn.className = 'pref-action-btn pref-btn-secondary';
    lnkBtn.textContent = '🔗 Ярлык (.lnk)';
    lnkBtn.addEventListener('click', () => window.createShortcutForServer('lnk'));

    const batBtn = document.createElement('button');
    batBtn.type = 'button';
    batBtn.className = 'pref-action-btn pref-btn-secondary';
    batBtn.textContent = '📄 Батник (.bat)';
    batBtn.addEventListener('click', () => window.createShortcutForServer('bat'));

    shortcutRow.appendChild(lnkBtn);
    shortcutRow.appendChild(batBtn);

    wrap.appendChild(cdnBox);
    wrap.appendChild(argsBox);
    wrap.appendChild(shortcutRow);
    return wrap;
}

function buildThemeCustomizationBlock() {
    const cfg = window.appConfig;
    const wrap = document.createElement('div');
    wrap.style.cssText = 'display:flex;flex-direction:column;gap:9px;';

    const header = document.createElement('div');
    header.className = 'pref-section-label';
    header.textContent = 'Оформление (свои картинки / тема лаунчера)';
    wrap.appendChild(header);

    const items = [
        { target: 'bg', key: 'custom_bg_path', label: 'Фон окна' },
        { target: 'character', key: 'custom_char_path', label: 'Персонаж справа' },
        { target: 'logo', key: 'custom_logo_path', label: 'Логотип' },
    ];

    items.forEach((item) => {
        const box = document.createElement('div');
        box.className = 'pref-field-box';

        const lbl = document.createElement('div');
        lbl.style.cssText = 'font-size:11px;color:#cbd5e1;font-weight:600;';
        lbl.textContent = item.label;

        const row = document.createElement('div');
        row.className = 'pref-input-group';

        const input = document.createElement('input');
        input.className = 'pref-input';
        input.type = 'text';
        input.placeholder = 'По умолчанию (из официального лаунчера)';
        input.value = cfg[item.key] || '';
        input.addEventListener('change', async () => {
            if (!window.appConfig) return;
            window.appConfig[item.key] = input.value.trim();
            await window.saveConfig(false);
            if (window.applyThemeVisuals) window.applyThemeVisuals(true);
            window.renderSettingsAll();
        });

        const pickBtn = document.createElement('button');
        pickBtn.type = 'button';
        pickBtn.className = 'pref-small-btn';
        pickBtn.textContent = '📂';
        pickBtn.title = `Выбрать картинку для: ${item.label}`;
        pickBtn.addEventListener('click', async () => {
            pickBtn.disabled = true;
            try {
                const res = await window.apiPost('/api/theme/pick', { target: item.target });
                if (res && res.ok && res.config) {
                    window.appConfig = res.config;
                    if (window.applyThemeVisuals) window.applyThemeVisuals(true);
                    window.renderSettingsAll();
                    window.showToast(`Обновлено: ${item.label}`);
                }
            } catch {
                window.showToast('Не удалось открыть выбор файла', true);
            } finally {
                pickBtn.disabled = false;
            }
        });

        const resetItemBtn = document.createElement('button');
        resetItemBtn.type = 'button';
        resetItemBtn.className = 'pref-small-btn';
        resetItemBtn.textContent = '↺';
        resetItemBtn.title = 'Вернуть стандартную картинку официального лаунчера';
        resetItemBtn.addEventListener('click', async () => {
            if (!window.appConfig) return;
            window.appConfig[item.key] = '';
            await window.saveConfig(false);
            if (window.applyThemeVisuals) window.applyThemeVisuals(true);
            window.renderSettingsAll();
            window.showToast(`Восстановлена стандартная тема: ${item.label}`);
        });

        row.appendChild(input);
        row.appendChild(pickBtn);
        row.appendChild(resetItemBtn);
        box.appendChild(lbl);
        box.appendChild(row);
        wrap.appendChild(box);
    });

    const hideRow = buildSwitchRow(
        !!cfg.hide_character,
        'Скрыть персонажа на фоне',
        'Полностью убирает изображение персонажа справа на Главной странице.',
        async (val) => {
            if (!window.appConfig) return;
            window.appConfig.hide_character = val;
            await window.saveConfig(false);
            if (window.applyThemeVisuals) window.applyThemeVisuals(false);
            window.renderSettingsAll();
        }
    );
    wrap.appendChild(hideRow);

    const newsRow = buildSwitchRow(
        cfg.show_news !== false,
        'Показывать блок новостей на Главной',
        'Отображает или скрывает ленту новостей (ОБНОВЛЕНИЯ) на главной странице лаунчера.',
        async (val) => {
            if (!window.appConfig) return;
            window.appConfig.show_news = val;
            await window.saveConfig(false);
            if (window.applyThemeVisuals) window.applyThemeVisuals(false);
            window.renderSettingsAll();
        }
    );
    wrap.appendChild(newsRow);

    return wrap;
}

function buildFooterActionsBlock() {
    const row = document.createElement('div');
    row.className = 'pref-btn-row';

    const resetBtn = document.createElement('button');
    resetBtn.type = 'button';
    resetBtn.className = 'pref-action-btn pref-btn-secondary';
    resetBtn.textContent = '↺ Сбросить настройки';
    resetBtn.addEventListener('click', async () => {
        try {
            const res = await window.apiPost('/api/config/reset', {});
            if (res && res.ok) {
                window.appConfig = res.config;
                window.appConfig.memory_mb = window.clampRamMb(window.appConfig.memory_mb);
                window.syncTopbarInputs();
                if (window.applyThemeVisuals) window.applyThemeVisuals(true);
                window.renderSettingsAll();
                if (window.updateSelectedServerFooter) window.updateSelectedServerFooter();
                if (window.renderPinnedQuickChips) window.renderPinnedQuickChips();
                if (window.renderServersGrid) window.renderServersGrid();
                window.showToast('Настройки сброшены по умолчанию');
            }
        } catch {
            window.showToast('Не удалось сбросить настройки', true);
        }
    });

    const exitBtn = document.createElement('button');
    exitBtn.type = 'button';
    exitBtn.className = 'pref-action-btn pref-btn-danger';
    exitBtn.textContent = '✕ Закрыть полностью';
    exitBtn.addEventListener('click', () => window.apiPost('/api/window/exit', {}));

    row.appendChild(resetBtn);
    row.appendChild(exitBtn);
    return row;
}

function makeDivider() {
    const d = document.createElement('div');
    d.className = 'pref-divider';
    return d;
}

function renderDrawerContainer(container) {
    container.innerHTML = '';
    if (!window.appConfig) return;

    container.appendChild(buildSystemActionsBlock());
    container.appendChild(makeDivider());
    container.appendChild(buildGamePathBlock());
    container.appendChild(buildRamBlock());
    container.appendChild(makeDivider());
    container.appendChild(buildThemeCustomizationBlock());
    container.appendChild(makeDivider());

    const officialTitle = document.createElement('div');
    officialTitle.className = 'pref-section-label';
    officialTitle.textContent = 'Параметры';
    container.appendChild(officialTitle);
    container.appendChild(buildParamsList(OFFICIAL_PARAMS));

    container.appendChild(makeDivider());
    const extraTitle = document.createElement('div');
    extraTitle.className = 'pref-section-label';
    extraTitle.textContent = 'Дополнительные опции запуска';
    container.appendChild(extraTitle);
    container.appendChild(buildParamsList(EXTRA_PARAMS));

    container.appendChild(makeDivider());
    container.appendChild(buildAirAdvancedBlock());
    container.appendChild(makeDivider());
    container.appendChild(buildFooterActionsBlock());
}

function renderFullTabContainer(container) {
    container.innerHTML = '';
    if (!window.appConfig) return;

    const cols = document.createElement('div');
    cols.className = 'settings-tab-columns';

    // Левая колонка: Обслуживание, путь, память, оформление, ярлыки и параметры
    const leftCard = document.createElement('div');
    leftCard.className = 'settings-col-card';
    leftCard.innerHTML = '<div class="settings-col-title">ОБСЛУЖИВАНИЕ, ПАМЯТЬ И ОФОРМЛЕНИЕ</div>';
    leftCard.appendChild(buildSystemActionsBlock());
    leftCard.appendChild(makeDivider());
    leftCard.appendChild(buildGamePathBlock());
    leftCard.appendChild(buildRamBlock());
    leftCard.appendChild(makeDivider());
    leftCard.appendChild(buildThemeCustomizationBlock());
    leftCard.appendChild(makeDivider());
    leftCard.appendChild(buildAirAdvancedBlock());
    leftCard.appendChild(makeDivider());
    leftCard.appendChild(buildFooterActionsBlock());

    // Правая колонка: Все переключатели с описаниями (13 официальных + 10 дополнительных)
    const rightCard = document.createElement('div');
    rightCard.className = 'settings-col-card';
    rightCard.innerHTML = '<div class="settings-col-title">ПАРАМЕТРЫ ЗАПУСКА И СИСТЕМА</div>';

    const offLabel = document.createElement('div');
    offLabel.className = 'pref-section-label';
    offLabel.textContent = 'Параметры';
    rightCard.appendChild(offLabel);
    rightCard.appendChild(buildParamsList(OFFICIAL_PARAMS));

    rightCard.appendChild(makeDivider());
    const extraLabel = document.createElement('div');
    extraLabel.className = 'pref-section-label';
    extraLabel.textContent = 'Дополнительные опции запуска';
    rightCard.appendChild(extraLabel);
    rightCard.appendChild(buildParamsList(EXTRA_PARAMS));

    cols.appendChild(leftCard);
    cols.appendChild(rightCard);
    container.appendChild(cols);
}

window.renderSettingsAll = function () {
    hideFloatingTooltip();
    const drawerEl = document.getElementById('drawerSettingsContainer');
    if (drawerEl) {
        const prevScroll = drawerEl.scrollTop;
        renderDrawerContainer(drawerEl);
        drawerEl.scrollTop = prevScroll;
    }

    const tabEl = document.getElementById('settingsContainer');
    if (tabEl) {
        const prevTabScroll = tabEl.scrollTop;
        renderFullTabContainer(tabEl);
        tabEl.scrollTop = prevTabScroll;
    }
};
