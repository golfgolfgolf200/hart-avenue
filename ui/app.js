(function () {
  const invoke =
    (window.__TAURI__ && window.__TAURI__.core && window.__TAURI__.core.invoke) ||
    (window.__TAURI_INTERNALS__ && window.__TAURI_INTERNALS__.invoke);

  const statusText = document.getElementById("statusText");
  const omnibox = document.getElementById("omnibox");
  const goBtn = document.getElementById("goBtn");
  const themeSelect = document.getElementById("themeSelect");
  const dbSearch = document.getElementById("dbSearch");
  const dbResults = document.getElementById("dbResults");
  const randomCueBtn = document.getElementById("randomCueBtn");
  const openTunerBtn = document.getElementById("openTunerBtn");
  const openHomeBtn = document.getElementById("openHomeBtn");

  function setStatus(msg, isError) {
    statusText.textContent = msg;
    statusText.style.color = isError ? "#fb7185" : "var(--accent)";
  }

  async function launchHardenedUrl(rawInput, title) {
    const trimmed = (rawInput || "").trim();
    if (!trimmed) return;
    setStatus("Sanitizing & enforcing HTTPS-Only policy...", false);
    try {
      if (invoke) {
        const safeUrl = await invoke("open_hardened_tab", {
          input: trimmed,
          title: title || null,
        });
        setStatus("Launched isolated WebView: " + safeUrl, false);
      } else {
        window.open(trimmed, "_blank", "noopener,noreferrer");
      }
    } catch (err) {
      setStatus("BLOCKED BY SECURITY POLICY: " + String(err), true);
    }
  }

  // Theme pill switcher with localStorage persistence
  const themeBtns = document.querySelectorAll(".theme-btn[data-theme-choice]");
  function applyTheme(chosen, announce) {
    document.documentElement.setAttribute("data-theme", chosen);
    localStorage.setItem("hart-avenue-theme", chosen);
    themeBtns.forEach((b) => {
      b.classList.toggle("active", b.getAttribute("data-theme-choice") === chosen);
    });
    if (announce) {
      setStatus("HUD Skin switched to: " + chosen.toUpperCase(), false);
    }
  }
  const savedTheme = localStorage.getItem("hart-avenue-theme");
  if (savedTheme) applyTheme(savedTheme, false);
  themeBtns.forEach((btn) => {
    btn.addEventListener("click", () => applyTheme(btn.getAttribute("data-theme-choice"), true));
  });

  // Omnibox launch
  goBtn.addEventListener("click", () => launchHardenedUrl(omnibox.value));
  omnibox.addEventListener("keydown", (e) => {
    if (e.key === "Enter") launchHardenedUrl(omnibox.value);
  });

  // Quick-launch tiles: 100% of links, playlists, and Support Me open natively inside Hart Avenue's isolated PQC WebView
  document.querySelectorAll(".tile[data-url]").forEach((tile) => {
    tile.addEventListener("click", () => {
      const url = tile.getAttribute("data-url") || "";
      const title = tile.getAttribute("data-title");
      launchHardenedUrl(url, title);
    });
  });

  // Companion sidebar action buttons
  randomCueBtn.addEventListener("click", () =>
    launchHardenedUrl("https://gameradiodb.com/moments", "GameRadioDB — Scene-Indexed Moments")
  );
  openTunerBtn.addEventListener("click", () =>
    launchHardenedUrl("https://gameradiodb.com/tuner", "GameRadioDB — Interactive FM Tuner")
  );
  openHomeBtn.addEventListener("click", () =>
    launchHardenedUrl("https://gameradiodb.com", "GameRadioDB.com")
  );

  // Mini FM Tuner live search over HTTPS
  let searchTimer = null;
  async function runCatalogSearch(query) {
    const q = query.trim();
    if (!q) {
      dbResults.textContent = "Type to query GameRadioDB.com over HTTPS...";
      return;
    }
    dbResults.textContent = "Querying GameRadioDB.com over HTTPS...";
    try {
      const res = await fetch("https://gameradiodb.com/api/search?q=" + encodeURIComponent(q));
      if (!res.ok) throw new Error("HTTP " + res.status);
      const data = await res.json();
      const items = [
        ...(data.stations || []).slice(0, 3).map((s) => ({
          label: "[STATION] " + s.name + " (" + (s.gameTitle || "") + ")",
          url: "https://gameradiodb.com/station/" + s.slug,
        })),
        ...(data.games || []).slice(0, 2).map((g) => ({
          label: "[GAME] " + g.title,
          url: "https://gameradiodb.com/game/" + g.slug,
        })),
        ...(data.songs || []).slice(0, 3).map((t) => ({
          label: "[TRACK] " + t.title + " — " + (t.artist || ""),
          url: "https://gameradiodb.com/song/" + t.slug,
        })),
      ];
      if (!items.length) {
        dbResults.textContent = "No matching stations, games, or tracks found.";
        return;
      }
      dbResults.innerHTML = "";
      items.forEach((item) => {
        const btn = document.createElement("button");
        btn.type = "button";
        btn.className = "search-item";
        btn.textContent = item.label;
        btn.addEventListener("click", () => launchHardenedUrl(item.url, item.label));
        dbResults.appendChild(btn);
      });
    } catch (e) {
      dbResults.textContent = "Search unavailable offline (" + e.message + ")";
    }
  }

  dbSearch.addEventListener("input", () => {
    clearTimeout(searchTimer);
    searchTimer = setTimeout(() => runCatalogSearch(dbSearch.value), 260);
  });
})();

