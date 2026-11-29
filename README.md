# Hart Avenue (`com.gameradiodb.hartavenue`)

**Hart Avenue** is a privacy-first, multi-layer security-hardened desktop browser for **Linux** and **Windows**, built as the official companion shell for **[GameRadioDB.com](https://gameradiodb.com/browser)**.

## Multi-Layered Security Architecture
* **Layer 1 — Network & DNS Privacy:** Enforces global HTTPS-Only upgrades (`http://` → `https://`), blocks dangerous URI schemes (`javascript:`, `data:`, `file:`, `vbscript:`), prevents WebRTC local IP leaks, and supports Quad9 / Mullvad DNS-over-HTTPS.
* **Layer 2 — Process Sandboxing & Surface Lockdown:** Runs origins in OS-isolated WebView processes (`WEBKIT_FORCE_SANDBOX=1` on Linux, `StrictOriginIsolation` on Windows) and blocks high-risk hardware APIs (`WebUSB`, `WebBluetooth`, `WebSerial`, `WebMIDI`).
* **Layer 3 — Shell Privilege Separation:** Tauri v2 capability manifests lock IPC strictly to the local HUD with a strict Content Security Policy (`default-src 'self'`) and zero host filesystem or shell access exposed to web content.
* **Layer 4 — Verifiable Supply Chain:** Automated GitHub Actions builds publish Linux (`.AppImage`, `.deb`) and Windows (`.exe`, `.msi`) releases alongside `SHA256SUMS.txt`.

## Original Era-Inspired HUD Themes
100% original UI skins inspired by classic gaming eras—zero third-party trademarks or copyrighted game assets bundled:
* **1980s Neon Synth Deck**
* **Pip-Amber Phosphor Terminal**
* **Night-Ops Cybernetic HUD**
* **Y2K Cel-Shaded Street Deck**

## Downloads & Checksum Verification
Download signed builds and verify checksums at **[https://gameradiodb.com/browser](https://gameradiodb.com/browser)**.
