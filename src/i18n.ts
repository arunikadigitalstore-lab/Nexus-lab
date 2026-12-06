import { english } from "./locales/en";
import { indonesian } from "./locales/id";

export type AppLanguage = "id" | "en" | "zh-CN";

const LANGUAGE_STORAGE_KEY = "maam_language";
const enTranslations: Readonly<Record<string, string>> = english;
const idTranslations: Readonly<Record<string, string>> = indonesian;

function loadLanguage(): AppLanguage {
  try {
    const saved = localStorage.getItem(LANGUAGE_STORAGE_KEY);
    if (saved === "id" || saved === "en" || saved === "zh-CN") return saved;
  } catch {
  }
  return "id";
}

let language = loadLanguage();
document.documentElement.lang = language;
document.title = "Muse Account Manager";

export function getLanguage(): AppLanguage {
  return language;
}

export function setLanguage(next: AppLanguage): void {
  language = next;
  document.documentElement.lang = next;
  document.title = "Muse Account Manager";
  try {
    localStorage.setItem(LANGUAGE_STORAGE_KEY, next);
  } catch {
  }
}

export function escapeHtml(value: string): string {
  return value
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;")
    .replace(/'/g, "&#39;");
}

type MessageValue = string | number | boolean | null | undefined;

function interpolate(message: string, values: MessageValue[]): string {
  if (values.length === 0) return message;
  return message.replace(/\{(\d+)\}/g, (placeholder, index) =>
    Number(index) < values.length ? String(values[Number(index)]) : placeholder
  );
}

function lookupTranslation(source: string): string {
  if (language === "id" && Object.hasOwn(idTranslations, source)) {
    return idTranslations[source];
  }
  if (language === "en" && Object.hasOwn(enTranslations, source)) {
    return enTranslations[source];
  }
  return source;
}

export function t(source: string, ...values: MessageValue[]): string {
  const message = lookupTranslation(source);
  return interpolate(message, values);
}

export function tHtml(source: string, ...values: MessageValue[]): string {
  const translated = lookupTranslation(source);
  const message = language === "zh-CN" ? source : escapeHtml(translated);
  return interpolate(message, values);
}

const CJK_RE = /[\u4e00-\u9fff]/;

const BACKEND_EXACT_ID: Readonly<Record<string, string>> = {
  "每日上限": "Batas harian",
  "每月上限": "Batas bulanan",
  "周限额": "Batas mingguan",
  "5小时限额": "Batas 5 jam",
  "5小时": "5 jam",
  "每日": "Harian",
  "月上限": "Bulanan",
  "额外": "Ekstra",
  "额外的使用额度": "Kuota penggunaan ekstra",
  "额外额度": "Kuota ekstra",
  "基础额度": "Kuota dasar",
  "免费额度": "Kuota gratis",
  "订阅版": "Berlangganan",
  "赠送版": "Bonus",
  "免费版": "Gratis",
  "无限额度": "Kuota tak terbatas",
  "额度充足": "Kuota cukup",
  "额度偏低": "Kuota menipis",
  "额度已用尽": "Kuota habis",
  "已用尽": "Habis",
  "已满": "Penuh",
  "用尽": "Habis",
  "已限额": "Limit tercapai",
  "从不过期": "Tidak pernah kedaluwarsa",
  "正在同步额度…": "Menyinkronkan kuota…",
  "协议已连接": "Terhubung",
  "Dot 已连接": "Dot terhubung",
  "ChatGPT Dot 原生通道": "Protokol ChatGPT Dot",
  "ChatGPT 订阅": "Paket ChatGPT",
  "Hark 额度": "Kuota Hark",
  "Hark 用量": "Pemakaian Hark",
  "小豆额度": "Kuota Xiaodou",
  "即将重置": "Segera direset",
  "Credits 可用": "Credits tersedia",
  "Credits 无限": "Credits tak terbatas",
  "正常": "Normal",
  "可用": "Tersedia",
  "套餐": "Paket",
  "今日": "Hari ini",
  "周": "Mingguan",
  "云端连接测试通过": "Koneksi cloud terverifikasi",
  "WebDAV 连接测试通过": "Koneksi WebDAV terverifikasi",
  "已手动加密上传至云端": "Dienkripsi & diunggah ke cloud",
  "已从云端拉取并合并": "Diunduh dan digabungkan dari cloud",
  "自动静默同步完成": "Sinkron otomatis selesai",
  "登录态变更已自动同步至云端": "Pembaruan sesi tersinkron ke cloud",
  "自动同步已关闭": "Sinkron otomatis nonaktif",
  "云端尚无备份，变更后将自动创建": "Belum ada cadangan cloud; akan dibuat setelah perubahan",
  "Cue 登录成功，已接入原生协议通道": "Cue masuk melalui protokol langsung",
  "Hark Google 登录成功，正在打开账号…": "Login Google Hark berhasil. Membuka akun…",
  "已同步 ChatGPT Dot 协议状态与额度信息": "Status dan kuota ChatGPT Dot disinkronkan",
  "已同步 Hark 轻量协议状态与额度": "Status dan kuota Hark disinkronkan",
  "已同步 Muse 轻量协议状态与额度": "Status dan kuota Muse disinkronkan",
  "已同步小豆协议状态与额度": "Status dan kuota Xiaodou disinkronkan",
  "已通过 Cookie 更新账号登录态并刷新页面": "Sesi diperbarui via Cookie dan halaman dimuat ulang",
  "已通过 Cookie 更新账号登录态，点击账号即可加载": "Sesi diperbarui via Cookie. Ketuk akun untuk memuat",
  "已通过 Cookie 更新账号登录态，点击账号即可进入": "Sesi diperbarui via Cookie. Ketuk akun untuk membuka",
  "已通过 Cookie 添加一个账号": "Akun ditambahkan via Cookie",
  "已保存并启用全局前置线路中转代理": "Proxy relay global disimpan dan diaktifkan",
  "已关闭全局前置线路中转代理": "Proxy relay global dinonaktifkan",
  "已开启协议抓包诊断：请在账号页面触发一次授权点击或文件上传，再到设置中导出抓包": "Diagnostik paket aktif. Picu klik izin atau unggahan, lalu ekspor dari Pengaturan.",
  "已关闭协议抓包诊断": "Diagnostik paket dinonaktifkan",
  "已在应用内打开 Google 授权弹窗，完成授权后将自动返回…": "Popup login Google dibuka. Otomatis kembali setelah selesai…",
  "已在系统浏览器打开 Google 授权页；完成授权后本页连接器状态会自动同步（如回调页提示登录，请在系统浏览器登录同一 Muse 账号）": "Login Google dibuka di browser sistem. Masuk ke akun Muse yang sama untuk sinkron otomatis.",
  "Google OAuth 按政策禁止内嵌 WebView，请使用邮箱、手机号登录，或点击账号设置使用「导入 Cookie」载入系统浏览器登录态": "Google OAuth memblokir WebView bawaan. Masuk dengan email/HP atau impor Cookie di Pengaturan Akun.",
  "Google OAuth 按政策需使用系统浏览器，请使用邮箱/手机号登录，或在账号设置中通过「导入 Cookie」载入登录态": "Google OAuth mewajibkan browser sistem. Masuk dengan email/HP atau impor Cookie di Pengaturan Akun.",
  "OpenAI 浏览器授权等待超时（10 分钟），可重新点击登录": "Waktu tunggu login browser OpenAI habis (10 mnt). Silakan coba masuk lagi.",
  "该账号正在清理本地资料，请稍后重试或重新创建": "Data lokal akun masih dibersihkan. Coba lagi sebentar atau buat ulang.",
  "账号归属核对失败，已回到管理页": "Pemeriksaan kepemilikan akun gagal; kembali ke pengelola.",
  "上次已提交账号的系统 Profile 已丢失，已停留在管理页": "Profil sistem akun tersimpan hilang; tetap di halaman pengelola.",
  "上次已提交账号的 Windows WebView2 资料目录缺失，已停留在管理页": "Folder profil WebView2 tidak ditemukan; tetap di halaman pengelola.",
  "上次记录的账号键不存在或已清理，已回到管理页": "Akun aktif terakhir sudah dihapus atau tidak ada; kembali ke pengelola.",
  "HTTP 端点认证失败（401/403），请检查认证头与令牌": "Autentikasi endpoint HTTP gagal (401/403). Periksa header & token.",
  "HTTP 端点认证失败（401/403）": "Autentikasi endpoint HTTP gagal (401/403)",
  "远端尚无备份文件（404）": "File cadangan jarak jauh belum ada (404)",
  "远端 HTTP 备份内容为空": "Cadangan HTTP jarak jauh kosong",
  "远端 HTTP 备份体积超出限制": "Ukuran cadangan HTTP melebihi batas",
  "HTTP 同步端点连接成功，已检测到远端加密备份": "Endpoint sinkron HTTP terhubung; cadangan terenkripsi ditemukan",
  "HTTP 同步端点连通（远端尚无备份，可点击上传创建）": "Endpoint sinkron HTTP terjangkau (belum ada cadangan; ketuk unggah untuk membuat)",
  "Cloudflare 槽位访问口令不匹配（401/403）": "Token akses slot Cloudflare tidak cocok (401/403)",
  "Cloudflare 槽位尚无备份文件（404）": "Belum ada cadangan di slot Cloudflare (404)",
  "Cloudflare 槽位内容为空": "Isi slot Cloudflare kosong",
  "Cloudflare 槽位体积超出限制": "Ukuran payload slot Cloudflare melebihi batas",
  "同步包超过 Cloudflare Worker 大小上限": "Paket sinkron melebihi batas ukuran Cloudflare Worker",
  "GitHub Token 无效或缺少 gist 权限": "Token GitHub tidak valid atau tidak memiliki izin gist",
  "GitHub Token 无效或已过期": "Token GitHub tidak valid atau kedaluwarsa",
  "GitHub 认证失败或缺少 gist 权限（401/403）": "Autentikasi GitHub gagal atau kurang izin gist (401/403)",
  "GitHub Token 无效或无权读取该 Gist（401/403）": "Token GitHub tidak valid atau tidak berhak membaca Gist (401/403)",
  "找不到指定的 GitHub Gist（404）": "GitHub Gist tidak ditemukan (404)",
  "找不到指定的 Gist ID（404），可留空以便上传时自动创建私有 Gist": "Gist ID tidak ditemukan (404). Kosongkan untuk membuat Gist pribadi otomatis saat unggah.",
  "找不到指定的 Gist ID（404），请清空 Gist ID 以重新自动创建私有 Gist": "Gist ID tidak ditemukan (404). Kosongkan Gist ID untuk membuat Gist pribadi otomatis.",
  "尚未绑定 GitHub Gist ID，请先从源设备上传或填写已有 Gist ID": "Gist ID belum tertaut. Unggah dari perangkat sumber dulu atau isi Gist ID yang ada.",
  "尚未绑定 GitHub Gist ID，请先在源设备上传或填写 Gist ID": "Gist ID belum tertaut. Unggah dari perangkat sumber dulu atau isi Gist ID yang ada.",
  "请填写有效的 GitHub Token（需包含 gist 权限）": "Masukkan Token GitHub yang valid (dengan izin gist)",
  "请填写 GitHub Token（需具备 gist 权限）": "Masukkan Token GitHub (dengan izin gist)",
  "请填写 GitHub Token": "Masukkan Token GitHub",
  "Cloudflare 槽位访问口令至少需要 8 个字符": "Token akses Cloudflare minimal 8 karakter",
  "Cloudflare 槽位名仅支持 1~64 位字母、数字、下划线或连字符": "ID slot Cloudflare hanya mendukung 1–64 huruf, angka, _, atau -",
  "正在连接下载服务器...": "Menghubungkan ke server unduhan...",
  "正在下载安装包...": "Mengunduh paket pembaruan...",
  "正在下载更新包...": "Mengunduh paket pembaruan...",
  "正在校验安装包完整性...": "Memverifikasi integritas paket pembaruan...",
  "正在校验更新包完整性...": "Memverifikasi integritas paket pembaruan...",
  "安装包 SHA-256 校验失败，请重试": "Verifikasi SHA-256 paket pembaruan gagal, silakan coba lagi.",
  "更新包 SHA-256 校验失败，请重试": "Verifikasi SHA-256 paket pembaruan gagal, silakan coba lagi.",
  "请先开启“允许安装未知来源应用”，开启后返回再次点击安装": "Aktifkan izin \"Instal aplikasi tidak dikenal\" di pengaturan Android, lalu kembali dan ketuk Instal lagi.",
  "已调起系统安装器，请按提示完成覆盖更新": "Penginstal sistem dibuka. Ikuti petunjuk untuk menyelesaikan pembaruan.",
  "已有更新任务正在进行中": "Tugas pembaruan sedang berlangsung.",
  "当前仓库尚未发布任何 GitHub Release 版本。": "Belum ada versi GitHub Release stabil yang dipublikasikan di repositori ini.",
  "已下载更新包并打开文件": "Paket pembaruan diunduh dan dibuka.",
  "已启动安装程序，正在退出并完成替换...": "Penginstal dijalankan, keluar untuk memperbarui…",
  "已在 Safari 打开新版 IPA 下载地址，下载后请通过自签工具覆盖安装": "URL IPA baru dibuka di Safari. Instal melalui alat sideload Anda.",
  "已打开 DMG 镜像，请将应用拖入 Applications 完成覆盖安装": "Gambar DMG dibuka. Seret aplikasi ke Applications untuk memperbarui.",
  "Cue 会话有效": "Sesi Cue aktif",
  "Cue 用户登录态无效": "Sesi Cue tidak valid",
  "Cue 未找到可用 Agent 会话": "Tidak ada sesi agen Cue yang tersedia",
  "Cue Agent 返回错误": "Agen Cue mengembalikan galat",
  "Cue 未返回有效回复": "Cue tidak mengembalikan balasan yang valid",
  "ChatGPT Dot 鉴权已过期，请重新登录": "Autentikasi ChatGPT Dot kedaluwarsa. Silakan masuk ulang.",
  "ChatGPT 当前未登录，请重新授权登录": "ChatGPT belum masuk. Silakan otorisasi ulang.",
  "ChatGPT 触发风控验证，请切回网页端窗口手动完成验证": "ChatGPT meminta verifikasi keamanan. Beralih ke tampilan web untuk menyelesaikannya.",
  "Hark 会话无效": "Sesi Hark tidak valid",
  "Hark 未登录": "Hark belum masuk",
  "Hark 登录已过期": "Sesi masuk Hark kedaluwarsa",
  "Muse 会话未登录": "Muse belum masuk",
  "Muse 登录已过期": "Sesi masuk Muse kedaluwarsa",
  "Muse CVM 机密实例需走网页端": "Instans Muse CVM memerlukan tampilan web",
  "Muse VM 暂未分配，回退 WebView": "Muse VM belum siap; beralih ke WebView",
  "小豆登录态已失效，请重新登录或导入 Cookie": "Sesi Xiaodou kedaluwarsa. Masuk ulang atau impor Cookie.",
  "小豆未返回有效文本内容": "Xiaodou mengembalikan teks kosong",
  "小豆流式回复失败": "Balasan streaming Xiaodou gagal",
  "缺少 Hark 登录 Cookie": "Cookie masuk Hark tidak ditemukan",
  "缺少小豆（豆包）登录 Cookie": "Cookie masuk Xiaodou (Doubao) tidak ditemukan",
  "所选代理池内没有可用节点（如已勾选订阅节点请先保存代理池）": "Tidak ada node tersedia di pool proxy yang dipilih (simpan pool terlebih dahulu jika memakai node langganan)",
  "当前平台不支持内置 sing-box 二级链式代理测试": "Uji proxy berantai sing-box tidak didukung di platform ini",
  "仅账号管理页可以拉取云端同步": "Hanya pengelola akun yang dapat mengambil sinkron cloud",
  "仅账号管理页可以生成云同步配置二维码": "Hanya pengelola akun yang dapat membuat QR konfigurasi sinkron",
  "仅账号管理页可以导入云同步配置": "Hanya pengelola akun yang dapat mengimpor konfigurasi sinkron",
  "仅账号管理页可以保存云端同步配置": "Hanya pengelola akun yang dapat menyimpan konfigurasi sinkron",
  "仅账号管理页可以测试云端连接": "Hanya pengelola akun yang dapat menguji koneksi cloud",
  "仅账号管理页可以推送云端同步": "Hanya pengelola akun yang dapat mendorong sinkron cloud",
};

const BACKEND_EXACT_EN: Readonly<Record<string, string>> = {
  "每日上限": "Daily limit",
  "每月上限": "Monthly limit",
  "周限额": "Weekly limit",
  "5小时限额": "5h limit",
  "5小时": "5h",
  "每日": "Daily",
  "月上限": "Monthly",
  "额外": "Extra",
  "额外的使用额度": "Extra usage quota",
  "额外额度": "Extra quota",
  "基础额度": "Base quota",
  "免费额度": "Free quota",
  "订阅版": "Subscribed",
  "赠送版": "Complimentary",
  "免费版": "Free",
  "无限额度": "Unlimited",
  "额度充足": "Sufficient quota",
  "额度偏低": "Low quota",
  "额度已用尽": "Quota depleted",
  "已用尽": "Depleted",
  "已满": "Full",
  "用尽": "Depleted",
  "已限额": "Rate limited",
  "从不过期": "Never expires",
  "正在同步额度…": "Syncing quota…",
  "协议已连接": "Connected",
  "Dot 已连接": "Dot connected",
  "ChatGPT Dot 原生通道": "ChatGPT Dot Protocol",
  "ChatGPT 订阅": "ChatGPT Plan",
  "Hark 额度": "Hark Quota",
  "Hark 用量": "Hark Usage",
  "小豆额度": "Xiaodou Quota",
  "即将重置": "Resetting soon",
  "Credits 可用": "Credits available",
  "Credits 无限": "Unlimited credits",
  "正常": "Normal",
  "可用": "Available",
  "套餐": "Plan",
  "今日": "Today",
  "周": "Weekly",
  "云端连接测试通过": "Cloud connection verified",
  "WebDAV 连接测试通过": "WebDAV connection verified",
  "已手动加密上传至云端": "Encrypted & uploaded to cloud",
  "已从云端拉取并合并": "Pulled and merged from cloud",
  "自动静默同步完成": "Auto sync completed",
  "登录态变更已自动同步至云端": "Session update synced to cloud",
  "自动同步已关闭": "Auto sync is off",
  "云端尚无备份，变更后将自动创建": "No cloud backup yet; will create after changes",
  "Cue 登录成功，已接入原生协议通道": "Cue signed in via direct protocol",
  "Hark Google 登录成功，正在打开账号…": "Hark Google sign-in succeeded. Opening account…",
  "已同步 ChatGPT Dot 协议状态与额度信息": "Synced ChatGPT Dot status and quota",
  "已同步 Hark 轻量协议状态与额度": "Synced Hark status and quota",
  "已同步 Muse 轻量协议状态与额度": "Synced Muse status and quota",
  "已同步小豆协议状态与额度": "Synced Xiaodou status and quota",
  "已通过 Cookie 更新账号登录态并刷新页面": "Session updated via cookie and page reloaded",
  "已通过 Cookie 更新账号登录态，点击账号即可加载": "Session updated via cookie. Click the account to load",
  "已通过 Cookie 更新账号登录态，点击账号即可进入": "Session updated via cookie. Click the account to open",
  "已通过 Cookie 添加一个账号": "Account added via cookie",
  "已保存并启用全局前置线路中转代理": "Global relay proxy saved and enabled",
  "已关闭全局前置线路中转代理": "Global relay proxy disabled",
  "已开启协议抓包诊断：请在账号页面触发一次授权点击或文件上传，再到设置中导出抓包": "Packet diagnostics enabled. Trigger an auth click or upload, then export from Settings.",
  "已关闭协议抓包诊断": "Packet diagnostics disabled",
  "已在应用内打开 Google 授权弹窗，完成授权后将自动返回…": "Google sign-in popup opened. Returns automatically after completion…",
  "已在系统浏览器打开 Google 授权页；完成授权后本页连接器状态会自动同步（如回调页提示登录，请在系统浏览器登录同一 Muse 账号）": "Google sign-in opened in system browser. Sign in to the same Muse account to sync automatically.",
  "Google OAuth 按政策禁止内嵌 WebView，请使用邮箱、手机号登录，或点击账号设置使用「导入 Cookie」载入系统浏览器登录态": "Google OAuth blocks embedded WebViews. Sign in with email/phone or import cookies in Account Settings.",
  "Google OAuth 按政策需使用系统浏览器，请使用邮箱/手机号登录，或在账号设置中通过「导入 Cookie」载入登录态": "Google OAuth requires the system browser. Sign in with email/phone or import cookies in Account Settings.",
  "OpenAI 浏览器授权等待超时（10 分钟），可重新点击登录": "OpenAI browser sign-in timed out (10 min). Try signing in again.",
  "该账号正在清理本地资料，请稍后重试或重新创建": "Account local data is still cleaning up. Retry shortly or recreate.",
  "账号归属核对失败，已回到管理页": "Account ownership check failed; returned to manager.",
  "上次已提交账号的系统 Profile 已丢失，已停留在管理页": "Saved account system profile is missing; stayed on manager.",
  "上次已提交账号的 Windows WebView2 资料目录缺失，已停留在管理页": "Saved Windows WebView2 profile folder is missing; stayed on manager.",
  "上次记录的账号键不存在或已清理，已回到管理页": "Last active account no longer exists; returned to manager.",
  "HTTP 端点认证失败（401/403），请检查认证头与令牌": "HTTP endpoint auth failed (401/403). Check auth header and token.",
  "HTTP 端点认证失败（401/403）": "HTTP endpoint auth failed (401/403)",
  "远端尚无备份文件（404）": "No remote backup file found (404)",
  "远端 HTTP 备份内容为空": "Remote HTTP backup is empty",
  "远端 HTTP 备份体积超出限制": "Remote HTTP backup exceeds size limit",
  "HTTP 同步端点连接成功，已检测到远端加密备份": "HTTP sync endpoint connected; remote encrypted backup found",
  "HTTP 同步端点连通（远端尚无备份，可点击上传创建）": "HTTP sync endpoint reachable (no remote backup yet; click upload to create)",
  "Cloudflare 槽位访问口令不匹配（401/403）": "Cloudflare slot access token mismatch (401/403)",
  "Cloudflare 槽位尚无备份文件（404）": "No backup in Cloudflare slot (404)",
  "Cloudflare 槽位内容为空": "Cloudflare slot content is empty",
  "Cloudflare 槽位体积超出限制": "Cloudflare slot payload exceeds size limit",
  "同步包超过 Cloudflare Worker 大小上限": "Sync bundle exceeds Cloudflare Worker size limit",
  "GitHub Token 无效或缺少 gist 权限": "GitHub Token invalid or missing gist scope",
  "GitHub Token 无效或已过期": "GitHub Token invalid or expired",
  "GitHub 认证失败或缺少 gist 权限（401/403）": "GitHub auth failed or missing gist scope (401/403)",
  "GitHub Token 无效或无权读取该 Gist（401/403）": "GitHub Token invalid or cannot read Gist (401/403)",
  "找不到指定的 GitHub Gist（404）": "GitHub Gist not found (404)",
  "找不到指定的 Gist ID（404），可留空以便上传时自动创建私有 Gist": "Gist ID not found (404). Leave blank to auto-create a private Gist on upload.",
  "找不到指定的 Gist ID（404），请清空 Gist ID 以重新自动创建私有 Gist": "Gist ID not found (404). Clear Gist ID to auto-create a private Gist.",
  "尚未绑定 GitHub Gist ID，请先从源设备上传或填写已有 Gist ID": "GitHub Gist ID is not bound yet. Upload from source device first or enter an existing Gist ID.",
  "尚未绑定 GitHub Gist ID，请先在源设备上传或填写 Gist ID": "GitHub Gist ID is not bound yet. Upload from source device first or enter an existing Gist ID.",
  "请填写有效的 GitHub Token（需包含 gist 权限）": "Enter a valid GitHub Token (with gist scope)",
  "请填写 GitHub Token（需具备 gist 权限）": "Enter a GitHub Token (with gist scope)",
  "请填写 GitHub Token": "Enter a GitHub Token",
  "Cloudflare 槽位访问口令至少需要 8 个字符": "Cloudflare access token must be at least 8 characters",
  "Cloudflare 槽位名仅支持 1~64 位字母、数字、下划线或连字符": "Cloudflare slot ID supports 1–64 alphanumeric, _ or - chars only",
  "正在连接下载服务器...": "Connecting to download server…",
  "正在下载安装包...": "Downloading installer…",
  "正在校验安装包完整性...": "Verifying installer integrity…",
  "安装包 SHA-256 校验失败，请重试": "Installer SHA-256 verification failed. Please retry.",
  "更新包 SHA-256 校验失败，请重试": "Update package SHA-256 verification failed. Please retry.",
  "请先开启“允许安装未知来源应用”，开启后返回再次点击安装": "Enable \"Install unknown apps\" in settings, then return and tap Install again.",
  "已调起系统安装器，请按提示完成覆盖更新": "System installer opened. Follow prompts to update.",
  "已有更新任务正在进行中": "An update task is already in progress",
  "当前仓库尚未发布任何 GitHub Release 版本。": "No GitHub Release has been published yet.",
  "已下载更新包并打开文件": "Update downloaded and opened",
  "已启动安装程序，正在退出并完成替换...": "Installer launched, exiting to update…",
  "已在 Safari 打开新版 IPA 下载地址，下载后请通过自签工具覆盖安装": "Opened new IPA URL in Safari. Install via your sideloading tool.",
  "已打开 DMG 镜像，请将应用拖入 Applications 完成覆盖安装": "Opened DMG image. Drag the app into Applications to update.",
  "Cue 会话有效": "Cue session active",
  "Cue 用户登录态无效": "Cue session invalid",
  "Cue 未找到可用 Agent 会话": "No available Cue agent session found",
  "Cue Agent 返回错误": "Cue Agent returned an error",
  "Cue 未返回有效回复": "Cue did not return a valid reply",
  "ChatGPT Dot 鉴权已过期，请重新登录": "ChatGPT Dot auth expired. Please sign in again.",
  "ChatGPT 当前未登录，请重新授权登录": "ChatGPT is not signed in. Please authorize again.",
  "ChatGPT 触发风控验证，请切回网页端窗口手动完成验证": "ChatGPT triggered verification. Switch to web view to complete it.",
  "Hark 会话无效": "Hark session invalid",
  "Hark 未登录": "Hark is not signed in",
  "Hark 登录已过期": "Hark sign-in expired",
  "Muse 会话未登录": "Muse is not signed in",
  "Muse 登录已过期": "Muse sign-in expired",
  "Muse CVM 机密实例需走网页端": "Muse CVM instance requires web view",
  "Muse VM 暂未分配，回退 WebView": "Muse VM not ready; fell back to WebView",
  "小豆登录态已失效，请重新登录或导入 Cookie": "Xiaodou session expired. Sign in again or import cookies.",
  "小豆未返回有效文本内容": "Xiaodou returned empty text",
  "小豆流式回复失败": "Xiaodou stream reply failed",
  "缺少 Hark 登录 Cookie": "Missing Hark sign-in cookie",
  "缺少小豆（豆包）登录 Cookie": "Missing Xiaodou (Doubao) sign-in cookie",
  "所选代理池内没有可用节点（如已勾选订阅节点请先保存代理池）": "No available nodes in the selected proxy pool (save pool first if using subscription nodes)",
  "当前平台不支持内置 sing-box 二级链式代理测试": "Chained sing-box proxy testing is not supported on this platform",
  "仅账号管理页可以拉取云端同步": "Only Account Manager can pull cloud sync",
  "仅账号管理页可以生成云同步配置二维码": "Only Account Manager can generate cloud sync config QR",
  "仅账号管理页可以导入云同步配置": "Only Account Manager can import cloud sync config",
  "仅账号管理页可以保存云端同步配置": "Only Account Manager can save cloud sync config",
  "仅账号管理页可以测试云端连接": "Only Account Manager can test cloud connection",
  "仅账号管理页可以推送云端同步": "Only Account Manager can push cloud sync",
};

const BACKEND_PATTERN_RULES: ReadonlyArray<readonly [RegExp, (...args: string[]) => string]> = [
  [/^(.+?)\s*·\s*每日$/, (_, p) => `${tBackend(p)} · Daily`],
  [/^(.+?)\s*·\s*每月$/, (_, p) => `${tBackend(p)} · Monthly`],
  [/^(?:已使用|已用)\s*(\d+(?:\.\d+)?)%$/, (_, pct) => `Used ${pct}%`],
  [/^已用\s*(.+?)\s*\/\s*(.+)$/, (_, u, total) => `Used ${u} / ${total}`],
  [/^(\d+(?:\.\d+)?)%（剩余\s*(.+?)）$/, (_, pct, rem) => `${pct}% (${rem} left)`],
  [/^剩余\s*(\d+(?:\.\d+)?)%$/, (_, pct) => `${pct}% left`],
  [/^剩余(?:额度)?\s*(.+)$/, (_, rem) => `${rem} left`],
  [/^余\s*(.+?)\s*积分$/, (_, rem) => `${rem} credits left`],
  [/^余\s*(.+)$/, (_, rem) => `${rem} left`],
  [/^(.+?)\s*积分$/, (_, n) => `${n} credits`],
  [/^Credits 余额\s*(.+)$/, (_, bal) => `Credits: ${bal}`],
  [/^当前\s*(.+?)\s*\/\s*(.+)$/, (_, cur, max) => `${cur} / ${max}`],
  [/^今天\s*(.+?)\s*重置$/, (_, tm) => `Resets today ${tm}`],
  [/^明天\s*(.+?)\s*重置$/, (_, tm) => `Resets tomorrow ${tm}`],
  [/^(?:将在\s*)?(\d{4})年(\d{1,2})月(\d{1,2})日(?:\s*([0-9:]+))?\s*重置$/, (_, y, m, d, tm) => (tm ? `Resets ${y}-${m}-${d} ${tm}` : `Resets ${y}-${m}-${d}`)],
  [/^(?:将在\s*)?(\d{1,2})月(\d{1,2})日(?:\s*([0-9:]+))?\s*重置$/, (_, m, d, tm) => (tm ? `Resets ${m}/${d} ${tm}` : `Resets ${m}/${d}`)],
  [/^(?:每周限额将在|周限额重置时间[:：]?|将在)\s*(.+?)\s*重置$/, (_, val) => `Resets ${val}`],
  [/^(?:每周限额将在|周限额重置时间[:：]?|将在)\s*(.+)$/, (_, val) => `Resets ${val}`],
  [/^约\s*(\d+)\s*天后重置$/, (_, d) => `Resets in ~${d}d`],
  [/^约\s*(\d+)\s*小时\s*(\d+)\s*分\s*后重置$/, (_, h, m) => `Resets in ~${h}h ${m}m`],
  [/^约\s*(\d+)\s*小时后重置$/, (_, h) => `Resets in ~${h}h`],
  [/^约\s*(\d+)\s*分钟后重置$/, (_, m) => `Resets in ~${m}m`],
  [/^(.+?)\s*重置$/, (_, tm) => `Resets ${tm}`],
  [/^周期[:：]\s*(.+)$/, (_, period) => `Period: ${period}`],
  [/^有效期至\s*(.+)$/, (_, d) => `Valid until ${d}`],
  [/^(.+?)额度$/, (_, name) => `${tBackend(name)} quota`],
  [/^已开启自动同步（每\s*(\d+)\s*分钟\s*\/\s*登录变更即时触发）$/, (_, mins) => `Auto sync on (every ${mins} min / instant on sign-in)`],
  [/^已开启自动同步（每\s*(\d+)\s*分钟）$/, (_, mins) => `Auto sync on (every ${mins} min)`],
  [/^(启动|恢复)检查：本地已是最新$/, (_, phase) => `${phase === "启动" ? "Startup" : "Resume"} check: up to date`],
  [
    /^(启动|恢复)已自动合并（新增\s*(\d+)\s*\/\s*更新\s*(\d+)\s*账号(?:\s*\/\s*同步\s*(\d+)\s*登录态)?）$/,
    (_, phase, a, u, c) =>
      `${phase === "启动" ? "Startup" : "Resume"} auto-merged (+${a} added, ${u} updated${c ? `, ${c} sessions` : ""})`,
  ],
  [/^(启动|恢复)自动拉取跳过：(.*)$/, (_, phase, reason) => `${phase === "启动" ? "Startup" : "Resume"} auto-pull skipped: ${tBackend(reason)}`],
  [/^(启动|恢复)自动合并失败：(.*)$/, (_, phase, reason) => `${phase === "启动" ? "Startup" : "Resume"} auto-merge failed: ${tBackend(reason)}`],
  [
    /^同步完成：新增\s*(\d+)\s*个账号，更新\s*(\d+)\s*个账号，写入\s*(\d+)\s*个账号登录态(?:，(\d+)\s*个账号登录态写入失败（(.*)）)?$/,
    (_, a, u, c, failCnt, failErr) =>
      `Synced: +${a} added, ${u} updated, ${c} sessions written${failCnt ? `, ${failCnt} failed (${tBackend(failErr || "")})` : ""}`,
  ],
  [/^自动(上传|加密|解密|同步打包)失败：(.*)$/, (_, kind, reason) => {
    const map: Record<string, string> = { "上传": "upload", "加密": "encryption", "解密": "decryption", "同步打包": "packaging" };
    return `Auto-${map[kind] ?? "sync"} failed: ${tBackend(reason)}`;
  }],
  [/^已同步 Cue Agent\/角色列表（共\s*(\d+)\s*个）$/, (_, count) => `Synced Cue roles (${count} total)`],
  [/^已为「(.+?)」开启原生轻量单聊，已释放网页视图$/, (_, alias) => `Enabled lightweight chat for "${alias}" and released webview`],
  [/^已将「(.+?)」切换回网页端模式$/, (_, alias) => `Switched "${alias}" back to web view`],
  [/^已切换 Cue 角色：(.+)$/, (_, name) => `Switched Cue role: ${name}`],
  [/^已切换到话题：(.+)$/, (_, title) => `Switched topic: ${title}`],
  [/^已归档并开启新的\s*(.+?)\s*对话$/, (_, name) => `Archived and started a new ${tBackend(name)} chat`],
  [/^已添加自定义隔离站点「(.+?)」$/, (_, name) => `Added custom site "${name}"`],
  [/^已删除自定义站点「(.+?)」$/, (_, name) => `Deleted custom site "${name}"`],
  [/^已导出对话记录至下载目录：(.+)$/, (_, file) => `Exported chat to Downloads: ${file}`],
  [/^已导出抓包诊断（(\d+)\s*条请求\/帧，(\d+)\s*条脚本线索）：(.+)$/, (_, r, s, p) => `Exported diagnostics (${r} requests/frames, ${s} script hints): ${p}`],
  [/^Cloudflare 槽位 \[(.+?)\] 连接成功，已检测到云端备份$/, (_, slot) => `Connected to Cloudflare slot [${slot}]; remote backup found`],
  [/^Cloudflare 槽位 \[(.+?)\] 可用（尚无数据，上传后将自动绑定此口令）$/, (_, slot) => `Cloudflare slot [${slot}] ready (empty; first upload binds this token)`],
  [/^GitHub Gist 连接成功，已检测到文件\s*(.+)$/, (_, file) => `Connected to GitHub Gist; found file ${file}`],
  [/^GitHub Gist 连接成功（尚未包含\s*(.+?)，上传后将写入）$/, (_, file) => `Connected to GitHub Gist (${file} not found yet; will create on upload)`],
  [/^GitHub Token 验证通过（(.+?)），首次上传将自动创建私有 Gist$/, (_, login) => `GitHub Token verified (${login}); first upload will create a private Gist`],
  [/^(打开独立会话页面失败|连接云同步服务失败|页面加载失败|OpenAI 授权失败|拉起系统浏览器完成 Google 授权失败|提交账号记录写盘失败|下载更新包失败|网络请求失败|拉取交流群配置失败|加密上传失败|上传到 Cloudflare 槽位失败|上传到 GitHub Gist 失败|上传到 HTTP 端点失败|从 GitHub Gist 拉取失败|从 Cloudflare 槽位拉取失败|从 HTTP 端点拉取失败)[:：]?\s*(.*)$/, (_, prefix, rest) => {
    const labelMap: Record<string, string> = {
      "打开独立会话页面失败": "Failed to open session",
      "连接云同步服务失败": "Cloud sync connection failed",
      "页面加载失败": "Page load failed",
      "OpenAI 授权失败": "OpenAI auth failed",
      "拉起系统浏览器完成 Google 授权失败": "Failed to open system browser for Google sign-in",
      "提交账号记录写盘失败": "Failed to save account record",
      "下载更新包失败": "Failed to download update",
      "网络请求失败": "Network request failed",
      "拉取交流群配置失败": "Failed to fetch community info",
      "加密上传失败": "Encrypted upload failed",
      "上传到 Cloudflare 槽位失败": "Cloudflare upload failed",
      "上传到 GitHub Gist 失败": "GitHub Gist upload failed",
      "上传到 HTTP 端点失败": "HTTP endpoint upload failed",
      "从 GitHub Gist 拉取失败": "GitHub Gist pull failed",
      "从 Cloudflare 槽位拉取失败": "Cloudflare pull failed",
      "从 HTTP 端点拉取失败": "HTTP endpoint pull failed",
    };
    const head = labelMap[prefix] ?? "Operation failed";
    return rest ? `${head}: ${tBackend(rest)}` : head;
  }],
  [/^(?:ChatGPT|Cue) 登录已失效 \(HTTP (\d+)\)$/, (_, code) => `Sign-in expired (HTTP ${code})`],
  [/^小豆(?:会话|登录态)已失效\s*\(([^)]+)\)$/, (_, code) => `Xiaodou session expired (${code})`],
  [/^(.+?)（HTTP\s*(\d+)）$/, (_, msg, code) => `${tBackend(msg)} (HTTP ${code})`],
  [/^(.+?)\s*\(HTTP\s*(\d+)\)$/, (_, msg, code) => `${tBackend(msg)} (HTTP ${code})`],
];

