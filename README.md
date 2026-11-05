# RGBit

Small Windows app (single ~5 MB exe, tray + window) that replaces OpenRGB for one specific PC:

| Device | Access |
|---|---|
| ASUS ROG Falchion Ace keyboard (0B05:1A64) | USB HID, Aura TUF keyboard protocol |
| ASUS ROG Gladius III Wireless (0B05:197F dongle) | USB HID |
| ROG STRIX B450-F GAMING lighting | ENE SMBus controller via PawnIO |
| G.Skill Trident Z Neo RAM (x4) | ENE SMBus controllers via PawnIO |
| ASUS ROG Strix RTX 3060 | ENE controller on the GPU I2C bus via NvAPI |
| Fans and temperatures (ITE IT8665E) | Super I/O via PawnIO LpcIO |

Features: synced effects driven by the app (with per-device latency compensation), separate motherboard RGB header controls, per-key keyboard colours, per-key colour correction, manual fan control with safety floors and overheat failsafe, profiles, start with Windows, IR remote record/replay through the sound card (experimental).

## Motherboard RGB headers

The Lighting page lists RGB Header 1 and RGB Header 2 below the motherboard. Name the lights connected to each header and turn off "Follow all" to choose its own colour or effect. Header names and lighting settings are saved in each profile. The motherboard control applies to its onboard lights.

The B450-F's 12V RGB headers cannot report connected device names, counts or presence. Each header controls all of its attached lights as one colour output, including devices on a splitter or a hub in motherboard-sync mode.

## Build

```
cargo build --release
```

The exe requests administrator rights (PawnIO needs them). Set `RGBAPP_NO_MANIFEST=1` to build without the manifest, e.g. for `cargo test`.

## Run

Put these next to `rgbit.exe` (they ship with OpenRGB 1.0+):

- `PawnIOLib.dll`
- `SmbusPIIX4.bin`
- `LpcIO.bin`

The [PawnIO](https://pawnio.eu/) driver must be installed. Settings are saved to `config.json` and a log to `rgbit.log` next to the exe.

## Notes

- The Falchion Ace drops packets sent less than ~20 ms apart; the driver paces them.
- PawnIO SMBus transfers need a 1 ms timer resolution and sleep mode 1 to be fast.
- Devices sharing an SMBus use a fair lock so none is starved during animations.

## License

Device protocols are ported from [OpenRGB](https://gitlab.com/CalcProgrammer1/OpenRGB) (GPL-2.0-or-later); this project uses the same license. Fan register map follows LibreHardwareMonitor's IT87XX driver.
