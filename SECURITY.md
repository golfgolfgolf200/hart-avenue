# Security Policy — Hart Avenue (`com.gameradiodb.hartavenue`)

## Multi-Layered Defense Architecture
1. **Layer 1 — Network & DNS Privacy:** Enforces HTTPS-Only navigation (auto-upgrading `http://` to `https://`), blocks `javascript:`, `data:`, `file:`, and `vbscript:` URI schemes, prevents WebRTC local IP leaks, and supports Quad9 / Mullvad DNS-over-HTTPS.
2. **Layer 2 — Process Sandboxing & Anti-Fingerprinting:** Isolates every origin via OS-native multi-process WebViews (`WebView2` StrictOriginIsolation on Windows, `WebKitGTK` with `WEBKIT_FORCE_SANDBOX=1` on Linux) and disables high-risk hardware APIs (`WebUSB`, `WebBluetooth`, `WebSerial`, `WebMIDI`).
3. **Layer 3 — Shell Privilege Separation:** Tauri v2 capability manifests (`src-tauri/capabilities/default.json`) lock IPC down to minimal read-only posture checks and URL validation, with strict Content Security Policy (`default-src 'self'`).
4. **Layer 4 — Verifiable Supply Chain:** Linux (`.AppImage`, `.deb`) and Windows (`.exe`, `.msi`) releases are built reproducibly via GitHub Actions and published with `SHA256SUMS.txt` on `https://gameradiodb.com/browser`.