const BACKEND_PATTERN_RULES_ID: ReadonlyArray<readonly [RegExp, (...args: string[]) => string]> = [
  [/^(.+?)\s*·\s*每日$/, (_, p) => `${tBackend(p)} · Harian`],
  [/^(.+?)\s*·\s*每月$/, (_, p) => `${tBackend(p)} · Bulanan`],
  [/^(?:已使用|已用)\s*(\d+(?:\.\d+)?)%$/, (_, pct) => `Terpakai ${pct}%`],
  [/^已用\s*(.+?)\s*\/\s*(.+)$/, (_, u, total) => `Terpakai ${u} / ${total}`],
  [/^(\d+(?:\.\d+)?)%（剩余\s*(.+?)）$/, (_, pct, rem) => `${pct}% (sisa ${rem})`],
  [/^剩余\s*(\d+(?:\.\d+)?)%$/, (_, pct) => `Sisa ${pct}%`],
  [/^剩余(?:额度)?\s*(.+)$/, (_, rem) => `Sisa ${rem}`],
  [/^余\s*(.+?)\s*积分$/, (_, rem) => `Sisa ${rem} kredit`],
  [/^余\s*(.+)$/, (_, rem) => `Sisa ${rem}`],
  [/^(.+?)\s*积分$/, (_, n) => `${n} kredit`],
  [/^Credits 余额\s*(.+)$/, (_, bal) => `Credits: ${bal}`],
  [/^当前\s*(.+?)\s*\/\s*(.+)$/, (_, cur, max) => `${cur} / ${max}`],
  [/^今天\s*(.+?)\s*重置$/, (_, tm) => `Reset hari ini ${tm}`],
  [/^明天\s*(.+?)\s*重置$/, (_, tm) => `Reset besok ${tm}`],
  [/^(?:将在\s*)?(\d{4})年(\d{1,2})月(\d{1,2})日(?:\s*([0-9:]+))?\s*重置$/, (_, y, m, d, tm) => (tm ? `Reset ${d}/${m}/${y} ${tm}` : `Reset ${d}/${m}/${y}`)],
  [/^(?:将在\s*)?(\d{1,2})月(\d{1,2})日(?:\s*([0-9:]+))?\s*重置$/, (_, m, d, tm) => (tm ? `Reset ${d}/${m} ${tm}` : `Reset ${d}/${m}`)],
  [/^(?:每周限额将在|周限额重置时间[:：]?|将在)\s*(.+?)\s*重置$/, (_, val) => `Reset ${val}`],
  [/^(?:每周限额将在|周限额重置时间[:：]?|将在)\s*(.+)$/, (_, val) => `Reset ${val}`],
  [/^约\s*(\d+)\s*天后重置$/, (_, d) => `Reset dalam ~${d} hari`],
  [/^约\s*(\d+)\s*小时\s*(\d+)\s*分\s*后重置$/, (_, h, m) => `Reset dalam ~${h}j ${m}m`],
  [/^约\s*(\d+)\s*小时后重置$/, (_, h) => `Reset dalam ~${h} jam`],
  [/^约\s*(\d+)\s*分钟后重置$/, (_, m) => `Reset dalam ~${m} mnt`],
  [/^(.+?)\s*重置$/, (_, tm) => `Reset ${tm}`],
  [/^周期[:：]\s*(.+)$/, (_, period) => `Periode: ${period}`],
  [/^有效期至\s*(.+)$/, (_, d) => `Berlaku s.d. ${d}`],
  [/^(.+?)额度$/, (_, name) => `Kuota ${tBackend(name)}`],
  [/^已开启自动同步（每\s*(\d+)\s*分钟\s*\/\s*登录变更即时触发）$/, (_, mins) => `Sinkron otomatis aktif (tiap ${mins} mnt / langsung saat masuk)`],
  [/^已开启自动同步（每\s*(\d+)\s*分钟）$/, (_, mins) => `Sinkron otomatis aktif (tiap ${mins} mnt)`],
  [/^(启动|恢复)检查：本地已是最新$/, (_, phase) => `Pemeriksaan ${phase === "启动" ? "awal" : "lanjut"}: sudah terbaru`],
  [
    /^(启动|恢复)已自动合并（新增\s*(\d+)\s*\/\s*更新\s*(\d+)\s*账号(?:\s*\/\s*同步\s*(\d+)\s*登录态)?）$/,
    (_, phase, a, u, c) =>
      `Gabung otomatis ${phase === "启动" ? "awal" : "lanjut"} (+${a} ditambah, ${u} diperbarui${c ? `, ${c} sesi` : ""})`,
  ],
  [/^(启动|恢复)自动拉取跳过：(.*)$/, (_, phase, reason) => `Tarik otomatis ${phase === "启动" ? "awal" : "lanjut"} dilewati: ${tBackend(reason)}`],
  [/^(启动|恢复)自动合并失败：(.*)$/, (_, phase, reason) => `Gabung otomatis ${phase === "启动" ? "awal" : "lanjut"} gagal: ${tBackend(reason)}`],
  [
    /^同步完成：新增\s*(\d+)\s*个账号，更新\s*(\d+)\s*个账号，写入\s*(\d+)\s*个账号登录态(?:，(\d+)\s*个账号登录态写入失败（(.*)）)?$/,
    (_, a, u, c, failCnt, failErr) =>
      `Sinkron selesai: +${a} ditambah, ${u} diperbarui, ${c} sesi ditulis${failCnt ? `, ${failCnt} gagal (${tBackend(failErr || "")})` : ""}`,
  ],
  [/^自动(上传|加密|解密|同步打包)失败：(.*)$/, (_, kind, reason) => {
    const map: Record<string, string> = { "上传": "unggah", "加密": "enkripsi", "解密": "dekripsi", "同步打包": "pengemasan" };
    return `Gagal ${map[kind] ?? "sinkron"} otomatis: ${tBackend(reason)}`;
  }],
  [/^已同步 Cue Agent\/角色列表（共\s*(\d+)\s*个）$/, (_, count) => `Peran Cue disinkronkan (total ${count})`],
  [/^已为「(.+?)」开启原生轻量单聊，已释放网页视图$/, (_, alias) => `Obrolan ringan diaktifkan untuk "${alias}" dan WebView dilepas`],
  [/^已将「(.+?)」切换回网页端模式$/, (_, alias) => `"${alias}" dikembalikan ke tampilan web`],
  [/^已切换 Cue 角色：(.+)$/, (_, name) => `Peran Cue dialihkan: ${name}`],
  [/^已切换到话题：(.+)$/, (_, title) => `Topik dialihkan: ${title}`],
  [/^已归档并开启新的\s*(.+?)\s*对话$/, (_, name) => `Diarsipkan dan memulai obrolan ${tBackend(name)} baru`],
  [/^已添加自定义隔离站点「(.+?)」$/, (_, name) => `Situs kustom "${name}" ditambahkan`],
  [/^已删除自定义站点「(.+?)」$/, (_, name) => `Situs kustom "${name}" dihapus`],
  [/^已导出对话记录至下载目录：(.+)$/, (_, file) => `Obrolan diekspor ke Unduhan: ${file}`],
  [/^已导出抓包诊断（(\d+)\s*条请求\/帧，(\d+)\s*条脚本线索）：(.+)$/, (_, r, s, p) => `Diagnostik diekspor (${r} request/frame, ${s} entri skrip): ${p}`],
  [/^Cloudflare 槽位 \[(.+?)\] 连接成功，已检测到云端备份$/, (_, slot) => `Terhubung ke slot Cloudflare [${slot}]; cadangan cloud ditemukan`],
  [/^Cloudflare 槽位 \[(.+?)\] 可用（尚无数据，上传后将自动绑定此口令）$/, (_, slot) => `Slot Cloudflare [${slot}] siap (kosong; unggahan pertama akan menautkan token ini)`],
  [/^GitHub Gist 连接成功，已检测到文件\s*(.+)$/, (_, file) => `Terhubung ke GitHub Gist; ditemukan file ${file}`],
  [/^GitHub Gist 连接成功（尚未包含\s*(.+?)，上传后将写入）$/, (_, file) => `Terhubung ke GitHub Gist (${file} belum ada; akan dibuat saat unggah)`],
  [/^GitHub Token 验证通过（(.+?)），首次上传将自动创建私有 Gist$/, (_, login) => `Token GitHub terverifikasi (${login}); unggahan pertama akan membuat Gist pribadi`],
  [/^(打开独立会话页面失败|连接云同步服务失败|页面加载失败|OpenAI 授权失败|拉起系统浏览器完成 Google 授权失败|提交账号记录写盘失败|下载更新包失败|网络请求失败|拉取交流群配置失败|加密上传失败|上传到 Cloudflare 槽位失败|上传到 GitHub Gist 失败|上传到 HTTP 端点失败|从 GitHub Gist 拉取失败|从 Cloudflare 槽位拉取失败|从 HTTP 端点拉取失败)[:：]?\s*(.*)$/, (_, prefix, rest) => {
    const labelMap: Record<string, string> = {
      "打开独立会话页面失败": "Gagal membuka sesi",
      "连接云同步服务失败": "Koneksi sinkron cloud gagal",
      "页面加载失败": "Gagal memuat halaman",
      "OpenAI 授权失败": "Otorisasi OpenAI gagal",
      "拉起系统浏览器完成 Google 授权失败": "Gagal membuka browser sistem untuk login Google",
      "提交账号记录写盘失败": "Gagal menyimpan data akun",
      "下载更新包失败": "Gagal mengunduh pembaruan",
      "网络请求失败": "Permintaan jaringan gagal",
      "拉取交流群配置失败": "Gagal memuat info komunitas",
      "加密上传失败": "Unggahan terenkripsi gagal",
      "上传到 Cloudflare 槽位失败": "Unggah ke Cloudflare gagal",
      "上传到 GitHub Gist 失败": "Unggah ke GitHub Gist gagal",
      "上传到 HTTP 端点失败": "Unggah ke endpoint HTTP gagal",
      "从 GitHub Gist 拉取失败": "Unduh dari GitHub Gist gagal",
      "从 Cloudflare 槽位拉取失败": "Unduh dari Cloudflare gagal",
      "从 HTTP 端点拉取失败": "Unduh dari endpoint HTTP gagal",
    };
    const head = labelMap[prefix] ?? "Operasi gagal";
    return rest ? `${head}: ${tBackend(rest)}` : head;
  }],
  [/^(?:ChatGPT|Cue) 登录已失效 \(HTTP (\d+)\)$/, (_, code) => `Sesi masuk kedaluwarsa (HTTP ${code})`],
  [/^小豆(?:会话|登录态)已失效\s*\(([^)]+)\)$/, (_, code) => `Sesi Xiaodou kedaluwarsa (${code})`],
  [/^Dot 接口 (.+?) 返回 HTTP (\d+)(?:[:：]\s*(.*))?$/, (_, path, code, detail) => {
    if (code === "404" && path.startsWith("/tbo")) {
      return "Akun OpenAI ini belum memiliki akses fitur ChatGPT Dot (endpoint /tbo HTTP 404). Gunakan akun yang mendukung Dot, atau tambahkan ChatGPT biasa lewat Situs Kustom / OpenAI API.";
    }
    return detail ? `Endpoint Dot ${path} mengembalikan HTTP ${code}: ${detail}` : `Endpoint Dot ${path} mengembalikan HTTP ${code}`;
  }],
  [/^(.+?) 接口 (.+?) 返回 HTTP (\d+)(?:[:：]\s*(.*))?$/, (_, svc, path, code, detail) => (detail ? `Endpoint ${svc} ${path} mengembalikan HTTP ${code}: ${detail}` : `Endpoint ${svc} ${path} mengembalikan HTTP ${code}`)],
  [/^(.+?)（HTTP\s*(\d+)）$/, (_, msg, code) => `${tBackend(msg)} (HTTP ${code})`],
  [/^(.+?)\s*\(HTTP\s*(\d+)\)$/, (_, msg, code) => `${tBackend(msg)} (HTTP ${code})`],
];