(function initScenicDeck() {
  const scenes = [
    "assets/synth-beach.webp",
    "assets/night1-hart-avenue.webp",
    "assets/night-hart-avenue.webp",
    "assets/morning2-hart-avenue.webp",
    "assets/morning-hart-avenue.webp",
    "assets/beach-hart-avenue.webp"
  ];
  const vp = document.getElementById("deckViewport");
  const wallA = document.getElementById("wallA");
  const wallB = document.getElementById("wallB");
  const pauseBtn = document.getElementById("scenePauseBtn");
  const zenBtn = document.getElementById("zenToggleBtn");
  const restoreBtn = document.getElementById("zenRestoreBtn");
  const sceneBtns = Array.from(document.querySelectorAll(".scenic-btn[data-scene]"));
  if (!vp || !wallA || !wallB) return;

  let current = Number(localStorage.getItem("hart_scene_idx") || 0) % scenes.length;
  let paused = false;
  let zen = localStorage.getItem("hart_zen_mode") === "1";
  let activeLayer = "A";
  let timer = null;

  function resolveUrl(idx, cb) {
    const img = new Image();
    img.onload = () => cb(scenes[idx]);
    img.onerror = () => cb(scenes[0]);
    img.src = scenes[idx];
  }

  function showScene(idx) {
    current = ((idx % scenes.length) + scenes.length) % scenes.length;
    localStorage.setItem("hart_scene_idx", String(current));
    sceneBtns.forEach((b, i) => b.classList.toggle("active", i === current));
    resolveUrl(current, (src) => {
      if (activeLayer === "A") {
        wallB.style.backgroundImage = `url('${src}')`;
        wallB.style.opacity = "1";
        wallA.style.opacity = "0";
        activeLayer = "B";
      } else {
        wallA.style.backgroundImage = `url('${src}')`;
        wallA.style.opacity = "1";
        wallB.style.opacity = "0";
        activeLayer = "A";
      }
    });
  }

  function syncPauseUI() {
    if (!pauseBtn) return;
    pauseBtn.textContent = paused ? "▶ Resume" : "⏸ Pause";
    pauseBtn.classList.toggle("active", paused);
    pauseBtn.title = paused ? "Paused indefinitely (Click to resume 60s cycle)" : "Pause indefinitely on current scene";
  }

  function restartTimer() {
    if (timer) clearInterval(timer);
    if (!paused) {
      timer = setInterval(() => showScene(current + 1), 116000);
    }
  }

  function setZen(nextZen) {
    zen = nextZen;
    localStorage.setItem("hart_zen_mode", zen ? "1" : "0");
    vp.classList.toggle("zen-mode", zen);
  }

  sceneBtns.forEach((btn) => {
    btn.addEventListener("click", () => {
      showScene(Number(btn.dataset.scene));
      restartTimer();
    });
  });

  if (pauseBtn) {
    pauseBtn.addEventListener("click", () => {
      paused = !paused;
      syncPauseUI();
      restartTimer();
    });
  }

  if (zenBtn) zenBtn.addEventListener("click", () => setZen(true));
  if (restoreBtn) restoreBtn.addEventListener("click", () => setZen(false));

  document.addEventListener("keydown", (e) => {
    if (e.target && ["INPUT", "TEXTAREA"].includes(e.target.tagName)) return;
    if (e.key === "h" || e.key === "H" || (e.key === "Escape" && zen)) {
      setZen(!zen);
    }
  });

  showScene(current);
  syncPauseUI();
  setZen(zen);
  restartTimer();
})();

(function initTunerChips() {
  document.querySelectorAll(".tuner-chip").forEach((chip) => {
    chip.addEventListener("click", () => {
      const input = document.querySelector('aside input[type="search"], aside input[type="text"], #tunerSearch, #miniSearch');
      if (input) {
        input.value = chip.dataset.q || "";
        input.dispatchEvent(new Event("input", { bubbles: true }));
        input.focus();
      }
    });
  });
})();


