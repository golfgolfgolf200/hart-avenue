# Privacy Policy — Hart Avenue Private Spaces

1. **Zero-Knowledge Local Default:** All Private Spaces, passwords, TOTP 2FA secrets, Hart Write documents, Hart Grid spreadsheets, and Anti-Venom address books are encrypted locally on your device using **Argon2id + HKDF-SHA256 + XChaCha20-Poly1305** before touching disk.
2. **Zero Telemetry:** Hart Avenue transmits zero analytics, crash reports, browsing history, or keystrokes.
3. **100% Local-First Storage & Portable `.hartvault` Capsules:** Private Spaces are encrypted and stored strictly on your local device (`vault.enc`). Hart Avenue Browser operates no cloud sync servers and never transmits vault files over the network; cross-device transfers use user-controlled `.hartvault` capsules signed with NIST FIPS 205 SLH-DSA-SHAKE-256f.
