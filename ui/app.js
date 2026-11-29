const themeSelect = document.getElementById("themeSelect");
themeSelect.addEventListener("change", () => {
  document.documentElement.setAttribute("data-theme", themeSelect.value);
});

const omnibox = document.getElementById("omnibox");
const goBtn = document.getElementById("goBtn");

function navigate() {
  const raw = omnibox.value.trim();
  if (!raw) return;
  const lower = raw.toLowerCase();
  if (lower.startsWith("javascript:") || lower.startsWith("data:") || lower.startsWith("file:") || lower.startsWith("vbscript:")) {
    alert("Blocked high-risk URI scheme by Hart Avenue Security Policy.");
    return;
  }
  const target = raw.includes("://")
    ? raw.replace(/^http:\/\//i, "https://")
    : raw.includes(".") && !raw.includes(" ")
    ? `https://${raw}`
    : `https://html.duckduckgo.com/html/?q=${encodeURIComponent(raw)}`;
  window.open(target, "_blank", "noopener,noreferrer");
}

goBtn.addEventListener("click", navigate);
omnibox.addEventListener("keydown", (e) => {
  if (e.key === "Enter") navigate();
});

document.getElementById("randomCueBtn").addEventListener("click", () => {
  window.open("https://gameradiodb.com/moments", "_blank", "noopener,noreferrer");
});

document.getElementById("openTunerBtn").addEventListener("click", () => {
  window.open("https://gameradiodb.com/tuner", "_blank", "noopener,noreferrer");
});

const dbSearch = document.getElementById("dbSearch");
const dbResults = document.getElementById("dbResults");
let timer = null;
dbSearch.addEventListener("input", () => {
  clearTimeout(timer);
  const q = dbSearch.value.trim();
  if (q.length < 2) {
    dbResults.textContent = "Type at least 2 characters...";
    return;
  }
  timer = setTimeout(async () => {
    try {
      const res = await fetch(`https://gameradiodb.com/api/search?q=${encodeURIComponent(q)}`);
      const data = await res.json();
      const items = (data.stations || data.results || []).slice(0, 6);
      if (!items.length) {
        dbResults.textContent = "No matching stations found.";
        return;
      }
      dbResults.innerHTML = items
        .map(
          (s) =>
            `<div style="margin-bottom:6px;"><a style="color:var(--accent);" href="https://gameradiodb.com/station/${s.slug}" target="_blank" rel="noopener noreferrer">${s.title}</a></div>`
        )
        .join("");
    } catch {
      dbResults.textContent = "Unable to reach GameRadioDB API.";
    }
  }, 250);
});
