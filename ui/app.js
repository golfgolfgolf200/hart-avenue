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

  // Quick-launch tiles
  document.querySelectorAll(".tile[data-url]").forEach((tile) => {
    tile.addEventListener("click", () => {
      launchHardenedUrl(tile.getAttribute("data-url"), tile.getAttribute("data-title"));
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
      timer = setInterval(() => showScene(current + 1), 60000);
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

(function initTunerChipsAndQuestions() {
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

  const modal = document.getElementById("questionsModal");
  const openBtn = document.getElementById("openQuestionsBtn");
  const closeBtn = document.getElementById("closeQuestionsBtn");
  const subjInput = document.getElementById("qSubject");
  const bodyInput = document.getElementById("qBody");
  const sendLink = document.getElementById("sendMailtoBtn");
  const copyBtn = document.getElementById("copyEmailBtn");

  function updateMailto() {
    if (!sendLink) return;
    const s = encodeURIComponent((subjInput && subjInput.value.trim()) || "Hart Avenue Question");
    const b = encodeURIComponent((bodyInput && bodyInput.value.trim()) || "");
    sendLink.href = `mailto:browser@gameradiodb.com?subject=${s}&body=${b}`;
  }

  if (openBtn && modal) {
    openBtn.addEventListener("click", () => {
      modal.style.display = "flex";
      updateMailto();
      if (subjInput) subjInput.focus();
    });
  }
  if (closeBtn && modal) {
    closeBtn.addEventListener("click", () => { modal.style.display = "none"; });
  }
  if (modal) {
    modal.addEventListener("click", (e) => {
      if (e.target === modal) modal.style.display = "none";
    });
  }
  if (subjInput) subjInput.addEventListener("input", updateMailto);
  if (bodyInput) bodyInput.addEventListener("input", updateMailto);

  if (copyBtn) {
    copyBtn.addEventListener("click", async () => {
      try {
        await navigator.clipboard.writeText("browser@gameradiodb.com");
        copyBtn.textContent = "✓ Copied browser@gameradiodb.com";
        setTimeout(() => { copyBtn.textContent = "📋 Copy browser@gameradiodb.com"; }, 2200);
      } catch (_) {
        copyBtn.textContent = "browser@gameradiodb.com";
      }
    });
  }
})();