function sanitizeRemainingCjkForIndonesian(text: string): string {
  if (!CJK_RE.test(text)) return text;
  const httpMatch = text.match(/HTTP\s*(\d{3})/i);
  const asciiParts = text
    .replace(/[\u4e00-\u9fff\u3000-\u303f\uff00-\uffef]+/g, " ")
    .replace(/\s+/g, " ")
    .replace(/^[:：,，.。;；\-\s]+|[:：,，.。;；\-\s]+$/g, "")
    .trim();
  if (asciiParts && /[A-Za-z0-9]/.test(asciiParts)) {
    return `Terjadi galat pada layanan (${asciiParts})`;
  }
  if (httpMatch) {
    return `Terjadi galat pada layanan (HTTP ${httpMatch[1]}).`;
  }
  return "Terjadi galat pada layanan. Silakan coba lagi atau periksa status akun dan koneksi Anda.";
}

export function tBackend(source: string): string {
  if (language === "zh-CN" || !source || !CJK_RE.test(source)) {
    return source;
  }
  const trimmed = source.trim();
  if (language === "id") {
    if (Object.hasOwn(idTranslations, trimmed)) {
      return idTranslations[trimmed];
    }
    if (Object.hasOwn(BACKEND_EXACT_ID, trimmed)) {
      return BACKEND_EXACT_ID[trimmed];
    }
    for (const [re, formatter] of BACKEND_PATTERN_RULES_ID) {
      const match = trimmed.match(re);
      if (match) {
        return sanitizeRemainingCjkForIndonesian(formatter(...match));
      }
    }
    return sanitizeRemainingCjkForIndonesian(trimmed);
  }
  if (Object.hasOwn(enTranslations, trimmed)) {
    return enTranslations[trimmed];
  }
  if (Object.hasOwn(BACKEND_EXACT_EN, trimmed)) {
    return BACKEND_EXACT_EN[trimmed];
  }
  for (const [re, formatter] of BACKEND_PATTERN_RULES) {
    const match = trimmed.match(re);
    if (match) {
      return formatter(...match);
    }
  }
  return source;
}

export function tError(err: unknown): string {
  return tBackend(String(err));
}
