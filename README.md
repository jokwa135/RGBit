# RGBit

Native Windows RGB lighting, peripheral, macro, and cooling controller with standalone multi-protocol device discovery and custom device wiring, plus the separate **RGBit Remote** infrared app. Offline WebView2 UI, profiles, zero external daemons, and no account.

## Hardware & Discovery

RGBit supports both built-in hardware drivers and universal standalone discovery via the **Devices -> Discover & Wire** hub:

| Transport / Driver | Support |
|---|---|
| USB HID LampArray (`UsagePage 0x59`) | Any Windows Dynamic Lighting compatible keyboard, mouse, strip, or accessory |
| Built-in ASUS USB HID | ROG Falchion Ace (`0B05:1A64`), ROG Gladius III Wireless (`0B05:197F`), TUF Gaming H3 Wireless (`0B05:1963`) |
| Network (LAN) | WLED (mDNS auto-discovery + UDP DDP realtime), Govee LAN (multicast discovery + UDP) |
| Bluetooth LE | ELK-BLEDOM, MELK, Triones / HappyLighting, MagicHome BLE light strips |
| Serial (USB-CDC) | Adalight COM port strips (Arduino, ESP32, RP2040) |
| Custom USB HID | User-wired VID/PID + hex packet template (`{r}`, `{g}`, `{b}`, `{br}`) with live test pulse |
| Motherboard & RAM (SMBus) | ENE Aura SMBus via PawnIO (real board name from BIOS registry) |
| GPU (I2C & Cooling) | NVIDIA NVAPI full GPU model name, ENE GPU I2C lighting, and GPU fan control |
| Motherboard Cooling | ITE Super I/O monitoring via PawnIO (editable fan labels; manual PWM gated to verified chips) |

Users can toggle **Show Brands** and **Peripheral Visuals** globally in Settings or Devices, and override any device's display name, brand, category, visual silhouette, or visibility.

Detection and register readback do not establish physical hub or lighting response.

## Lighting

The interface uses a light ceramic workspace, white controls and a compact ink navigation rail. Startup geometry is fitted to the current monitor's usable work area, including portrait displays and display scaling. The preferred controller size is 1040 by 720 logical points, with a smaller resize minimum where the work area permits. Narrow layouts reflow controls instead of hiding them beyond the window. Long pages have visible, non-floating scrollbars when scrolling is needed.

Select a device on the setup canvas or below it. Memory modules are grouped. Devices can follow the shared effect or use independent effects. The keyboard also supports per-key painting and correction. The motherboard inspector exposes both RGB headers with independent names and settings.

Master brightness is at the top of Lighting. **100% preserves previous output**. The lower range dims; 100-200% boosts available colour headroom without changing hue. A colour already at its channel limit cannot get brighter without changing hue. This does not increase electrical power. Device trims independently reduce output. Boost precedes the breathing envelope so breathing is preserved.

The canvas shows commanded colours, not measured LEDs. Preview mode uses labelled synthetic devices without hardware access. Reduced motion stops the on-screen animation, not the physical effect.

A 12V header cannot identify connected light names, counts or presence. A splitter shares one colour signal. A proprietary hub can require external-sync mode; its physical response remains a separate verification boundary.

## Peripheral controls (development)

The Peripherals page adds Falchion native Reactive, Ripple, Starry Night, Quicksand, Current and Rain Drop effects, two-color/background controls, and Gladius Reactive, Comet, battery-state lighting, direction and independent supported zone effects. Native lighting changes are transient and do not write flash; shared lighting can replace them.

Input controls target one key or button at a time. The mouse editor lists all eight slots with named current bindings, mouse actions, keyboard keys (including F13–F24), and Disabled. Read current device settings before applying. Apply compares the displayed profile and all eight bindings with fresh reads, saves a durable original-state backup, rechecks, changes only the selected slot, and verifies all bindings before and after flash save. Left click must remain on at least one slot. Restore previous restores the last UI button edit for the same device and profile only if every binding still matches that edit. Immutable backups are kept in `mouse-binding-backups` beside the executable, including after restore. Failed acknowledgements report uncertainty without automatic retry or rollback.