(function initPrivateSpacesLoginFlow() {
  const invoke =
    (window.__TAURI__ && window.__TAURI__.core && window.__TAURI__.core.invoke) ||
    (window.__TAURI_INTERNALS__ && window.__TAURI_INTERNALS__.invoke);
  if (!invoke) return;

  const loginBtn = document.getElementById("openSpaceLoginBtn");
  const modal = document.getElementById("spaceLoginModal");
  const closeModalBtn = document.getElementById("closeSpaceModalBtn");
  const modalFeedback = document.getElementById("modalFeedback");
  const statusText = document.getElementById("statusText");
  let currentSnapshot = null;
  let selectedCell = "B3";

  function setStatus(msg, isError) {
    if (!statusText) return;
    statusText.textContent = msg;
    statusText.style.color = isError ? "#fb7185" : "var(--accent)";
  }

  function escapeHtml(str) {
    return String(str ?? "")
      .replace(/&/g, "&amp;")
      .replace(/</g, "&lt;")
      .replace(/>/g, "&gt;")
      .replace(/"/g, "&quot;");
  }

  async function refreshSpacesList() {
    try {
      const spaces = await invoke("list_private_spaces");
      const sel = document.getElementById("existingSpacesSelect");
      sel.innerHTML = "";
      if (!spaces.length) {
        const opt = document.createElement("option");
        opt.value = "";
        opt.textContent = "No saved spaces yet — create one below";
        sel.appendChild(opt);
        return;
      }
      for (const s of spaces) {
        const opt = document.createElement("option");
        opt.value = s.id;
        opt.textContent = `${s.name} (v${s.vault_version})`;
        sel.appendChild(opt);
      }
    } catch (_) {}
  }




  function toggleSpaceModal(show) {
    const el = document.getElementById("spaceLoginModal");
    if (!el) return;
    if (show) {
      el.style.display = "flex";
      el.classList.add("open");
    } else {
      el.classList.remove("open");
      el.style.display = "none";
    }
  }

  function enterLoggedInState(snap) {
    currentSnapshot = snap;
    if (!snap || !snap.meta) {
      document.body.classList.remove("space-unlocked");
      loginBtn.textContent = "🔐 Private Spaces Login";
      document.querySelectorAll(".ws-tab").forEach((t, idx) => t.classList.toggle("active", idx === 0));
      document.querySelectorAll(".ws-subview").forEach((v, idx) => v.classList.toggle("active", idx === 0));
      return;
    }
    document.body.classList.add("space-unlocked");
    loginBtn.textContent = `🔓 Space: ${snap.meta.name}`;
    toggleSpaceModal(false);

    const doc = (snap.write_docs || [])[0];
    if (doc) {
      if (document.getElementById("writeDocTitle")) document.getElementById("writeDocTitle").value = doc.title;
      if (document.getElementById("writeEditor")) document.getElementById("writeEditor").innerHTML = doc.content_html;
    }
    const sheet = (snap.grid_sheets || [])[0];
    if (sheet) {
      if (document.getElementById("gridTitleInput")) document.getElementById("gridTitleInput").value = sheet.title;
      renderGrid(sheet.cells || {});
    } else {
      renderGrid({});
    }
    if (document.getElementById("gamerActiveGame")) document.getElementById("gamerActiveGame").value = snap.gamer?.active_game || "";
    if (document.getElementById("gamerNotes")) document.getElementById("gamerNotes").value = snap.gamer?.walkthrough_notes || "";
    if (document.getElementById("focusDomainsInput")) document.getElementById("focusDomainsInput").value = (snap.blocked_domains || []).join(", ");
    if (document.getElementById("avContactsList")) document.getElementById("avContactsList").innerHTML = (snap.trusted_addresses || [])
      .map((c) => `<div><b>${escapeHtml(c.label)}</b>: <code>${escapeHtml(c.address)}</code></div>`)
      .join("");
    renderVaultLogins(snap.logins_redacted || []);
  }

  function renderVaultLogins(logins) {
    const list = document.getElementById("vaultLoginsList");
    list.innerHTML = "";
    for (const item of logins) {
      const div = document.createElement("div");
      div.className = "card";
      div.style.marginBottom = "8px";
      div.innerHTML = `
        <strong style="color:var(--accent);">${escapeHtml(item.title)} (${escapeHtml(item.domain)})</strong>
        <div style="font-size:11px;color:var(--muted);margin:3px 0 6px;">User: ${escapeHtml(item.username)}</div>
        <div style="display:flex;gap:5px;flex-wrap:wrap;">
          <button type="button" class="fill-btn" style="font-size:11px;padding:4px 8px;">⚡ Fill Tab</button>
          <button type="button" class="copy-btn" style="font-size:11px;padding:4px 8px;">📋 Copy (20s)</button>
          ${item.has_totp ? '<button type="button" class="totp-btn" style="font-size:11px;padding:4px 8px;">🔢 2FA</button>' : ""}
        </div>
        <div class="totp-out" style="font-size:11px;color:#4ade80;margin-top:4px;"></div>
      `;
      div.querySelector(".fill-btn").onclick = async () => {
        try {
          await invoke("fill_active_webview_credential", { loginId: item.id, targetDomain: item.domain });
          setStatus(`Filled credential for ${item.domain}`, false);
        } catch (e) { setStatus(String(e), true); }
      };
      div.querySelector(".copy-btn").onclick = async () => {
        try {
          const [, pass] = await invoke("reveal_login_secret", { loginId: item.id });
          await navigator.clipboard.writeText(pass);
          setStatus("Password copied — auto-clearing clipboard in 20s.", false);
          setTimeout(() => navigator.clipboard.writeText("").catch(() => {}), 20000);
        } catch (e) { setStatus(String(e), true); }
      };
      const totpBtn = div.querySelector(".totp-btn");
      if (totpBtn) {
        totpBtn.onclick = async () => {
          try {
            const [, , totp] = await invoke("reveal_login_secret", { loginId: item.id });
            if (totp) {
              await navigator.clipboard.writeText(totp[0]);
              div.querySelector(".totp-out").textContent = `2FA: ${totp[0]} (${totp[1]}s left — copied!)`;
            }
          } catch (e) { setStatus(String(e), true); }
        };
      }
      list.appendChild(div);
    }
  }

  const COLS = ["A", "B", "C", "D", "E", "F", "G"];
  const ROWS = 10;
  function evalGridCell(raw, cells, depth = 0) {
    const val = String(raw ?? "").trim();
    if (!val.startsWith("=") || depth > 8) return val;
    const expr = val.slice(1).trim().toUpperCase();
    const sumMatch = expr.match(/^SUM\(([A-G])(\d+):([A-G])(\d+)\)$/);
    if (sumMatch) {
      const c1 = COLS.indexOf(sumMatch[1]), r1 = Number(sumMatch[2]);
      const c2 = COLS.indexOf(sumMatch[3]), r2 = Number(sumMatch[4]);
      let total = 0;
      for (let c = Math.min(c1, c2); c <= Math.max(c1, c2); c++) {
        for (let r = Math.min(r1, r2); r <= Math.max(r1, r2); r++) {
          const v = parseFloat(evalGridCell(cells[`${COLS[c]}${r}`], cells, depth + 1));
          if (!Number.isNaN(v)) total += v;
        }
      }
      return String(Math.round(total * 10000) / 10000);
    }
    const resolved = expr.replace(/\b([A-G]\d+)\b/g, (_, ref) => {
      const n = parseFloat(evalGridCell(cells[ref], cells, depth + 1));
      return Number.isNaN(n) ? "0" : String(n);
    });
    if (/^[0-9+\-*/().\s]+$/.test(resolved)) {
      try {
        const out = Function(`"use strict"; return (${resolved});`)();
        if (typeof out === "number" && Number.isFinite(out)) {
          return String(Math.round(out * 10000) / 10000);
        }
      } catch (_) {}
    }
    return val;
  }

  function renderGrid(cells) {
    const table = document.getElementById("hartGridTable");
    if (!table) return;
    let html = "<thead><tr><th>#</th>" + COLS.map((c) => `<th>${c}</th>`).join("") + "</tr></thead><tbody>";
    for (let r = 1; r <= ROWS; r++) {
      html += `<tr><th>${r}</th>`;
      for (const c of COLS) {
        const coord = `${c}${r}`;
        const displayVal = evalGridCell(cells[coord] ?? "", cells);
        html += `<td class="${coord === selectedCell ? "selected" : ""}" data-coord="${coord}">${escapeHtml(displayVal)}</td>`;
      }
      html += "</tr>";
    }
    table.innerHTML = html + "</tbody>";
    document.getElementById("formulaBarInput").value = cells[selectedCell] ?? "";
    table.querySelectorAll("td").forEach((td) => {
      td.onclick = () => { selectedCell = td.dataset.coord; renderGrid(cells); };
    });
  }

  loginBtn.onclick = async () => {
    await refreshSpacesList();
    modalFeedback.textContent = "";
    toggleSpaceModal(true);
  };
  closeModalBtn.onclick = () => toggleSpaceModal(false);

  document.getElementById("unlockSpaceBtn").onclick = async () => {
    try {
      const snap = await invoke("unlock_private_space", {
        spaceId: document.getElementById("existingSpacesSelect").value,
        masterPassword: document.getElementById("unlockPassword").value,
        secretKey: document.getElementById("unlockSecretKey").value,
      });
      document.getElementById("unlockPassword").value = "";
      enterLoggedInState(snap);
      setStatus(`Private Space '${snap.meta.name}' unlocked.`, false);
    } catch (e) { modalFeedback.textContent = String(e); }
  };

  document.getElementById("createSpaceBtn").onclick = async () => {
    try {
      const res = await invoke("create_private_space", {
        name: document.getElementById("newSpaceName").value,
        masterPassword: document.getElementById("newSpacePassword").value,
        themeScene: "assets/synth-beach.webp",
        defaultStationQuery: "Flash FM",
        ephemeralBurner: document.getElementById("burnerCheck").checked,
      });
      let snap = await invoke("get_unlocked_snapshot").catch(() => null);
      if (!snap || !snap.meta) {
        snap = { meta: res.meta, logins_redacted: [], write_docs: [], grid_sheets: [], trusted_addresses: [], blocked_domains: [] };
      }
      enterLoggedInState(snap);
      const banner = document.getElementById("secretKeyBanner");
      const codeEl = document.getElementById("secretKeyBannerCode");
      if (banner && codeEl && res.secret_key_once) {
        codeEl.textContent = res.secret_key_once;
        banner.style.display = "flex";
        const copyBtn = document.getElementById("copySecretKeyBannerBtn");
        if (copyBtn) {
          copyBtn.onclick = async () => {
            await navigator.clipboard.writeText(res.secret_key_once);
            copyBtn.textContent = "✓ Copied!";
          };
        }
        const dismissBtn = document.getElementById("dismissSecretKeyBannerBtn");
        if (dismissBtn) dismissBtn.onclick = () => { banner.style.display = "none"; };
      }
      setStatus(`Private Space created! Copy your Secret Key from the yellow banner above.`, false);
    } catch (e) { modalFeedback.textContent = String(e); }
  };

  document.getElementById("lockSpaceBtn").onclick = async () => {
    await invoke("panic_lock_space");
    document.getElementById("vaultDrawer").classList.remove("open");
    enterLoggedInState(null);
    setStatus("Private Space locked & memory zeroized. Returned to Guest HUD.", false);
  };

  document.querySelectorAll(".ws-tab[data-ws]").forEach((btn) => {
    btn.onclick = () => {
      document.querySelectorAll(".ws-tab").forEach((b) => b.classList.remove("active"));
      document.querySelectorAll(".ws-subview").forEach((v) => v.classList.remove("active"));
      btn.classList.add("active");
      document.getElementById(btn.dataset.ws).classList.add("active");
    };
  });

  document.getElementById("openVaultDrawerBtn").onclick = () => document.getElementById("vaultDrawer").classList.toggle("open");
  document.getElementById("closeVaultDrawerBtn").onclick = () => document.getElementById("vaultDrawer").classList.remove("open");

  document.getElementById("vSaveBtn").onclick = async () => {
    try {
      const snap = await invoke("upsert_vault_login", {
        id: null,
        title: document.getElementById("vTitle").value,
        domain: document.getElementById("vDomain").value,
        username: document.getElementById("vUser").value,
        password: document.getElementById("vPass").value,
        totpSecret: document.getElementById("vTotp").value,
        notes: "",
      });
      document.getElementById("vPass").value = "";
      enterLoggedInState(snap);
      setStatus("Login encrypted into Private Space Vault.", false);
    } catch (e) { setStatus(String(e), true); }
  };

  document.getElementById("saveWriteBtn").onclick = async () => {
    try {
      const ed = document.getElementById("writeEditor");
      enterLoggedInState(await invoke("save_write_document", {
        doc: {
          id: "doc-welcome",
          title: document.getElementById("writeDocTitle").value,
          content_html: ed.innerHTML,
          content_markdown: ed.innerText,
          updated_at: Math.floor(Date.now() / 1000),
        },
      }));
      setStatus("Hart Write document encrypted & saved.", false);
    } catch (e) { setStatus(String(e), true); }
  };

  document.getElementById("saveGridBtn").onclick = async () => {
    try {
      const cells = (currentSnapshot?.grid_sheets?.[0]?.cells) || {};
      cells[selectedCell] = document.getElementById("formulaBarInput").value;
      enterLoggedInState(await invoke("save_grid_sheet", {
        sheet: {
          id: "sheet-main",
          title: document.getElementById("gridTitleInput").value,
          cells,
          updated_at: Math.floor(Date.now() / 1000),
        },
      }));
      setStatus("Hart Grid spreadsheet encrypted & saved.", false);
    } catch (e) { setStatus(String(e), true); }
  };

  document.getElementById("brainSearchBtn").onclick = async () => {
    try {
      const hits = await invoke("semantic_search_space", { query: document.getElementById("brainQueryInput").value, limit: 6 });
      document.getElementById("brainResults").innerHTML = hits.length
        ? hits.map((h) => `<div class="card"><b>[${escapeHtml(h.kind)}] ${escapeHtml(h.title)}</b><div style="font-size:11px;color:var(--muted);">${escapeHtml(h.snippet)}</div></div>`).join("")
        : "<div style='color:var(--muted);font-size:12px;'>No matching encrypted records found.</div>";
    } catch (e) { setStatus(String(e), true); }
  };

  document.getElementById("avInspectBtn").onclick = async () => {
    try {
      const res = await invoke("inspect_evm_address_cmd", { address: document.getElementById("avInspectInput").value });
      if (res.risk_level === "NON_EVM") {
        document.getElementById("avResultBox").innerHTML = `<span style="color:#fb7185;">Unrecognized address format. Paste a 42-char 0x... EVM address, bc1q/bc1p BTC address, or PGP block.</span>`;
        return;
      }
      const blocks = (res.visual_blocks || []).map((c) => `<span class="av-block" style="background:${c}"></span>`).join("");
      const matchBadge = res.matched_contact ? ` <span style="color:#4ade80;">(✓ Trusted Contact: ${escapeHtml(res.matched_contact)})</span>` : "";
      const alertHtml = res.vanity_poison_alert
        ? `<div style="margin-top:6px;padding:6px 8px;border-radius:5px;background:rgba(251,113,133,0.14);color:#fecdd3;font-size:11px;">${escapeHtml(res.vanity_poison_alert)}</div>`
        : "";
      document.getElementById("avResultBox").innerHTML = `
        <div>Fingerprint: <span class="av-blocks">${blocks}</span> <b>[${escapeHtml(res.risk_level)}]</b> — <code>${escapeHtml(res.prefix_4)}...${escapeHtml(res.suffix_4)}</code>${matchBadge}</div>
        ${alertHtml}
      `;
    } catch (e) { setStatus(String(e), true); }
  };

  document.getElementById("avAddContactBtn").onclick = async () => {
    try {
      enterLoggedInState(await invoke("add_trusted_evm_address", {
        label: document.getElementById("avLabelInput").value,
        address: document.getElementById("avAddrInput").value,
        chain: "EVM",
      }));
    } catch (e) { setStatus(String(e), true); }
  };

  document.getElementById("saveGamerBtn").onclick = async () => {
    try {
      const blocked = document.getElementById("focusDomainsInput").value.split(",").map((s) => s.trim()).filter(Boolean);
      enterLoggedInState(await invoke("save_gamer_and_focus", {
        gamer: {
          active_game: document.getElementById("gamerActiveGame").value,
          walkthrough_notes: document.getElementById("gamerNotes").value,
          keybinds_json: "[]",
          stations_discovered: 1,
          focus_minutes_completed: 0,
        },
        blockedDomains: blocked,
      }));
      setStatus("Gamer pinboard & Focus blocklist saved.", false);
    } catch (e) { setStatus(String(e), true); }
  };

  document.getElementById("exportCapsuleBtn").onclick = async () => {
    const btn = document.getElementById("exportCapsuleBtn");
    const prev = btn.textContent;
    btn.disabled = true;
    btn.textContent = "⏳";
    setStatus("Signing & exporting .hartvault backup capsule...", false);
    try {
      const p = await invoke("export_hartvault_capsule", { outputPath: "" });
      setStatus(`Exported encrypted backup capsule: ${p}`, false);
    } catch (e) {
      setStatus(String(e), true);
    } finally {
      btn.textContent = prev;
      btn.disabled = false;
    }
  };

  



  // Native Hart Avenue FM 24/7 Direct Icecast/MP3 Stream (a33857)
  (function initHartAvenueFmDeck() {
    const STREAM_URL = "https://streaming.live365.com/a33857";
    const META_URL = "https://api.live365.com/station/a33857";
    const toggleBtn = document.getElementById("hartFmToggleBtn");
    const trackEl = document.getElementById("hartFmTrack");
    const stateEl = document.getElementById("hartFmState");
    const dotEl = document.getElementById("hartFmDot");
    const volEl = document.getElementById("hartFmVolume");
    if (!toggleBtn || !trackEl || !stateEl || !dotEl || !volEl) return;

    const audio = new Audio();
    audio.preload = "none";
    audio.crossOrigin = "anonymous";
    const savedVol = parseFloat(localStorage.getItem("hart-fm-volume") || "0.85");
    audio.volume = Number.isFinite(savedVol) ? Math.min(1, Math.max(0, savedVol)) : 0.85;
    volEl.value = String(audio.volume);

    let wantPlaying = false;
    let reconnectTimer = null;

    function updateUi(statusText, isLive) {
      stateEl.textContent = statusText;
      dotEl.style.background = isLive ? "#34d399" : "#64748b";
      dotEl.style.boxShadow = isLive ? "0 0 8px #34d399" : "none";
      toggleBtn.textContent = wantPlaying ? "■ Stop" : "▶ Tune In";
      toggleBtn.style.background = wantPlaying ? "#fb7185" : "#34d399";
      toggleBtn.style.color = wantPlaying ? "#fff" : "#052e16";
    }

    function connectStream() {
      if (!wantPlaying) return;
      clearTimeout(reconnectTimer);
      updateUi("Connecting...", false);
      audio.src = STREAM_URL + "?t=" + Date.now();
      audio.load();
      audio.play().then(() => {
        updateUi("LIVE ON AIR", true);
        setStatus("Hart Avenue FM (a33857) streaming live at 128kbps.", false);
      }).catch((err) => {
        updateUi("Retrying...", false);
        setStatus("Stream buffer retry: " + String(err), true);
        reconnectTimer = setTimeout(connectStream, 4000);
      });
    }

    function stopStream() {
      wantPlaying = false;
      clearTimeout(reconnectTimer);
      audio.pause();
      audio.removeAttribute("src");
      audio.load();
      updateUi("Standby", false);
      setStatus("Hart Avenue FM stream stopped.", false);
    }

    toggleBtn.addEventListener("click", () => {
      if (wantPlaying) {
        stopStream();
      } else {
        wantPlaying = true;
        connectStream();
      }
    });

    volEl.addEventListener("input", () => {
      const v = parseFloat(volEl.value);
      if (Number.isFinite(v)) {
        audio.volume = v;
        localStorage.setItem("hart-fm-volume", String(v));
      }
    });

    ["error", "stalled", "ended"].forEach((evt) => {
      audio.addEventListener(evt, () => {
        if (!wantPlaying) return;
        updateUi("Reconnecting...", false);
        clearTimeout(reconnectTimer);
        reconnectTimer = setTimeout(connectStream, 3000);
      });
    });

    async function pollMetadata() {
      try {
        const res = await fetch(META_URL, { cache: "no-store" });
        if (!res.ok) return;
        const data = await res.json();
        const cur = data && data["current-track"];
        if (cur && cur.title) {
          const artist = cur.artist ? " — " + cur.artist : "";
          trackEl.textContent = "Now Spinning: " + cur.title + artist;
          trackEl.title = cur.title + artist;
        }
      } catch (_) {}
    }

    pollMetadata();
    setInterval(pollMetadata, 25000);
  })();

  invoke("get_unlocked_snapshot").then(enterLoggedInState).catch(() => {});

  // Toggle body.scene-beach exclusively when beach-hart-avenue.webp is active
  function syncBeachContrastClass() {
    const bg = document.getElementById("bgLayer") || document.body;
    const styleAttr = (bg.getAttribute("style") || "") + " " + getComputedStyle(bg).backgroundImage;
    const isBeach = styleAttr.includes("beach-hart-avenue");
    document.body.classList.toggle("scene-beach", isBeach);
  }
  syncBeachContrastClass();
  const bgTarget = document.getElementById("bgLayer") || document.body;
  new MutationObserver(syncBeachContrastClass).observe(bgTarget, { attributes: true, attributeFilter: ["style", "class"] });
})();


(function initBrainCommandPalette() {
  const backdrop = document.getElementById("brainPaletteBackdrop");
  const input = document.getElementById("brainPaletteInput");
  const results = document.getElementById("brainPaletteResults");
  if (!backdrop || !input || !results) return;

  const quickTools = [
    { label: "🌐 Space Home & GameRadioDB", ws: "ws-home" },
    { label: "📝 Hart Write — Encrypted Docs", ws: "ws-write" },
    { label: "📊 Hart Grid — Encrypted Sheets", ws: "ws-grid" },
    { label: "🧠 Hart Brain — Full Semantic Search", ws: "ws-brain" },
    { label: "🛡️ Anti-Venom — EVM Address Guard", ws: "ws-antivenom" },
    { label: "🎮 Gamer Pinboard & Focus Lock", ws: "ws-gamer" },
    { label: "🔑 Open Vault & 2FA Drawer", action: () => document.getElementById("openVaultDrawerBtn")?.click() },
  ];

  function openPalette() {
    if (!document.body.classList.contains("space-unlocked")) return;
    backdrop.classList.add("open");
    input.value = "";
    renderQuickTools("");
    setTimeout(() => input.focus(), 20);
  }
  function closePalette() {
    backdrop.classList.remove("open");
  }
  function switchWs(wsId) {
    document.querySelector(`.ws-tab[data-ws="${wsId}"]`)?.click();
    closePalette();
  }
  function renderQuickTools(q) {
    const ql = q.trim().toLowerCase();
    const filtered = quickTools.filter(t => !ql || t.label.toLowerCase().includes(ql));
    results.innerHTML = "";
    filtered.forEach(t => {
      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = "brain-palette-item";
      btn.textContent = t.label;
      btn.onclick = () => { if (t.ws) switchWs(t.ws); else { t.action(); closePalette(); } };
      results.appendChild(btn);
    });
  }

  let debounceTimer = null;
  input.addEventListener("input", () => {
    const q = input.value.trim();
    renderQuickTools(q);
    clearTimeout(debounceTimer);
    if (q.length < 2) return;
    debounceTimer = setTimeout(async () => {
      try {
        const invoke = window.__TAURI__?.core?.invoke;
        if (!invoke) return;
        const hits = await invoke("semantic_search_space", { query: q, limit: 6 });
        if (!Array.isArray(hits) || !hits.length) return;
        hits.forEach(h => {
          const btn = document.createElement("button");
          btn.type = "button";
          btn.className = "brain-palette-item";
          btn.innerHTML = `<strong>${h.title || h.source || "Match"}</strong><div style="color:var(--muted);font-size:11px;margin-top:2px;">${(h.snippet || "").slice(0, 140)}</div>`;
          btn.onclick = () => { switchWs("ws-brain"); };
          results.appendChild(btn);
        });
      } catch (_) {}
    }, 180);
  });

  backdrop.addEventListener("click", (e) => { if (e.target === backdrop) closePalette(); });
  document.addEventListener("keydown", (e) => {
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
      e.preventDefault();
      if (backdrop.classList.contains("open")) closePalette(); else openPalette();
    } else if (e.key === "Escape" && backdrop.classList.contains("open")) {
      closePalette();
    }
  });
})();


