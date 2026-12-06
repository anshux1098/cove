# Rune Island

A native **Windows Dynamic Island** written 100% in Rust using the [Rune](https://github.com/anomalyco/rune) GPU UI framework (`wgpu` + SDF quads + 120Hz analytic springs).

## Features

- **Native Transparent Overlay**: Floats top-center on your primary monitor (`OverlayInput::Regions` click-through outside the pill, `KeyPolicy::None` non-activating so it never steals focus from your IDE or games, `accessory: true` so it stays off the taskbar).
- **AI Coding Agent Companion** (Claude Code, OpenCode, Codex, custom scripts):
  - Animated "Robo" mascot color-coded by live agent activity (`Thinking`, `Reading`, `Editing`, `Running`, `Done`, `Error`).
  - Local HTTP hook server on `http://127.0.0.1:47291` with live event feed and **blocking interactive Allow/Deny permission cards**.
- **Windows Media Controls (SMTC)**: Live track title, artist, source app, animated equalizer bars, and Play/Pause/Prev/Next controls for Spotify, YouTube, browsers, etc.
- **System HUD**: Live Windows battery percentage & charging status, memory usage, clock, and native master volume/mute controls (`IAudioEndpointVolume`).
- **Focus / Pomodoro Timer**: Built-in countdown timer with presets (`5m`, `15m`, `25m`, `45m`) and compact pill readout.

## Run

```powershell
cargo run --release
```

## Headless Snapshot Verification (Rune)

Render any scene directly to PNG without opening a window:

```powershell
cargo run -- --snap compact.png --scale 2 --scene compact
cargo run -- --snap approval.png --scale 2 --scene approval
cargo run -- --snap agent.png --scale 2 --scene expanded-agent
cargo run -- --snap media.png --scale 2 --scene expanded-media
```

## AI Agent Hook API (`http://127.0.0.1:47291`)

### Update live status

```powershell
.\hooks\claude-hook.ps1 -Mode event -Agent "Claude Code" -Status editing -Tool "Edit" -Detail "src/main.rs"
```

### Request interactive Allow/Deny approval (blocks until clicked)

```powershell
.\hooks\claude-hook.ps1 -Mode permission -Agent "Claude Code" -Tool "Bash" -Command "git push origin main"
```

### Send a transient toast

```powershell
.\hooks\claude-hook.ps1 -Mode notify -Agent "Build Finished" -Detail "0 errors, 12 tests passed"
```