Battery & sleep shows the last read battery level, charging state and sleep interval, with an explicit Apply for sleep and low-battery warning settings. Unavailable optional sensor or lighting queries do not hide readable bindings or battery data. Additional mouse controls include onboard profiles, four DPI stages, polling, angle snapping, debounce and lift-off. Changing lift-off also resets surface calibration and requires an explicit acknowledgement.

Keyboard controls provide all 67 remappable physical keys (Fn is firmware-controlled), function/navigation/media destinations, preset shortcuts, custom combinations of up to four distinct keys, and four application-launch slots. Keyboard bindings cannot be read back, so an acknowledgement is not proof of a working key; Restore selected key to itself resets only that key. Application paths are saved, but listeners require explicit enablement each run and accept executable paths, not shell commands.

Live lighting is opt-in per selected peripheral: audio pulse, audio band color, primary-display ambient sampling, and CPU-temperature color with adjustable thresholds. It uses output loopback, not microphone input, and records nothing. Stop or Lights off releases the input. These modes require RGBit to remain running. They are not yet available across motherboard/RAM/GPU in this development pass.

Read-only checks on 2026-11-07 succeeded for both profiles, all eight Gladius bindings, battery/sleep, sensor settings and all three mouse lighting zones. Mouse lighting replies do not echo the requested zone selector; matching now follows G-Helper's command-only header rule. The earlier general firmware rejection was not reproduced. No input, power or lighting settings were written during verification. Physical input behavior, setting persistence and visible native lighting effects remain unverified.

To set the non-Enter thumb button from the UI, open the new `target\release\rgbit.exe`, select Peripherals (the lower keyboard icon), choose ROG Gladius III Wireless, then click Read current device settings. In Mouse buttons select whichever of Slot 3 Side back or Slot 4 Side forward does not show Enter. Choose F13 in New binding and click Apply selected button. On 2026-11-07, Slot 3 already read Enter and Slot 4 already read F13, so no change was needed. Restore previous applies only to changes made by this UI, not the separate CLI backup below.

### Gladius thumb button for Howl push-to-talk

After building the release, quit RGBit from its tray menu, close other mouse/RGB controllers, wake the mouse and select 2.4 GHz mode. In PowerShell:

```powershell
& D:\AI\Projects\RGBit\tools\mouse-f13.cmd apply
```

This reads the active profile and all eight bindings, requires exactly one thumb button to be Enter, and maps the other to F13. It refuses unreadable, rejected, ambiguous or changed state and multiple matching dongles. Only the selected binding and the G-Helper profile-save command are sent. It never sends DPI, lighting, profile-selection or reset commands. It checks every binding and the active profile before saving and again afterward. Close competing controllers to avoid concurrent changes.

The original binding is saved and synced to `target\release\gladius-thumb-f13-backup.json` before writing. Keep that file. To restore the exact original binding, run `& D:\AI\Projects\RGBit\tools\mouse-f13.cmd undo`. Undo requires the same device path/serial, active profile and otherwise unchanged bindings. It preserves the backup for reuse. Neither command automatically retries after a failure. A failed acknowledgement or read-back can leave device state uncertain; inspect it before another attempt.

Use `& D:\AI\Projects\RGBit\tools\mouse-f13.cmd inspect` for one read-only bindings query. The command result is printed and saved to `target\release\gladius-thumb-f13-result.txt`. These commands bypass the GUI, general device detection and the lighting engine. The launcher works with PowerShell script execution disabled and does not change the execution policy. The normal release retains its administrator manifest, so Windows can request elevation. After a successful apply, select F13 in Howl and check that holding/releasing this button controls push-to-talk and the other thumb button still sends Enter. Read-back does not establish physical key behavior.

## Cooling

RPM, PWM setting and temperature are separate signals. On this PC, CPU_FAN carries a chassis fan and is labelled accordingly. Unused headers can report zero RPM. Motherboard PWM cannot control an unrelated six-fan hub.

Manual control has safety floors, 100% fallback on missing CPU temperature, overheat hysteresis, register readback and visible errors. Quit requests restoration of captured startup settings and reports restoration failures. Close competing monitoring software. Offline tests do not prove physical cooling.

## RGBit Remote

Open `rgbit-ir.exe` or use RGBit's Settings. Remote does not require administrator privileges; audio is no longer part of the main controller.