(function initHeaderPopoversAndSidebar() {
  const sidebarBtn = document.getElementById("sidebarToggleBtn");
  const pqcBtn = document.getElementById("pqcMatrixBtn");
  const pqcPop = document.getElementById("pqcMatrixPopover");
  const themeBtn = document.getElementById("themePopoverBtn");
  const themePop = document.getElementById("themePopover");

  if (localStorage.getItem("hart_sidebar_collapsed") === "1") {
    document.body.classList.add("sidebar-collapsed");
  }
  if (sidebarBtn) {
    sidebarBtn.onclick = () => {
      const collapsed = document.body.classList.toggle("sidebar-collapsed");
      localStorage.setItem("hart_sidebar_collapsed", collapsed ? "1" : "0");
    };
  }
  function closeAll() {
    pqcPop?.classList.remove("open");
    themePop?.classList.remove("open");
  }
  pqcBtn?.addEventListener("click", (e) => {
    e.stopPropagation();
    const wasOpen = pqcPop.classList.contains("open");
    closeAll();
    if (!wasOpen) pqcPop.classList.add("open");
  });
  themeBtn?.addEventListener("click", (e) => {
    e.stopPropagation();
    const wasOpen = themePop.classList.contains("open");
    closeAll();
    if (!wasOpen) themePop.classList.add("open");
  });
  themePop?.querySelectorAll(".theme-btn").forEach((b) => {
    b.addEventListener("click", () => closeAll());
  });
  document.addEventListener("click", (e) => {
    if (!e.target.closest(".header-popover-wrap")) closeAll();
  });
})();


