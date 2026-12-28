<p align="center">
  <img src="assets/rgbit.png" alt="RGBit Icon" width="112" />
</p>

<h1 align="center">RGBit</h1>

<p align="center">
  <strong>One lightweight native Rust app for every RGB light, peripheral, macro, and fan on your Windows PC — zero vendor bloatware, zero accounts, 100% offline</strong>
</p>

<p align="center">
  <a href="https://www.jsxcreatives.com"><img src="assets/jsx-creatives-logo.png" alt="JSX Creatives" height="36" /></a>
</p>

<p align="center">
  <a href="https://github.com/jokwa135/RGBit/releases/latest"><img src="https://img.shields.io/github/v/release/jokwa135/RGBit?style=flat-square&color=111111" alt="Latest Release" /></a>
  <img src="https://img.shields.io/badge/Platform-Windows%2010%2F11%20x64-0078D6?style=flat-square&logo=windows" alt="Windows 10/11 x64" />
  <a href="COPYING-GPL3"><img src="https://img.shields.io/badge/License-GPL--3.0-blue?style=flat-square" alt="GPL-3.0 License" /></a>
  <a href="https://buymeacoffee.com/jokwa135"><img src="https://img.shields.io/badge/Buy_Me_a_Coffee-FFDD00?style=flat-square&logo=buymeacoffee&logoColor=black" alt="Buy Me a Coffee" /></a>
</p>

<p align="center">
  <img src="docs/screenshots/lighting.png" alt="RGBit Lighting Workspace" width="760" />
</p>

**RGBit** replaces bloated vendor RGB suites with one fast, offline native Windows controller for motherboard lighting, RAM, GPUs, keyboards, mice, headsets, LED strips, macros, and cooling curves.

## More Views

<table>
  <tr>
    <td align="center" width="50%">
      <img src="docs/screenshots/lighting-light.png" alt="RGBit Lighting (Light Mode)" /><br />
      <sub>Lighting (Light Mode)</sub>
    </td>
    <td align="center" width="50%">
      <img src="docs/screenshots/cooling.png" alt="RGBit Cooling & Fan Curves" /><br />
      <sub>Cooling &amp; Live Fan Curves</sub>
    </td>
  </tr>
  <tr>
    <td align="center" width="50%">
      <img src="docs/screenshots/devices.png" alt="RGBit Devices & Discovery Hub" /><br />
      <sub>Devices &amp; Multi-Protocol Discovery</sub>
    </td>
    <td align="center" width="50%">
      <img src="docs/screenshots/macros.png" alt="RGBit Macro Studio" /><br />
      <sub>Macro Studio</sub>
    </td>
  </tr>
</table>

<p align="center">
  <img src="docs/screenshots/about.png" alt="RGBit About Page" width="540" /><br />
  <sub>About</sub>
</p>

## Highlights

- **Zero Vendor Bloatware**: Replaces gigabytes of background RGB services with one native Rust binary, offline embedded UI, pure carbon dark & studio light themes, and custom `GoldmanUI` typography.
- **Universal Lighting & Live Sync**: Shared or per-device effects (Static, Breathing, Color Cycle, Rainbow, Starry Night, Comet, Flash & Dash, Strobing, Fade), master & per-device brightness, per-key keyboard painting, 24-segment strip painter, plus opt-in Audio Pulse, Audio Spectrum, Screen Ambient, and CPU/GPU Thermal Live Sync.
- **16-Protocol Standalone Discovery & Custom Wiring**: Built-in **Devices -> Discover & Wire** scans USB, Windows Dynamic Lighting, WLED, Govee, LIFX, Yeelight, Art-Net DMX, sACN, Bluetooth LE strips, and Serial COM ports, with 16 one-click wiring presets, custom USB packet templates, and JSON setup bundle import/export.
- **Peripherals & Macro Studio**: Native USB control for keyboards, mice, and headsets — DPI stages, polling rate, debounce, lift-off, battery & sleep, key remaps, and a live 60-step macro recorder/binder.
- **Safe Cooling & Thermal Monitoring**: Motherboard Super I/O fan sensors and NVIDIA multi-GPU temperature & drag-to-edit fan curves with safety floors, overheat 100% failsafe, and automatic startup-state restoration on exit.
- **Custom Device Identity**: Rename any device, upload your own device photos (`PNG`, `JPG`, `WebP`, `SVG`), toggle brand marks or compact lightbar tiles, and switch profiles in one click.
- **Companion IR Remote (`rgbit-ir.exe`)**: Separate non-elevated sound-card infrared remote app for learning, importing (NEC / Pronto), and transmitting 38 kHz IR signals.

## ISLEit Integration

RGBit integrates out of the box with **[ISLEit](https://github.com/jokwa135/isleit)** — zero configuration required:

- **Auto-Registration**: Registers RGBit via local JSON-RPC 2.0 (`isleit.registerPlugin`) and writes `%LOCALAPPDATA%\ISLEit\plugins\rgbit.json` with your active RGB accent color.
- **Live Island Card**: Pushes live lighting effect, active profile, and CPU/GPU temperatures to ISLEit (`isleit.pushWidget`), updating automatically as lighting or thermals change.
- **Instant Profile & Mode Toasts**: Fires Dynamic Island toasts (`isleit.toast`) whenever you switch lighting profiles, scenes, or live sync modes, and cleans up its card on exit (`isleit.removeWidget`).

## Download & Install

Grab the latest release from [GitHub Releases](https://github.com/jokwa135/RGBit/releases):

- **Windows Installer (`RGBit-1.0.1-windows-x64-setup.exe`)**: Installs RGBit and RGBit Remote into `Program Files\RGBit`, creates Start Menu / optional Desktop shortcuts, and optionally enables logon autostart.
- **Portable Archive (`RGBit-1.0.1-windows-x64-portable.zip`)**: Extract anywhere and run `rgbit.exe` — keeps `config.json`, `device-images/`, and logs beside the executable.

> Motherboard, RAM, and Super I/O fan access uses the signed [PawnIO](https://pawnio.eu/) driver (runtime modules included in both the installer and portable archive). Close competing RGB or fan controllers before running RGBit.

## Building & Testing

Requires Rust (stable MSVC toolchain on Windows) and WebView2 Runtime (preinstalled on Windows 10/11).

```powershell
# Lint & unit tests (non-elevated, simulated hardware)
$env:RGBAPP_NO_MANIFEST = "1"
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace -- --test-threads=1

# Release build (embeds administrator manifest)
Remove-Item Env:RGBAPP_NO_MANIFEST -ErrorAction SilentlyContinue
cargo build --workspace --release

# Build Windows x64 Setup EXE + Portable ZIP + SHA256SUMS (Inno Setup 6)
powershell -ExecutionPolicy Bypass -File installer\build-release.ps1 -Version "1.0.1"
```

## License

RGBit is licensed under **GPL-3.0-only** ([COPYING-GPL3](COPYING-GPL3)). RGBit Remote (`ir-remote`) is licensed under **GPL-2.0-or-later** ([LICENSE](LICENSE)). See [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) for font and protocol attributions.

## Support

RGBit is free and open-source, built by [JSX Creatives](https://www.jsxcreatives.com). If it replaced your vendor bloatware, you can support development on [Buy Me a Coffee](https://buymeacoffee.com/jokwa135).