1. Open **IR cable & audio setup** and select output/input devices. Use only the IR LED cable, not speakers or headphones.
2. Learn a button with a three-second recording, or import a 38 kHz Pronto / NEC code.
3. Name the remote/button and save. Saved buttons support rename, removal and undo.
4. Move the cable to the selected output before sending. An audio-send success does not prove receiver response.

Sending requires stereo floating-point audio, at least 48 kHz. At 96 kHz the carrier is 38 kHz. At 48 kHz, two LEDs wired back-to-back are required. Ground is unused. Real learning and transmission depend on the sound card and physical cable; these need physical verification.

Legacy IR settings from a sibling `config.json` are imported without modifying that file. Remote saves separately to `ir-config.json`. Corrupt settings are preserved. Signals are bounded to 2048 positive pulses and five seconds.

```text
rgbit-ir.exe list
rgbit-ir.exe devices
rgbit-ir.exe output-info "Audio endpoint name"
rgbit-ir.exe validate "NEC 00 FF 45 BA"
rgbit-ir.exe send "Fan hub/Power" --dry-run
rgbit-ir.exe send "Fan hub/Power"
```

Only the last command sends audio. Qualify duplicate button names with their remote. RGBit Settings can optionally bind `Remote/Button` to Lights off.

## Installation and settings

Keep `PawnIOLib.dll`, `SmbusPIIX4.bin` and `LpcIO.bin` beside `rgbit.exe`. The [PawnIO](https://pawnio.eu/) driver must be installed for motherboard, memory and fan access. The main app requests administrator rights. Close other RGB controllers first.

Keep existing `config.json` beside the new executable when upgrading. Archives exclude personal settings. Configuration uses atomic replacement and a previous-file backup. Invalid configuration is preserved instead of silently replaced. Save errors are shown.

Files are next to the executables: `config.json`, `rgbit.log`, `ir-config.json` and `ir.log`. `RGBIT_CONFIG` / `RGBIT_IR_CONFIG` support isolated testing. Closing hides the window to its tray; Quit ends the app. Start with Windows uses RGBit's existing scheduled task.

## Build and verification

```bash
cargo build --workspace --release
RGBAPP_NO_MANIFEST=1 cargo test --workspace -- --test-threads=1
RGBAPP_NO_MANIFEST=1 cargo build --workspace --features shots
python -I tools/verify_native.py --output D:/AI/Outputs/RGBit/qa/new-empty-folder
python -I tools/package.py --output D:/AI/Outputs/RGBit/new-empty-release-folder
```

`RGBAPP_NO_MANIFEST=1` is for non-elevated testing, not shipping. Native screenshot tests run the real interfaces off-screen with isolated synthetic settings and do not take focus. Three hardware-only tests are intentionally ignored in the ordinary suite; they require elevation, an idle controller and, where specified, physical observation. Preserve/restore all affected state before any write experiment.

The screenshot matrix covers every page at 1040x720, 900x1538 (the installed portrait viewport), 900x640 and 720x560, plus synthetic warning/error/manual states, long profile names and simulated 150% UI zoom. Screenshot builds wait ten frames for layout and scaling to settle before capturing. Simulated UI zoom is not proof of a native per-monitor DPI transition. Width regressions also exercise the actual application renderer and fan controls headlessly. The main release retains its administrator manifest.

`tools/prepare_assets.py` regenerates fonts and icons. Normal builds use local assets without downloads. Packaging uses the hardware support files already in `dist`.

## License

The combined main controller, including the peripheral implementation adapted from [G-Helper v0.288](https://github.com/seerge/g-helper/tree/v0.288) by seerge and contributors, is distributed under GPL-3.0 (`COPYING-GPL3`). The original GPL-2.0-or-later license is retained in `LICENSE`; the separate Remote app remains GPL-2.0-or-later. Device protocols also derive from [OpenRGB](https://gitlab.com/CalcProgrammer1/OpenRGB); fan register mapping follows LibreHardwareMonitor. Hardware support binaries originate from the existing OpenRGB/PawnIO installation. Geist and Geist Mono use the SIL Open Font License, included in `assets/*-OFL.txt` and packaged under `licenses/`.
