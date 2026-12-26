<div align="center">
  <img src="assets/rgbit.png" alt="RGBit" width="96" />
  <h1>RGBit</h1>
  <p><strong>Native Windows RGB lighting, peripheral, macro, and cooling controller.</strong><br/>
  Standalone multi-protocol device discovery, zero vendor bloatware, offline UI, and no account required.</p>

  <p>
    <a href="https://github.com/jokwa135/RGBit/releases"><img src="https://img.shields.io/github/v/release/jokwa135/RGBit?style=flat-square" alt="Latest Release" /></a>
    <img src="https://img.shields.io/badge/platform-Windows%20x64-0078D6?style=flat-square" alt="Windows x64" />
    <a href="COPYING-GPL3"><img src="https://img.shields.io/badge/license-GPL--3.0-blue?style=flat-square" alt="GPL-3.0" /></a>
    <a href="https://buymeacoffee.com/jokwa"><img src="https://img.shields.io/badge/Buy%20Me%20a%20Coffee-FFDD00?style=flat-square&logo=buy-me-a-coffee&logoColor=black" alt="Buy Me a Coffee" /></a>
  </p>
</div>

---

## Highlights

- **Universal Lighting & Live Sync**: Shared or per-device effects (Static, Breathing, Spectrum, Wave, Strobe, Starry Night, Comet, Flash & Dash), master brightness with headroom boost, per-key keyboard painting, 24-segment strip painter, plus opt-in Audio Pulse, Audio Band, Screen Ambient, and CPU/GPU Thermal Live Sync.
- **16-Protocol Standalone Discovery & Custom Wiring**: Built-in **Devices -> Discover** hub scans USB HID, Dynamic Lighting (LampArray), WLED, Govee, LIFX, Yeelight, Bluetooth LE strips, and Serial COM ports, plus 16 one-click wiring presets, custom USB HID packet templates, and shareable JSON setup bundles.
- **Peripherals & Macro Studio**: Native USB HID drivers for keyboards, mice, and headsets (DPI stages, polling rate, debounce, lift-off, battery & sleep, key remaps, and multi-step macro recording/binding).
- **Cooling & Thermal Monitoring**: Motherboard Super I/O fan sensors and NVIDIA multi-GPU temperature & fan curve control with safety floors, sensor-loss 100% fallback, and startup-state restoration on exit.
- **Custom Device Identity & Visuals**: Rename any device, toggle brand badges or 3D/silhouette visuals, upload your own device photos (`PNG`, `JPG`, `WebP`, `SVG`), and switch smoothly between pure dark and studio light themes.
- **Companion IR Controller (`rgbit-ir.exe`)**: Separate non-elevated sound-card infrared remote app for learning, importing (NEC / Pronto), and transmitting 38 kHz IR signals.

## Supported Hardware & Protocols

