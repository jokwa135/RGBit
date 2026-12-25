"""Measure the Bluetooth light strip from a camera video (any phone).

1. Quit RGBit (the strip accepts one connection). Start recording the strip.
2. drive: plays a timed test sequence and writes timeline.json (wall-clock times).
     uv run --no-project --with bleak --with numpy python -I tools/strip_measure.py drive --out DIR
   Afterwards `cargo test hardware_strip_streams_shared_effects -- --ignored` appends
   RGBit's own streamed effects (its timeline lines go to DIR/rgbit-timeline.json).
3. analyse: finds the three-flash sync marker in the video and reports each segment.
     uv run --no-project --with bleak --with numpy python -I tools/strip_measure.py analyse --out DIR --video FILE
"""
import argparse
import asyncio
import json
import subprocess
import time
from pathlib import Path

import numpy as np

STRIP = "BE:69:37:00:D0:40"
WRITE = "0000fff3-0000-1000-8000-00805f9b34fb"
FPS = 30
W, H = 192, 108
PRESETS = [("Auto play", 0x00), ("Magic back", 0x01), ("Pattern 2", 0x02), ("Pattern 3", 0x03),
           ("Pattern 4", 0x04), ("Pattern 5", 0x05), ("Rainbow cycle", 0x10), ("Colour wave", 0x20),
           ("Breathing", 0x30), ("Strobe", 0x40), ("Jump RGB", 0x80), ("Fade RGB", 0x90),
           ("Blue scroll", 0xCF)]
SPEEDS = [0, 10, 25, 50, 75, 100, 150, 255]


ADB = r"D:\Programs\Netease\MuMuPlayerGlobal-12.0\nx_main\adb.exe"
PHONE = "4200d905d3b2a461"
RECORD_BUTTON = ("1190", "552")  # Samsung Camera: start video (landscape)
STOP_BUTTON = ("1190", "360")  # stop, while recording


def adb(*args):
    return subprocess.run([ADB, "-s", PHONE, *args], capture_output=True, text=True)


async def drive(out: Path, stream: str | None, android: bool):
    from bleak import BleakClient
    timeline = []
    recorder = None
    if android:
        # The phone's own camera records; the file is pulled afterwards.
        adb("shell", "input", "tap", *RECORD_BUTTON)
        await asyncio.sleep(2)
    if stream:
        # Record the camera view (e.g. WAI Link's iPhone MJPEG) on this PC's clock.
        recorder = subprocess.Popen(["ffmpeg", "-v", "error", "-y", "-use_wallclock_as_timestamps", "1",
                                     "-f", "mjpeg", "-i", stream, "-c:v", "copy", str(out / "capture.mkv")],
                                    stdin=subprocess.PIPE)
        await asyncio.sleep(2)

    def mark(name):
        timeline.append({"name": name, "t": time.time()})
        print(f"{time.strftime('%H:%M:%S')} {name}", flush=True)

    async with BleakClient(STRIP, timeout=20) as c:
        async def w(b):
            await c.write_gatt_char(WRITE, bytes(b), response=False)
        color = lambda r, g, b: w([0x7E, 0x00, 0x05, 0x03, r, g, b, 0x00, 0xEF])
        effect = lambda m: w([0x7E, 0x05, 0x03, m, 0x06, 0xFF, 0xFF, 0x00, 0xEF])
        speed = lambda s: w([0x7E, 0x04, 0x02, s, 0xFF, 0xFF, 0xFF, 0x00, 0xEF])
        await w([0x7E, 0x07, 0x83]); await asyncio.sleep(1)
        await w([0x7E, 0x04, 0x04]); await asyncio.sleep(1)
        await w([0x7E, 0x04, 0x04, 0xF0, 0x00, 0x01, 0xFF, 0x00, 0xEF])
        await color(0, 0, 0); await asyncio.sleep(3)
        # Sync marker: three 0.5 s white flashes. The first flash's start is t=0.
        for i in range(3):
            if i == 0:
                mark("sync")
            await color(255, 255, 255); await asyncio.sleep(0.5)
            await color(0, 0, 0); await asyncio.sleep(0.5)
        await asyncio.sleep(1)
        for name, rgb in [("sent R", (255, 0, 0)), ("sent G", (0, 255, 0)), ("sent B", (0, 0, 255)),
                          ("sent white", (255, 255, 255)), ("sent off", (0, 0, 0))]:
            mark(f"order: {name}")
            await color(*rgb); await asyncio.sleep(2.5)
        for name, mode in PRESETS:
            await color(0, 0, 0); await asyncio.sleep(0.5)
            mark(f"preset: {name} (0x{mode:02X})")
            await effect(mode); await speed(50); await asyncio.sleep(10)
        await color(0, 0, 0); await asyncio.sleep(0.5)
        await effect(0x80)
        for s in SPEEDS:
            await speed(s)
            mark(f"speed: Jump RGB byte {s}")
            await asyncio.sleep(10)
        await color(0, 0, 0)
        mark("end of native part")
    (out / "timeline.json").write_text(json.dumps(timeline, indent=1))
    # RGBit's own shared effects, streamed through its driver like the running app.
    root = Path(__file__).resolve().parents[1]
    env = {**__import__("os").environ, "RGBIT_STRIP": STRIP, "RGBAPP_NO_MANIFEST": "1",
           "RGBIT_TIMELINE": str(out / "rgbit-timeline.json")}
    test = subprocess.run(["cargo", "test", "--offline", "-p", "rgbit", "hardware_strip_streams_shared_effects",
                           "--", "--ignored", "--nocapture"], cwd=root, env=env, capture_output=True, text=True)
    (out / "rgbit-test.txt").write_text(test.stdout + test.stderr)
    print("rgbit streaming test:", "passed" if test.returncode == 0 else "FAILED", flush=True)
    if recorder:
        recorder.communicate(b"q", timeout=30)
    if android:
        adb("shell", "input", "tap", *STOP_BUTTON)
        await asyncio.sleep(5)
        newest = adb("shell", "ls -t /sdcard/DCIM/Camera/*.mp4 | head -1").stdout.strip()
        adb("pull", newest, str(out / "capture.mp4"))
        print("pulled", newest, flush=True)


