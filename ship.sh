#!/usr/bin/env bash
set -e

MODE="${1:-local}"
VER="${2:-0.4.0}"
PREV="${3:-0.3.8}"
REPO="golfgolfgolf200/hart-avenue-private-spaces"

case "$MODE" in
  local)
    echo "==> Building Hart Avenue v$VER-PQC 100% LOCALLY (zero GitHub push, zero live deploy)..."
    cd ~/projects/hart-avenue-pqc
    cargo tauri build --bundles deb
    DEB_PATH=$(ls -1t src-tauri/target/release/bundle/deb/*.deb | head -n1)
    sha384sum "$DEB_PATH" > "${DEB_PATH}.sha384"
    b3sum "$DEB_PATH" > "${DEB_PATH}.blake3" 2>/dev/null || sha384sum "$DEB_PATH" > "${DEB_PATH}.blake3"
    echo "==> Built & hashed local staging package: $DEB_PATH"
    sudo dpkg -i "$DEB_PATH"
    echo "==> Installed locally for testing. Production v$PREV on GitHub/gameradiodb.com is UNTOUCHED."
    ;;

  stage)
    echo "==> Downloading DRAFT v$VER from GitHub Actions for local testing (stays DRAFT, not live)..."
    mkdir -p ~/Downloads/hart-avenue-v$VER && cd ~/Downloads/hart-avenue-v$VER
    gh release download "v$VER" --pattern "*.deb" --pattern "*SUMS.txt" --clobber --repo "$REPO"
    sha384sum -c SHA384SUMS.txt --ignore-missing
    DEB_PATH=$(ls -1t *.deb | head -n1)
    sudo dpkg -i "$DEB_PATH"
    echo "==> Staged v$VER installed locally. Release remains DRAFT until you run: ./ship.sh publish $VER $PREV"
    ;;

  publish)
    echo "==> PROMOTING v$VER FROM DRAFT TO LIVE PRODUCTION (replacing v$PREV)..."
    gh release edit "v$VER" --draft=false --prerelease=false --repo "$REPO"
    cd ~/projects/gameradiodb.com
    sed -i "s/${PREV//./\\.}/$VER/g" src/app/browser/page.tsx src/app/api/browser/latest.json/route.ts
    git add src/app/browser/page.tsx src/app/api/browser/latest.json/route.ts
    git diff --cached --quiet || (git commit -m "Sync Hart Avenue release endpoint to v$VER" && git push)
    ./scripts/deploy.sh
    curl -s https://gameradiodb.com/api/browser/latest.json | grep -o '"version":"[^"]*"'
    echo "==> v$VER is now LIVE."
    ;;

  *)
    echo "Usage:"
    echo "  ./ship.sh local 0.4.0          # Build & install .deb locally without touching GitHub or production"
    echo "  ./ship.sh stage 0.4.0          # Download GitHub Actions DRAFT release & install locally for testing"
    echo "  ./ship.sh publish 0.4.0 0.3.8  # Explicitly take v0.4.0 live on GitHub & gameradiodb.com"
    exit 1
    ;;
esac