| Category | Protocols & Drivers |
|---|---|
| **Standard USB Lighting** | USB HID LampArray (`UsagePage 0x59` / Windows Dynamic Lighting compatible devices) |
| **USB Peripherals** | ASUS Aura HID (ROG Falchion Ace, ROG Gladius III Wireless, TUF H3 Wireless), Logitech G HID++ 2.0, Razer Chroma HID, Corsair iCUE HID, SteelSeries Prism HID, QMK / VIA OpenRGB HID |
| **Network (LAN / Wi-Fi)** | WLED (mDNS + UDP DDP), Govee LAN (multicast + UDP), LIFX LAN (UDP v2), Yeelight LAN (SSDP + JSON-RPC), Art-Net 4 (DMX UDP), sACN E1.31 (DMX multicast/unicast) |
| **Bluetooth & Serial** | BLE strips (ELK-BLEDOM, MELK, Triones / HappyLighting, MagicHome) and Serial Adalight (`COM` / Arduino / ESP32 / RP2040) |
| **Custom Hardware** | Custom USB HID VID/PID + hex packet template (`{r}`, `{g}`, `{b}`, `{br}`) with live test pulse |
| **Motherboard & RAM** | ENE Aura SMBus over AMD PIIX4 and Intel I801 via signed [PawnIO](https://pawnio.eu/) kernel driver |
| **GPU & Cooling** | NVIDIA multi-GPU NVAPI (full model names, ENE GPU I2C lighting, thermal & fan curves), ITE (`IT8655E`–`IT8792E`, PWM gated to verified chips) & Nuvoton (`NCT6775F`–`NCT6799D`, read-only monitoring) Super I/O |

> **Note:** Hardware detection and register readback do not guarantee physical LED or hub output on every third-party device. Close competing RGB or fan controllers before running RGBit.

## Installation

Download the latest release from [GitHub Releases](https://github.com/jokwa135/RGBit/releases):

- **Windows Installer (`RGBit-1.0.0-windows-x64-setup.exe`)**: Installs RGBit and RGBit Remote into `Program Files\RGBit`, creates Start Menu / optional Desktop shortcuts, and optionally registers logon autostart.
- **Portable Archive (`RGBit-1.0.0-windows-x64-portable.zip`)**: Extract anywhere and run `rgbit.exe`. Keeps `config.json`, `device-images/`, and logs beside the executable.

### Hardware Driver Requirements

- **Motherboard, RAM, and Super I/O fans**: Install the signed [PawnIO](https://pawnio.eu/) driver and keep `PawnIOLib.dll`, `SmbusPIIX4.bin`, and `LpcIO.bin` beside `rgbit.exe` (included in both the installer and portable zip).
- **Permissions & Storage**: `rgbit.exe` requests administrator elevation for SMBus/Super I/O access. Portable installs save settings beside the executable; non-elevated runs from read-only directories (such as `Program Files`) automatically fall back to `%APPDATA%\RGBit`.

## RGBit Remote (`rgbit-ir.exe`)

Launch `rgbit-ir.exe` directly or from **Settings -> Remote**. It runs without administrator privileges and stores buttons in `ir-config.json`.

- Supports learning via a 3-second recording or importing 38 kHz Pronto / NEC codes.
- Stereo float audio output at 48 kHz (dual back-to-back IR LEDs) or 96 kHz (direct 38 kHz carrier). Use only with an IR LED cable, never speakers or headphones.

```powershell
rgbit-ir.exe list
rgbit-ir.exe devices
rgbit-ir.exe output-info "Audio endpoint name"
rgbit-ir.exe validate "NEC 00 FF 45 BA"
rgbit-ir.exe send "Fan hub/Power" --dry-run
rgbit-ir.exe send "Fan hub/Power"
```

## Build & Verify

Requires Rust (stable MSVC toolchain on Windows) and WebView2 Runtime (preinstalled on Windows 10/11).

```powershell
# Lint (zero-warning gate)
$env:RGBAPP_NO_MANIFEST = "1"
cargo clippy --workspace --all-targets -- -D warnings

# Run unit & UI layout tests (non-elevated, hardware-safe)
cargo test --workspace -- --test-threads=1

# Release build (elevated admin manifest)
Remove-Item Env:RGBAPP_NO_MANIFEST -ErrorAction SilentlyContinue
cargo build --workspace --release

# Build Windows x64 Installer + Portable ZIP + SHA256SUMS (requires Inno Setup 6)
powershell -ExecutionPolicy Bypass -File installer\build-release.ps1 -Version "1.0.0" -OutDir ".\release-1.0.0"
```

> `RGBAPP_NO_MANIFEST=1` is strictly for non-elevated local testing and CI. Release builds must be compiled without it so the administrator manifest is embedded.

## License & Credits

- **RGBit** is distributed under the **GNU General Public License v3.0** ([COPYING-GPL3](COPYING-GPL3)), incorporating peripheral protocol knowledge adapted from [G-Helper](https://github.com/seerge/g-helper) (GPL-3.0).
- **RGBit Remote (`ir-remote`)** remains under **GPL-2.0-or-later** ([LICENSE](LICENSE)).
- Device protocol references derive from [OpenRGB](https://gitlab.com/CalcProgrammer1/OpenRGB); Super I/O register layouts follow [LibreHardwareMonitor](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor); low-level hardware access uses [PawnIO](https://pawnio.eu/).
- Bundled Geist and Geist Mono fonts are licensed under the SIL Open Font License (`assets/*-OFL.txt`).
