# Security Architecture — Hart Avenue Private Spaces (v0.3.0)

- **Layer 1 (Network & Leak Defense):** Strict HTTPS-Only navigation upgrades, WebRTC local-IP leak lock, and blocked WebUSB/WebBluetooth/Serial/WebMIDI APIs.
- **Layer 2 (OS Process & Storage Isolation):** Each Private Space receives an isolated WebView `data_directory` with an automated 250 MB HTTP cache cap and lazy WebView teardown on space switch.
- **Layer 3 (Option A Zero-Knowledge Cryptography):** `Argon2id` (64 MiB, `t=3`, `p=4`) over `Master Password + 128-bit Secret Key` split via `HKDF-SHA256` into separate `Vault Key` (`XChaCha20-Poly1305`) and `Sync Auth Key`.
- **Layer 4 (Memory Hygiene & Explicit Fill):** Sensitive keys and decrypted secrets are wrapped in `Zeroizing` buffers wiped on Panic Lock (`Ctrl+Shift+X`), clipboard copies auto-clear after 20 seconds, and credential filling requires explicit user action with strict domain verification.
