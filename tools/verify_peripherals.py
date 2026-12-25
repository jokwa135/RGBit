"""Capture peripheral pages off-screen with synthetic devices and isolated settings.
Build: RGBAPP_NO_MANIFEST=1 cargo build --offline --features shots
Run with python -I and --output on D:. No desktop input or hardware access.
"""
import argparse
import json
import os
from pathlib import Path
import subprocess

parser = argparse.ArgumentParser()
parser.add_argument("--output", required=True, type=Path)
parser.add_argument("--bin-dir", type=Path, default=Path(__file__).resolve().parents[1] / "target" / "debug")
args = parser.parse_args()
args.output.mkdir(parents=True, exist_ok=True)
captures = []
jobs = [(device, case, size, zoom)
        for device, case in [("preview-1", ""), ("preview-1", "unread"),
                             ("preview-1", "rejected"), ("preview-0", "starry"),
                             ("preview-0", "custom")]
        for size, zoom in [("1040x720", "1"), ("900x1538", "1"),
                           ("720x560", "1"), ("900x640", "1.5")]]
for device, case, size, zoom in jobs:
    label = f"{device}-{case or 'read'}-{size}-zoom{zoom}"
    screenshot = args.output / f"{label}.png"
    env = os.environ.copy()
    env["EFRAME_SCREENSHOT_TO"] = str(screenshot.resolve())
    env["RGBIT_CONFIG"] = str((args.output / "preview-config.json").resolve())
    env["RGBIT_QA_CASE"] = case
    result = subprocess.run([str(args.bin_dir / "rgbit.exe"), "--preview", "--tab=peripherals",
                             f"--device={device}", f"--size={size}", f"--zoom={zoom}"],
                            env=env, capture_output=True, timeout=45)
    assert result.returncode == 0, (label, result.returncode, result.stderr.decode(errors="replace"))
    assert screenshot.read_bytes()[:8] == b"\x89PNG\r\n\x1a\n", label
    captures.append(str(screenshot.resolve()))
    print("CAPTURE", screenshot, flush=True)
(args.output / "captures.json").write_text(json.dumps(captures, indent=2), encoding="utf-8")
print(f"PASS: {len(captures)} peripheral native captures. Synthetic data only.", flush=True)
