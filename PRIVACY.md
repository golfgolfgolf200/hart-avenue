# Privacy Policy — Hart Avenue Private Spaces

1. **Zero-Knowledge Local Default:** All Private Spaces, passwords, TOTP 2FA secrets, Hart Write documents, Hart Grid spreadsheets, and Anti-Venom address books are encrypted locally on your device using **Argon2id + HKDF-SHA256 + XChaCha20-Poly1305** before touching disk.
2. **Zero Telemetry:** Hart Avenue transmits zero analytics, crash reports, browsing history, or keystrokes.
3. **Optional $1/Month Blind Cloud Sync:** When enabled by the user, the client transmits only authenticated ciphertext blobs (`vault.enc`). Master Passwords and Secret Keys never leave the client device; our sync nodes cannot decrypt or inspect user vaults.
