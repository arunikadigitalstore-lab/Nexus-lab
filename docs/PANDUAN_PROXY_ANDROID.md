# Panduan Lengkap Penggunaan Proxy di Android (Muse Account Manager)

Dokumen ini menjelaskan cara menggunakan fitur **Proxy Per-Akun (Cara A: HTTP / SOCKS5 Upstream)** pada **Muse Account Manager** di Android.

---

## 1. Kenapa Memakai Proxy Per-Akun?

Jika Anda login dan memakai **banyak akun AI** (misalnya 5 akun Muse atau ChatGPT) dari **1 alamat IP yang sama**, penyedia layanan AI dapat mendeteksi aktivitas berlebih lalu membatasi (*rate-limit*) atau memblokir akun tersebut.

Dengan fitur **Proxy Per-Akun**, setiap akun bisa keluar melalui jalur IP yang berbeda tanpa mengubah koneksi internet aplikasi lain di HP Anda.

---

## 2. Cara Kerja Proxy di Android (Cara A)

Aplikasi ini tidak menanam mesin VPN besar di dalam APK. Sebagai gantinya, Anda cukup:
1. Menjalankan aplikasi VPN/Proxy yang sudah ada di HP (seperti **Clash for Android**, **NekoBox**, atau **v2rayNG**), **atau** menyiapkan alamat proxy server eksternal (`IP:Port`).
2. Memasukkan alamat proxy lokal/eksternal tersebut ke masing-masing akun di **Muse Account Manager**.

---

## 3. Panduan Menghubungkan ke Aplikasi Proxy di Android

### A. Menggunakan Clash for Android / Clash Meta
1. Buka **Clash for Android / Clash Meta** dan aktifkan koneksi (**Running**).
2. Cek port lokal di menu **Settings → Network / Override** (umumnya Clash memakai port **`7890`** untuk HTTP & SOCKS5 campuran).
3. Di **Muse Account Manager**, buka pengaturan akun yang ingin diberi proxy, lalu isi kolom **Proxy Khusus** dengan salah satu format berikut:
   - `http://127.0.0.1:7890`
   - `socks5://127.0.0.1:7890`

> **Tips Multi-Akun dengan Clash:** Di Clash Meta, Anda bisa membuat beberapa *Mixed/HTTP/SOCKS Listener* di port berbeda (misal port `7891` untuk server Singapura, `7892` untuk server Jepang, `7893` untuk server Amerika), lalu pasangkan masing-masing port ke akun Muse yang berbeda!

### B. Menggunakan NekoBox for Android
1. Buka **NekoBox**, jalankan profil server Anda.
2. Masuk ke **Settings (Pengaturan) → General / Inbound**, lihat nomor **SOCKS Port** (bawaan biasanya **`2080`**) dan **HTTP Port** (jika diaktifkan).
3. Isi kolom **Proxy Khusus** di Muse Account Manager dengan:
   - `socks5://127.0.0.1:2080`

### C. Menggunakan v2rayNG
1. Buka **v2rayNG** dan nyalakan koneksi VPN.
2. Buka **Settings (Pengaturan)** dan cek bagian port lokal:
   - **SOCKS5 Proxy Port**: bawaan biasanya **`10808`**
   - **HTTP Proxy Port**: bawaan biasanya **`10809`**
3. Isi kolom **Proxy Khusus** di Muse Account Manager dengan:
   - `socks5://127.0.0.1:10808` (disarankan), atau
   - `http://127.0.0.1:10809`

### D. Menggunakan Proxy Server Eksternal (HTTP / SOCKS5 Berbayar atau VPS)
Jika Anda memiliki proxy server eksternal (dengan atau tanpa username/password):
- **Tanpa password:**
  - `http://203.0.113.10:8080`
  - `socks5://203.0.113.10:1080`
- **Dengan username dan password:**
  - `http://username:password@203.0.113.10:8080`
  - `socks5://username:password@203.0.113.10:1080`

---

## 4. Langkah Memasang & Menguji Proxy di Muse Account Manager

1. Buka tab **Akun**, lalu ketuk ikon **Pengaturan Akun** (atau tombol **Ubah**) pada akun yang diinginkan.
2. Pada bagian **Rute Proxy**, pilih **Tanpa pool (proxy khusus atau jaringan sistem)**.
3. Di kolom **Proxy Khusus (HTTP / SOCKS5)**, tempel alamat proxy (contoh: `http://127.0.0.1:7890`).
4. Ketuk tombol **Uji latensi & cek IP**:
   - Jika berhasil, aplikasi akan menampilkan status **Proxy terhubung** beserta **IP keluar** dan latensinya (`ms`).
   - Jika gagal/timeout, periksa apakah aplikasi Clash/NekoBox/v2rayNG masih berjalan di latar belakang atau apakah port sudah benar.
5. Ketuk **Simpan**.

---

## 5. Mengaktifkan Proteksi Anti-Limit IP (Opsional)

Jika Anda memiliki beberapa akun yang memakai **proxy atau koneksi yang sama**:
1. Buka **Pengaturan**.
2. Aktifkan opsi **"Pertahankan hanya 1 akun aktif per proxy (cegah limit IP)"**.
3. Dengan opsi ini, saat Anda berpindah ke akun lain, koneksi latar belakang akun sebelumnya otomatis dilepas agar tidak ada dua sesi aktif bersamaan di IP yang sama.

---

## 6. Pemecahan Masalah (Troubleshooting)

| Masalah | Penyebab Umum | Solusi |
| :--- | :--- | :--- |
| **Gagal terhubung / Connection Refused ke `127.0.0.1`** | Aplikasi Clash/NekoBox/v2rayNG belum dinyalakan atau dimatikan oleh penghemat baterai Android. | Nyalakan kembali aplikasi proxy dan matikan pembatasan baterai (*Unrestricted*) untuk aplikasi proxy tersebut di pengaturan Android. |
| **Uji latensi gagal saat pakai port Clash** | Fitur *Allow LAN* atau port inbound belum aktif, atau port bukan `7890`. | Cek ulang nomor port di pengaturan aplikasi proxy Anda. |
| **Login Google OAuth gagal lewat proxy** | Browser eksternal Android tidak otomatis mengikuti proxy khusus aplikasi. | Pastikan VPN sistem aktif saat proses login OAuth di browser, atau gunakan metode **Impor Cookie**. |
| **IP keluar tetap IP asli HP** | Salah memilih proxy atau kolom Proxy Khusus masih kosong. | Pastikan alamat proxy sudah tersimpan dan ulangi **Uji latensi & cek IP**. |