def frames_of(video: Path):
    raw = subprocess.run(["ffmpeg", "-v", "error", "-i", str(video), "-vf", f"fps={FPS},scale={W}:{H}",
                          "-f", "rawvideo", "-pix_fmt", "rgb24", "-"], capture_output=True, check=True).stdout
    return np.frombuffer(raw, np.uint8).reshape(-1, H, W, 3).astype(np.float32)


def name_of(rgb):
    r, g, b = rgb
    m, mn = max(r, g, b), min(r, g, b)
    if m < 45:
        return "dark"
    if m - mn < 0.2 * m:
        return "white"
    h = (np.degrees(np.arctan2(np.sqrt(3) * (g - b), 2 * r - g - b)) + 360) % 360
    return ["red", "yellow", "green", "cyan", "blue", "magenta"][int(((h + 30) % 360) // 60)]


def describe(series):
    names = [name_of(x) for x in series]
    runs = []
    for n in names:
        if runs and runs[-1][0] == n:
            runs[-1][1] += 1
        else:
            runs.append([n, 1])
    luma = series @ np.array([0.3, 0.59, 0.11])
    x = (series - series.mean(0)).sum(1)
    ac = np.correlate(x, x, "full")[len(x) - 1:]
    ac = ac / ac[0] if ac[0] else ac
    lag = next((i for i in range(4, len(ac) - 1)
                if ac[i] > ac[i - 1] and ac[i] >= ac[i + 1] and ac[i] > 0.3), None)
    return {
        "sequence": " > ".join(f"{n} {c / FPS:.1f}s" for n, c in runs if c >= 3)[:400],
        "brightness": [round(float(luma.min())), round(float(luma.max()))],
        "period_s": round(lag / FPS, 2) if lag else None,
        "mean_rgb": [round(float(v)) for v in series.mean(0)],
    }


def analyse(out: Path, video: Path):
    timeline = json.loads((out / "timeline.json").read_text())
    extra = out / "rgbit-timeline.json"
    if extra.exists():
        timeline += json.loads(extra.read_text())
    frames = frames_of(video)
    # Region: pixels that change most over the whole video (the strip).
    score = frames.std(axis=0).sum(axis=2)
    mask = score >= np.percentile(score, 98)
    series = frames[:, mask, :].mean(axis=1)
    luma = series @ np.array([0.3, 0.59, 0.11])
    # Sync: first of three bright pulses about 1 s apart.
    bright = luma > (luma.min() + 0.5 * (luma.max() - luma.min()))
    starts = [i for i in range(1, len(bright)) if bright[i] and not bright[i - 1]]
    sync = next(s for k, s in enumerate(starts[:-2])
                if abs(starts[k + 1] - s - FPS) < FPS * 0.3 and abs(starts[k + 2] - s - 2 * FPS) < FPS * 0.3)
    t0 = timeline[0]["t"]
    report = {"sync_frame": sync, "segments": []}
    for k, seg in enumerate(timeline[1:], 1):
        if seg["name"].startswith("end"):
            continue
        end = timeline[k + 1]["t"] if k + 1 < len(timeline) else seg["t"] + 10
        a = sync + int((seg["t"] - t0 + 0.3) * FPS)
        b = sync + int((end - t0 - 0.2) * FPS)
        if b > len(series):
            report["segments"].append({"name": seg["name"], "error": "video ended"})
            continue
        report["segments"].append({"name": seg["name"], **describe(series[a:b])})
    (out / "report.json").write_text(json.dumps(report, indent=1))
    for s in report["segments"]:
        print(json.dumps(s))


p = argparse.ArgumentParser()
p.add_argument("mode", choices=["drive", "analyse"])
p.add_argument("--out", type=Path, required=True)
p.add_argument("--video", type=Path)
p.add_argument("--stream", help="MJPEG URL to record during drive, e.g. http://127.0.0.1:9101")
p.add_argument("--android", action="store_true", help="record with the Galaxy's camera app over ADB")
a = p.parse_args()
a.out.mkdir(parents=True, exist_ok=True)
if a.mode == "drive":
    asyncio.run(drive(a.out, a.stream, a.android))
else:
    default = a.out / ("capture.mp4" if (a.out / "capture.mp4").exists() else "capture.mkv")
    analyse(a.out, a.video or default)