(function initCustomizableDock() {
  const STORAGE_KEY = "hart_dock_links_v1";
  const HIDE_KEY = "hart_dock_hidden";
  const DEFAULT_LINKS = [
    { label: "Mix 1 (Liked Music)", url: "https://www.youtube.com/playlist?list=PLYUNSnm_CxY8" },
    { label: "Mix 2 (The Bussiness)", url: "https://www.youtube.com/playlist?list=PLSC_5yJqYJCLaW8fU9WZkLBY1sb0yQv2v" },
    { label: "Mix 3 (The Bussiness 2)", url: "https://www.youtube.com/playlist?list=PLSC_5yJqYJCLiS6Vfvl1wBA1WQGptyVcGX" },
    { label: "☕ Support Me", url: "https://buymeacoffee.com/joshindustries", accent: true },
  ];

  const dock = document.getElementById("bottomDock");
  const container = document.getElementById("dockButtons");
  const addToggle = document.getElementById("dockAddToggleBtn");
  const editToggle = document.getElementById("dockEditToggleBtn");
  const hideBtn = document.getElementById("dockHideBtn");
  const menuToggle = document.getElementById("toggleDockMenuBtn");
  const addForm = document.getElementById("dockAddForm");
  const labelInput = document.getElementById("dockNewLabel");
  const urlInput = document.getElementById("dockNewUrl");
  const savePinBtn = document.getElementById("dockSavePinBtn");
  const resetBtn = document.getElementById("dockResetBtn");
  if (!dock || !container) return;

  function loadLinks() {
    try {
      const raw = localStorage.getItem(STORAGE_KEY);
      if (raw) {
        const parsed = JSON.parse(raw);
        if (Array.isArray(parsed)) return parsed;
      }
    } catch (_) {}
    return DEFAULT_LINKS.slice();
  }

  function saveLinks(links) {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(links));
  }

  function setDockHidden(hidden) {
    document.body.classList.toggle("dock-hidden", hidden);
    localStorage.setItem(HIDE_KEY, hidden ? "1" : "0");
    if (menuToggle) {
      menuToggle.textContent = hidden ? "📌 Show Bottom Dock" : "📌 Hide Bottom Dock";
    }
  }

  function renderDock() {
    const links = loadLinks();
    container.innerHTML = "";
    links.forEach((item, idx) => {
      const wrap = document.createElement("span");
      wrap.className = "dock-item-wrap";

      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = "tile dock-btn";
      btn.textContent = item.label;
      if (item.accent) {
        btn.style.borderColor = "var(--accent)";
        btn.style.color = "var(--accent)";
      }
      btn.onclick = async () => {
        try {
          const invoke = window.__TAURI__?.core?.invoke;
          if (invoke) {
            await invoke("open_hardened_tab", { input: item.url, title: item.label });
          } else {
            window.open(item.url, "_blank", "noopener");
          }
        } catch (e) {
          console.error(e);
        }
      };

      const del = document.createElement("button");
      del.type = "button";
      del.className = "dock-del-btn";
      del.title = `Remove ${item.label}`;
      del.textContent = "×";
      del.onclick = (e) => {
        e.stopPropagation();
        const next = loadLinks();
        next.splice(idx, 1);
        saveLinks(next);
        renderDock();
      };

      wrap.appendChild(btn);
      wrap.appendChild(del);
      container.appendChild(wrap);
    });
  }

  addToggle?.addEventListener("click", () => {
    const open = addForm.classList.toggle("open");
    addToggle.classList.toggle("active", open);
    if (open) labelInput?.focus();
  });

  editToggle?.addEventListener("click", () => {
    const editing = dock.classList.toggle("editing");
    editToggle.classList.toggle("active", editing);
  });

  savePinBtn?.addEventListener("click", () => {
    const label = (labelInput.value || "").trim();
    let url = (urlInput.value || "").trim();
    if (!label || !url) return;
    if (!/^https?:\/\//i.test(url)) url = "https://" + url;
    const links = loadLinks();
    links.push({ label, url });
    saveLinks(links);
    labelInput.value = "";
    urlInput.value = "";
    addForm.classList.remove("open");
    addToggle.classList.remove("active");
    renderDock();
  });

  resetBtn?.addEventListener("click", () => {
    saveLinks(DEFAULT_LINKS.slice());
    dock.classList.remove("editing");
    editToggle?.classList.remove("active");
    addForm?.classList.remove("open");
    addToggle?.classList.remove("active");
    renderDock();
  });

  hideBtn?.addEventListener("click", () => setDockHidden(true));
  menuToggle?.addEventListener("click", () => {
    setDockHidden(!document.body.classList.contains("dock-hidden"));
    document.getElementById("themePopover")?.classList.remove("open");
  });

  setDockHidden(localStorage.getItem(HIDE_KEY) === "1");
  renderDock();
})();
