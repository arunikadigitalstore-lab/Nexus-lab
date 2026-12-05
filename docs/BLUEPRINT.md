# Blueprint Aplikasi Android: Muse Account Manager

> **Repository Target:** [`aryarifki/MAAM`](https://github.com/aryarifki/MAAM)  
> **Referensi Sumber:** [`ldjx7/multi-agent-account-manager`](https://github.com/ldjx7/multi-agent-account-manager/) (v0.5.1)  
> **Bahasa Target:** Bahasa Indonesia  
> **Platform Target:** Android 10+ (API 29+), distribusi APK + In-App Updater GitHub (`aryarifki/MAAM`)  
> **Stack Terpilih:** Tauri 2 Mobile (Frontend TypeScript/Vite + Backend Rust)

---

## 1. Visi & Ringkasan Produk

**Muse Account Manager** adalah aplikasi Android untuk mengelola banyak akun asisten AI dalam satu tempat dengan **isolasi sesi penuh**, **perpindahan akun cepat**, **pemantauan kuota/limit real-time**, **jalur protokol native langsung (tanpa ketergantungan WebView penuh)**, **kolaborasi grup multi-AI**, serta **manajemen proxy per-akun** yang seluruh antarmukanya berbahasa Indonesia.

---

## 2. Arsitektur & Tech Stack Terpilih (Tauri 2 Mobile)

- **Frontend:** TypeScript + Vite + CSS (`src/locales/id.ts` sebagai bahasa bawaan).
- **Core Backend:** Rust (`src-tauri/src/`) dikompilasi ke target Android (`aarch64-linux-android`, `armv7-linux-androideabi`, `i686-linux-android`, `x86_64-linux-android`).
- **Modul Rust Utama:** `protocol_muse.rs`, `protocol_hark.rs`, `protocol_cue.rs`, `protocol_dot.rs`, `protocol_xiaodou.rs`, `group_transport.rs`, `proxy_bridge.rs`, `session_manager.rs`, `storage.rs`, `sync_bundle.rs`, dan `updater.rs`.
- **Target Android Minimum:** Android 10 (API 29).

---

## 3. Cakupan Fitur v1

1. **Multi-Provider & Isolasi Sesi:** Muse · Meta, Hark, Cue, ChatGPT · Dot, Xiaodou, dan API eksternal OpenAI-compatible / situs kustom.
2. **Grup Kolaborasi Multi-AI:** Mode Paralel, Tinjauan Beruntun (*Review*), dan Estafet A2A dengan *Shared Context* dan ekspor Markdown.
3. **Proxy Per-Akun (Cara A — HTTP / SOCKS5 Upstream):** Isolasi proxy per akun langsung pada network client Rust, disertai panduan lengkap di `docs/PANDUAN_PROXY_ANDROID.md`.
4. **Penyimpanan Internal & Sync Bundle Manual:** Data tersimpan privat di perangkat; ekspor/impor lintas perangkat via file `.maam` terenkripsi AES-256-GCM.
5. **In-App Updater GitHub:** Mengambil informasi rilis dan APK dari `https://github.com/aryarifki/MAAM/releases`.
