#!/usr/bin/env bash
set -e

MODE="${1:-local}"
VER="${2:-0.4.7}"
PREV="${3:-0.4.6}"
REPO="golfgolfgolf200/hart-avenue"

sync_site_versions() {
  local target_ver="$1"
  python3 - "$target_ver" <<'PY'
import re, sys
from pathlib import Path

ver = sys.argv[1]
pat = re.compile(r'\b0\.4\.[0-9]+\b')

targets = [
    # gameradiodb.com
    Path.home() / "projects/gameradiodb.com/src/app/browser/page.tsx",
    Path.home() / "projects/gameradiodb.com/src/app/api/browser/latest.json/route.ts",
    Path.home() / "projects/gameradiodb.com/src/app/os/page.tsx",
    Path.home() / "projects/gameradiodb.com/src/app/news/page.tsx",
    # movieradiodb.com
    Path.home() / "projects/movieradiodb.com/src/app/browser/page.tsx",
    Path.home() / "projects/movieradiodb.com/src/app/api/browser/latest.json/route.ts",
    Path.home() / "projects/movieradiodb.com/src/app/os/page.tsx",
    Path.home() / "projects/movieradiodb.com/src/app/news/page.tsx",
    # hartavenuebrowser.tech
    Path.home() / "projects/hartavenuebrowser.tech/index.html",
    Path.home() / "projects/hartavenuebrowser.tech/os/index.html",
    Path.home() / "projects/hartavenuebrowser.tech/news.html",
    # hartavenue.tech
    Path.home() / "projects/hartavenue.tech/index.html",
    Path.home() / "projects/hartavenue.tech/os/index.html",
    Path.home() / "projects/hartavenue.tech/news.html",
]

for p in targets:
    if p.exists():
        orig = p.read_text(encoding="utf-8")
        updated = pat.sub(ver, orig)
        if updated != orig:
            p.write_text(updated, encoding="utf-8")
            print(f"Updated {p} -> {ver}")
PY
}

case "$MODE" in
  local)
    echo "==> Building Hart Avenue v$VER-PQC 100% LOCALLY (zero GitHub push, zero live deploy)..."
    cd ~/projects/hart-avenue
    cargo tauri build --bundles deb
    DEB_PATH=$(ls -1t src-tauri/target/release/bundle/deb/*.deb | head -n1)
    sha256sum "$DEB_PATH" > "${DEB_PATH}.sha256"
    b3sum "$DEB_PATH" > "${DEB_PATH}.blake3" 2>/dev/null || sha384sum "$DEB_PATH" > "${DEB_PATH}.blake3"
    echo "==> Built & hashed local staging package: $DEB_PATH"
    sudo dpkg -i "$DEB_PATH"
    echo "==> Installed locally for testing. Production v$PREV is UNTOUCHED."
    ;;

  stage)
    echo "==> Downloading DRAFT v$VER from GitHub Actions for local testing (stays DRAFT, not live)..."
    mkdir -p ~/Downloads/hart-avenue-v$VER && cd ~/Downloads/hart-avenue-v$VER
    gh release download "v$VER" --pattern "*.deb" --pattern "*SUMS.txt" --clobber --repo "$REPO"
    sha256sum -c SHA256SUMS.txt --ignore-missing
    DEB_PATH=$(ls -1t *.deb | head -n1)
    sudo dpkg -i "$DEB_PATH"
    echo "==> Staged v$VER installed locally. Release remains DRAFT until you run: ./ship.sh publish $VER $PREV"
    ;;

  publish)
    echo "==> PROMOTING v$VER FROM DRAFT TO LIVE PRODUCTION ACROSS ALL 4 DOMAINS..."
    gh release edit "v$VER" --draft=false --prerelease=false --repo "$REPO"

    sync_site_versions "$VER"

    for repo_dir in ~/projects/gameradiodb.com ~/projects/movieradiodb.com; do
      if [ -d "$repo_dir" ]; then
        echo "==> Deploying $repo_dir..."
        cd "$repo_dir"
        git add -A
        git diff --cached --quiet || (git commit -m "Sync Hart Avenue release to v$VER" && git push)
        ./scripts/deploy.sh
      fi
    done

    for static_dir in ~/projects/hartavenuebrowser.tech ~/projects/hartavenue.tech; do
      if [ -d "$static_dir" ]; then
        echo "==> Pushing $static_dir..."
        cd "$static_dir"
        git add -A
        git diff --cached --quiet || (git commit -m "Sync Hart Avenue release to v$VER" && git push)
      fi
    done

    curl -s https://gameradiodb.com/api/browser/latest.json | grep -o '"version":"[^"]*"' || true
    curl -s https://movieradiodb.com/api/browser/latest.json | grep -o '"version":"[^"]*"' || true
    echo "==> v$VER is now LIVE across gameradiodb.com, movieradiodb.com, hartavenuebrowser.tech, and hartavenue.tech."
    ;;

  *)
    echo "Usage:"
    echo "  ./ship.sh local 0.4.7          # Build & install .deb locally without touching GitHub or production"
    echo "  ./ship.sh stage 0.4.7          # Download GitHub Actions DRAFT release & install locally for testing"
    echo "  ./ship.sh publish 0.4.7 0.4.6  # Promote v0.4.7 live & sync all 4 websites"
    exit 1
    ;;
esac
