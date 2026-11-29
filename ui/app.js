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
