# Cove 2.0

A native **Windows Dynamic Island** built in pure Rust using [Rune](https://github.com/anomalyco/rune) (`wgpu` + SDF quads + 120Hz analytic springs).

## Highlights

- **4-Room Spatial UI (`Now · Dev · Drop · Control`)**: Docked top-edge hardware notch or floating pill, aligned Left, Center, or Right, with smooth spring morphing and click-through outside the bezel.
- **4 Cove Horizon Skins**:
  - **Pure Void** (`#000000`, cardless OLED, CPU ~9 MB RAM)
  - **Precision Studio** (Linear-style top-lit hairlines, CPU ~9 MB RAM)
  - **Dot-Matrix** (industrial matte grid + segmented VU bars + `#FF2E2E`, CPU ~9 MB RAM)
  - **Liquid Glass** (Windows 11 real-time frosted GPU blur + specular rim)
- **Media Stage & Synced Lyrics**: Vector sine-wave timeline scrubber, dominant-color rim glow, SMTC controls (Spotify, YouTube, browsers), and local `.lrc` caching with LRCLIB → Musixmatch → NetEase fallback.
- **Audio Switcher & Per-App Mixer**: Switch default output devices (Speakers, Headphones, Bluetooth) and adjust or mute individual app sessions via Windows Core Audio (`IAudioSessionManager2`).
- **System Controls**: Live Wi-Fi, Bluetooth, Brightness, Night Light, Power Plan (`Saver · Balanced · Performance`), CPU/RAM/Battery telemetry, Focus Timer, Scratchpad, and hardware OSD replacements (Volume, Brightness, Caps Lock, Mic Mute, Power).
- **OLE Copy/Move Drop Shelf & QR Drop**: Drag files onto the top edge to stage them, toggle **Copy** (keeps original) or **Move** (clears after drop), or share files/text to your phone over LAN with a live QR code.
- **Screen OCR & Color Picker**: Region OCR (`Alt+Shift+O`) and zoomed pixel color picker (`Alt+Shift+C`) that copy straight to clipboard.
- **AI Agent Command Center**: Native hooks for **Claude Code**, **OpenCode**, **Codex CLI**, and **Antigravity** over `http://127.0.0.1:47291`, with multi-session tracking, sound cues, and blocking **Allow / Deny** approval cards (`Alt+Shift+Y` / `N`).
- **`Alt+Space` Omnibar & Natural Reminders**: Launch apps, jump to `:port`, trigger OCR/color picker, or type reminders like `"review PR in 20m"` or `"call mom 6pm"`.
- **Unobtrusive Presence**: Automatically slims to a **3px filament** over maximized windows so browser tabs stay clickable, with **OLED Stealth** (`0px` until triggered) and fullscreen **Auto-Hide** or anti-cheat-safe micro telemetry (`CPU · MEM · Time`).
- **Pre-Call Mirror**: Lightweight webcam + mic-level check window that releases camera & mic immediately when closed.

## Shortcuts

| Shortcut | Action |
| --- | --- |
| `Alt + Space` | Open Omnibar (apps, `:port`, OCR, color, reminders) |
| `Alt + Shift + I` | Expand or collapse Cove |
| `Alt + Shift + M` | Toggle default microphone mute + Mic OSD |
| `Alt + Shift + Y` / `N` | Allow / Deny pending AI agent permission prompt |
| `Alt + Shift + O` | Screen OCR region capture |
| `Alt + Shift + C` | Zoomed Screen Color Picker (`HEX` / `RGB` / `HSL`) |
| `Right-Click Notch` | Open inline Quick Control Bar |

## Install & Portable Mode

- **Installer**: Run `Cove-Setup.exe` to install cleanly with Start Menu shortcut, uninstaller (`--uninstall`), and optional Windows startup.
- **Portable Mode**: Place an empty `data\` folder next to `cove.exe`. Cove stores `config.json`, `license.json`, `reminders.json`, and `scratchpad.json` inside `.\data\` instead of `%APPDATA%\Cove\`.
- **Settings & Diagnostics**: Open **Settings → License** for offline activation (`COVE-XXXX-XXXX-XXXX`, legacy `RUNE-XXXX-XXXX-XXXX`, or UUID keys), **Open Data Folder**, zero-PII **Copy Diagnostics**, and 2-click **Reset Defaults**.

## Privacy Pledge

- **100% local & zero telemetry**: Config, Shelf, Clipboard History, Reminders, Scratchpad, and AI Agent hooks stay on your PC.
- **No accounts, no cloud sync, no phone-home licensing**: Trial and key activation work completely offline.
- **Password-manager clipboard privacy**: Honors Windows privacy exclusion flags (`ExcludeClipboardContentFromMonitorProcessing` and `CanIncludeInClipboardHistory = 0`).

## Local Agent Hook API (`http://127.0.0.1:47291`)

- `GET /health` — Check whether the local hook server is online.
- `POST /event` — Send live agent status (`thinking`, `reading`, `editing`, `running`, `done`, `error`).
- `POST /permission` — Request an interactive Allow / Deny approval card (blocks until answered).
- `POST /notify` — Display a transient toast notification.

## Build & Verify

```powershell
cargo test
cargo build --bin cove
```

Headless snapshot verification:

```powershell
target\debug\cove.exe --scene cove-now --snap cove-now.png --scale 2
target\debug\cove.exe --settings --scene appearance --snap settings-appearance.png --scale 2
```
