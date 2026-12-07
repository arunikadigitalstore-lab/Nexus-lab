# Nexus Lab (Android)

**Nexus Lab** adalah aplikasi tim AI Android (minimal **Android 10 / API 29**) untuk mengelola dan mengoordinasikan banyak akun asisten AI dalam satu tempat dengan **isolasi sesi penuh**, **perpindahan akun cepat**, **pemantauan kuota real-time**, **jalur protokol native**, **Grup Kolaborasi Multi-AI**, serta **pengaturan proxy per-akun** yang antarmukanya menggunakan **Bahasa Indonesia**.

> Proyek ini diadaptasi dari [`aryarifki/MAAM`](https://github.com/aryarifki/MAAM) dan [`ldjx7/multi-agent-account-manager`](https://github.com/ldjx7/multi-agent-account-manager) (lisensi Apache-2.0) untuk repositori [`arunikadigitalstore-lab/Nexus-lab`](https://github.com/arunikadigitalstore-lab/Nexus-lab).

---

## Fitur Utama (v1)

- **Multi-Provider Penuh:**
  - **Muse · Meta:** Protokol native Noise/Protobuf (termasuk lampiran media), deteksi email, sinkronisasi kuota & kuota tambahan, serta pratinjau *Space*.
  - **Hark:** Login PKCE via browser sistem, sinkronisasi limit harian & bulanan.
  - **Cue (`cue.im`):** RPC + Socket.IO streaming, Google OAuth, sinkronisasi Agent resmi & pembuatan Role kustom lokal terisolasi.
  - **ChatGPT · Dot:** OpenAI OAuth PKCE, protokol `aeon`, sinkronisasi limit 5 jam/mingguan & saldo Credits.
  - **Xiaodou:** Login nomor HP/kode verifikasi, QR, atau Cookie.
  - **API Eksternal / Situs Kustom:** Endpoint kompatibel OpenAI & situs web terisolasi kustom.
- **Grup Kolaborasi Multi-AI:**
  - Gabungkan beberapa akun/provider dalam satu obrolan grup dengan 3 mode: **Paralel**, **Tinjauan Beruntun (*Review*)**, dan **Estafet A2A**.
  - Mendukung `@anggota`, `@semua`, *Konteks Bersama*, dan ekspor obrolan ke Markdown.
- **Proxy Per-Akun (Cara A — HTTP / SOCKS5 Upstream):**
  - Setiap akun dapat diarahkan ke alamat proxy HTTP atau SOCKS5 yang berbeda (mis. lewat Clash/NekoBox/v2rayNG lokal atau proxy server eksternal).
  - Baca panduan lengkapnya di **[docs/PANDUAN_PROXY_ANDROID.md](docs/PANDUAN_PROXY_ANDROID.md)**.
- **Penyimpanan Internal Lokal & Sync Bundle:**
  - Semua data tersimpan privat di memori internal HP (tanpa memerlukan server eksternal).
  - Ekspor/impor manual antar perangkat (Desktop ↔ Android) memakai file `.maam` terenkripsi AES-256-GCM.
- **In-App Updater GitHub:**
  - Mengecek rilis terbaru langsung dari GitHub Releases [`arunikadigitalstore-lab/Nexus-lab`](https://github.com/arunikadigitalstore-lab/Nexus-lab/releases) dan mengunduh pembaruan APK.
- **Pemantau Update Repo Sumber Otomatis:**
  - Workflow [upstream-watch.yml](.github/workflows/upstream-watch.yml) mengecek rilis baru dari `ldjx7/multi-agent-account-manager` setiap hari (08:00 WIB) dan otomatis membuat **Issue** notifikasi di repositori ini jika ada versi baru.

---

## Dokumentasi

- **[Panduan Lengkap Penggunaan Proxy di Android](docs/PANDUAN_PROXY_ANDROID.md)** — Tutorial langkah demi langkah menghubungkan proxy ke Clash for Android, NekoBox, v2rayNG, atau proxy eksternal.
- **[Blueprint Aplikasi](docs/BLUEPRINT.md)** — Arsitektur Tauri 2 Mobile, desain modul, dan roadmap pengembangan.

---

## Cara Build APK Android (ARM64) via GitHub Actions

Karena kompilasi Android menggunakan Tauri 2 + Rust NDK + Android SDK, cara termudah menghasilkan APK **ARM64** (`arm64-v8a`) adalah melalui GitHub Actions di repositori ini:

1. Buka tab **Actions** di repositori `arunikadigitalstore-lab/Nexus-lab`.
2. Pilih workflow **Build Android ARM64 APK** (`.github/workflows/release.yml`), lalu klik **Run workflow**.
3. Pilih `android_variant`:
   - **`debug`** *(bawaan)* — untuk build APK uji coba tanpa perlu mengatur *keystore signing* terlebih dahulu.
   - **`release`** — untuk build APK rilis bertanda tangan (memerlukan Secrets: `ANDROID_KEYSTORE_BASE64`, `ANDROID_KEYSTORE_PASSWORD`, `ANDROID_KEY_ALIAS`, `ANDROID_KEY_PASSWORD`).
4. Setelah selesai, Anda bisa langsung mengunduh file **`.apk`** (tanpa `.zip`) dari:
   - Halaman **Releases** (`debug-latest` untuk build `debug`, atau tag `v*` untuk build `release`), atau
   - Tautan langsung di bagian **Summary** pada halaman hasil workflow.

### Build Frontend Lokal (Verifikasi TypeScript & Vite)

```bash
npm ci
npm run build
```

---

## Lisensi & Atribusi

Proyek ini menggunakan lisensi **Apache License 2.0** (lihat [LICENSE](LICENSE)), mengadaptasi kode sumber dari [`aryarifki/MAAM`](https://github.com/aryarifki/MAAM) dan [`ldjx7/multi-agent-account-manager`](https://github.com/ldjx7/multi-agent-account-manager).
