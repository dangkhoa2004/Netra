<div align="center">

<img src="src/assets/brand/netra-icon-128.png" alt="Netra" width="112" />

# Netra

**See what your apps are doing.**

A privacy-first monitor for Windows 11: which apps you actually use, for how long,
and what they do on the network.

[![Release](https://img.shields.io/github/v/release/dangkhoa2004/Netra?include_prereleases&label=release)](https://github.com/dangkhoa2004/Netra/releases)
[![License: MIT](https://img.shields.io/badge/license-MIT-8b5cf6)](LICENSE)
![Platform](https://img.shields.io/badge/platform-Windows%2011-0078d4)
![Built with Tauri](https://img.shields.io/badge/built%20with-Tauri%202-24c8db)

[Download](https://github.com/dangkhoa2004/Netra/releases/latest) · [Features](#features) · [Privacy](#privacy) · [Build from source](#build-from-source) · [Tiếng Việt](#tiếng-việt)

</div>

---

Netra runs quietly in the background and records **metadata only**: which window is in front,
how much each app sends and receives, and which addresses it connects to. Everything is stored
in one SQLite file on your own PC. There is no account, no cloud and no telemetry.

## Features

**Usage**

- Active screen time per application, based on the foreground window. Idle time (default 5 min
  without input), locked screen and sleep are **not** counted.
- Activity timeline, session history, daily / weekly / monthly trends and active hours.

**Network**

- **Default network and VPN, measured separately** from the network adapters, with no
  administrator rights. VPN traffic also passes through the default adapter (encrypted), so the
  two are shown side by side and never added up.
- **Per-app download / upload** (TCP and UDP) and live per-app speeds, after you grant Netra's
  collector permission to read Windows network events once (see [Permissions](#permissions)).
- Connections per app with remote address, port and state; search by IP, host name, port or app.
- **Honest host names**: names come from DNS lookups observed on this PC and are labelled
  "Observed DNS (this app)" or "(other app)" — never presented as "websites visited".
- Network map of apps → addresses → host names; inferred links are drawn dashed.

**Alerts and data**

- Local alerts for network spikes, heavy background traffic, daily usage limits and new
  remote addresses. Wording describes behaviour, never "malware".
- Retention settings, CSV / JSON export, online backup, restore with automatic rollback copy,
  and clear-data actions that always ask first.

**Desktop**

- Tray icon with today's summary, pause / resume, start at sign-in, close-to-tray, single
  instance.
- Frosted-glass interface, dark / light / system themes, five accent colours, optional
  Christmas theme.
- English, Tiếng Việt and 简体中文.

## Install

1. Download `Netra_x.y.z_x64-setup.exe` from the [latest release](https://github.com/dangkhoa2004/Netra/releases/latest).
2. Run it. It installs for your Windows user only and does not need administrator rights.
3. The installer is **not code-signed**, so Windows SmartScreen may warn you. Choose
   **More info → Run anyway** if you trust this download.

An `.msi` package is also published for managed deployments.

## Permissions

Windows only lets administrators read the network events that attribute bytes to individual
programs. Netra keeps the interface unprivileged and asks once for a narrow exception:

- When Netra starts and per-app measurement is not yet enabled, Windows shows a **UAC prompt**.
- If you approve, Netra registers a scheduled task (`\Netra\Collector`) that runs **only the
  collector** with that permission each time you sign in. The window itself always runs as a
  normal app.
- If you decline, usage time, connections and adapter (default / VPN) totals still work; per-app
  traffic and DNS evidence stay off, and Netra asks again next time it starts.
- You can disable it any time in **Settings → Monitoring**.

## Privacy

| Netra records | Netra never records |
|---|---|
| Foreground app and active time | Keystrokes, mouse movements or clicks |
| Executable name and path | Window titles, screenshots or screen contents |
| Bytes per app and per adapter | Packet contents, HTTPS data, URLs |
| Remote IP, port and TCP state | Passwords, messages, documents, clipboard |
| Host names looked up via Windows DNS | Browser history |

Data lives in `%LOCALAPPDATA%\Netra` (`netra.db`, logs, backups). Logs contain lifecycle events
and errors only — no app names, addresses or host names. Nothing leaves your computer unless you
export it.

## Known limitations

- Connections are sampled every 2 s, so very short-lived ones can be missed. UDP / QUIC
  destinations are not listed (byte counts still include them).
- DNS-over-HTTPS done inside a browser is invisible to Windows, so it produces no DNS evidence.
- Two different programs with the same file name are listed separately by path.
- The tray menu and alert texts are not yet translated.

## Build from source

**Requirements:** Windows 11, [Rust](https://rustup.rs) (stable, MSVC), [Node.js](https://nodejs.org) 20+,
[pnpm](https://pnpm.io), Visual Studio Build Tools (C++) and the WebView2 runtime.

```powershell
git clone https://github.com/dangkhoa2004/Netra.git
cd Netra
pnpm install
pnpm tauri dev      # run the app with hot reload
pnpm tauri build    # app and NSIS/MSI installers in the Cargo target folder (target/release/bundle by default)
```

Checks:

```powershell
pnpm typecheck
pnpm lint
pnpm test
cd src-tauri; cargo test --workspace
```

## Tech stack

| Layer     | Tools                                                                                   |
| --------- | --------------------------------------------------------------------------------------- |
| Desktop   | Tauri 2, Rust (Cargo workspace: telemetry, storage, collector)                          |
| Interface | React, TypeScript, Vite, Tailwind CSS 4, Radix UI, Lucide, Recharts                     |
| State     | TanStack Query, TanStack Table / Virtual, Zustand, React Router                         |
| Storage   | SQLite (migrations in `src-tauri/migrations`)                                           |
| Tests     | Vitest, `cargo test`                                                                    |

## Project layout

```
src/                         React UI (Tauri 2 frontend)
src-tauri/                   Tauri app and Cargo workspace root
src-tauri/crates/telemetry   Windows sources: foreground, idle, connections, adapters, ETW
src-tauri/crates/storage     SQLite storage, queries, retention, backup
src-tauri/crates/collector   background collector (netra-collector.exe), IPC, alerts
src-tauri/migrations         SQL migrations
scripts/                     build helpers (collector staging, brand assets)
```

## License

[MIT](LICENSE) © 2026 Cao Đăng Khoa

---

## Tiếng Việt

**Netra — Xem các ứng dụng đang làm gì.**

Netra là ứng dụng theo dõi cho Windows 11, đặt quyền riêng tư lên hàng đầu: bạn thực sự dùng ứng
dụng nào, trong bao lâu, và chúng làm gì trên mạng. Mọi dữ liệu nằm trong một file SQLite trên máy
của bạn — không tài khoản, không đám mây, không gửi dữ liệu đi đâu.

- **Thời gian sử dụng** theo cửa sổ đang dùng; không tính lúc rảnh, khoá máy hay sleep.
- **Mạng mặc định và VPN đo riêng**, không cần quyền admin; lưu lượng VPN đã nằm trong mạng mặc
  định nên hai số không cộng lại.
- **Tải xuống / tải lên theo từng ứng dụng** và tốc độ trực tiếp, sau khi cấp quyền một lần.
- **Kết nối** theo ứng dụng, tên miền ghi rõ là "DNS quan sát được", không bao giờ là "trang đã
  truy cập"; bản đồ mạng, tìm kiếm, cảnh báo, phân tích.
- **Quản lý dữ liệu**: thời gian lưu giữ, xuất CSV/JSON, sao lưu, khôi phục, xoá có xác nhận.
- Khay hệ thống, khởi động cùng Windows, giao diện kính mờ, sáng/tối, 3 ngôn ngữ.

**Cài đặt:** tải `Netra_x.y.z_x64-setup.exe` ở mục [Releases](https://github.com/dangkhoa2004/Netra/releases/latest)
và chạy (cài cho người dùng hiện tại, không cần admin). Bộ cài chưa được ký số nên SmartScreen có
thể cảnh báo — chọn **More info → Run anyway** nếu bạn tin nguồn tải.

**Quyền**: lần đầu mở, Windows sẽ hỏi (UAC) để collector của Netra đọc sự kiện mạng. Đồng ý một lần
để có lưu lượng theo ứng dụng; nếu không, thời gian sử dụng, kết nối và tổng mạng mặc định/VPN vẫn
hoạt động. Có thể tắt trong **Cài đặt → Giám sát**.

**Quyền riêng tư**: Netra không ghi phím bấm, nội dung màn hình, nội dung gói tin, URL hay
clipboard. Dữ liệu nằm ở `%LOCALAPPDATA%\Netra`.
