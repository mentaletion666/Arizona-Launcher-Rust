window.AppState = window.AppState || { mods: [] };

let currentModFilter = "all";
let modSearchQuery = "";
let modsInitialized = false;

window.initModsTab = async function () {
    if (!modsInitialized) {
        modsInitialized = true;
        document.getElementById("modSearchInput")?.addEventListener("input", (e) => {
            modSearchQuery = e.target.value.toLowerCase().trim();
            renderModsList();
        });

        document.querySelectorAll("[data-mod-filter]").forEach(btn => {
            btn.addEventListener("click", () => {
                document.querySelectorAll("[data-mod-filter]").forEach(b => b.classList.remove("active"));
                btn.classList.add("active");
                currentModFilter = btn.getAttribute("data-mod-filter");
                renderModsList();
            });
        });

        document.getElementById("refreshModsBtn")?.addEventListener("click", async () => {
            await fetchModsList();
            showToast("Папка игры пересканирована");
        });
    }

    await fetchModsList();
};

window.loadMods = window.initModsTab;

async function fetchModsList() {
    try {
        const res = await fetch("/api/mods");
        const list = await res.json();
        window.AppState.mods = list;
        document.getElementById("modsCountBadge").textContent = list.length;
        renderModsList();
    } catch (e) {
        console.error("fetchMods error:", e);
    }
}

function renderModsList() {
    const container = document.getElementById("modsList");
    const filtered = window.AppState.mods.filter(m => {
        if (currentModFilter !== "all" && m.category !== currentModFilter) return false;
        if (modSearchQuery && !m.name.toLowerCase().includes(modSearchQuery)) return false;
        return true;
    });

    if (filtered.length === 0) {
        container.innerHTML = `<div class="loading-state">Моды и скрипты в этой категории не найдены</div>`;
        return;
    }

    container.innerHTML = filtered.map(m => {
        const coreTag = m.is_core ? `<span class="core-pill">Системный</span>` : "";
        const cfgBtn = m.has_config
            ? `<button class="cfg-btn" data-cfg-path="${m.has_config}">⚙️ Конфиг (${m.has_config.split('/').pop()})</button>`
            : "";

        return `
            <div class="mod-row ${m.enabled ? "" : "disabled"}">
                <div class="mod-info">
                    <span class="mod-ext-badge ${m.category}">${m.category}</span>
                    <div>
                        <div class="mod-title">
                            <span>${m.name}</span>
                            ${coreTag}
                        </div>
                        <div class="mod-sub">${m.relative_path} • ${m.size_kb} KB</div>
                    </div>
                </div>
                <div class="mod-controls">
                    ${cfgBtn}
                    <label class="switch" title="${m.enabled ? "Отключить мод" : "Включить мод"}">
                        <input type="checkbox" class="mod-toggle-chk" data-rel-path="${m.relative_path}" ${m.enabled ? "checked" : ""} />
                        <span class="slider"></span>
                    </label>
                </div>
            </div>
        `;
    }).join("");

    // Обработчик включения/выключения мода
    container.querySelectorAll(".mod-toggle-chk").forEach(chk => {
        chk.addEventListener("change", async () => {
            const relPath = chk.getAttribute("data-rel-path");
            try {
                const res = await fetch("/api/mods/toggle", {
                    method: "POST",
                    headers: { "Content-Type": "application/json" },
                    body: JSON.stringify({ relative_path: relPath })
                });
                const data = await res.json();
                if (data.ok) {
                    window.AppState.mods = data.mods;
                    renderModsList();
                    showToast(`Статус скрипта обновлён: ${relPath}`);
                } else {
                    showToast(data.error || "Ошибка переключения мода");
                    chk.checked = !chk.checked;
                }
            } catch (e) {
                showToast("Ошибка обращения к Rust-бэкенду");
                chk.checked = !chk.checked;
            }
        });
    });

    // Обработчик кнопки открытия конфига (.ini / .json)
    container.querySelectorAll(".cfg-btn").forEach(btn => {
        btn.addEventListener("click", async () => {
            const cfgPath = btn.getAttribute("data-cfg-path");
            await fetch("/api/open", {
                method: "POST",
                headers: { "Content-Type": "application/json" },
                body: JSON.stringify({ relative_path: cfgPath })
            });
            showToast(`Открыт конфиг: ${cfgPath}`);
        });
    });
}
