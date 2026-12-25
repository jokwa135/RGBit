"""Capture comprehensive Dark & Light mode visual QA screenshots of RGBit's WebView2 frontend.
Serves assets/webui, assets/asus, and assets/Geist*.ttf on 127.0.0.1 ephemeral port and drives
Chrome headless to capture every screen and subtab into D:\\AI\\Outputs\\RGBit\\qa-shots.
"""
import http.server
import os
import pathlib
import subprocess
import sys
import threading

ROOT = pathlib.Path(r"D:\AI\Projects\RGBit\assets")
OUT = pathlib.Path(r"D:\AI\Outputs\RGBit\qa-shots")
CHROME = r"C:\Program Files\Google\Chrome\Application\chrome.exe"
PROFILE = pathlib.Path(r"D:\AI\Temp\Cache\rgbit-qa-chrome")

SHOTS = [
    ("01_aura_dark", "?theme=dark&nav=aura"),
    ("02_aura_light", "?theme=light&nav=aura"),
    ("03_falchion_perkey_dark", "?theme=dark&nav=device:kb-1&sub=perkey"),
    ("04_falchion_remap_dark", "?theme=dark&nav=device:kb-1&sub=remap"),
    ("05_falchion_macros_dark", "?theme=dark&nav=device:kb-1&sub=macros"),
    ("06_gladius_buttons_top_dark", "?theme=dark&nav=device:ms-1&sub=buttons&view=top"),
    ("07_gladius_buttons_side_dark", "?theme=dark&nav=device:ms-1&sub=buttons&view=side"),
    ("08_gladius_perf_dark", "?theme=dark&nav=device:ms-1&sub=performance"),
    ("09_gladius_power_light", "?theme=light&nav=device:ms-1&sub=power"),
    ("10_tuf_headset_dark", "?theme=dark&nav=device:hs-1"),
    ("11_cooling_dark", "?theme=dark&nav=cooling"),
    ("12_cooling_light", "?theme=light&nav=cooling"),
    ("13_settings_dark", "?theme=dark&nav=settings"),
    ("14_settings_light", "?theme=light&nav=settings"),
]


class Handler(http.server.BaseHTTPRequestHandler):
    def log_message(self, fmt, *args):
        pass

    def do_GET(self):
        path = self.path.split("?", 1)[0]
        if path in ("", "/", "/index.html"):
            fp, mime = ROOT / "webui" / "index.html", "text/html; charset=utf-8"
        elif path == "/style.css":
            fp, mime = ROOT / "webui" / "style.css", "text/css; charset=utf-8"
        elif path == "/app.js":
            fp, mime = ROOT / "webui" / "app.js", "application/javascript; charset=utf-8"
        elif path.startswith("/fonts/"):
            fp, mime = ROOT / path[len("/fonts/"):], "font/ttf"
        elif path.startswith("/asus/"):
            fp = ROOT / "asus" / path[len("/asus/"):]
            mime = "image/svg+xml" if fp.suffix == ".svg" else "image/png"
        else:
            self.send_error(404)
            return
        if not fp.is_file():
            self.send_error(404)
            return
        data = fp.read_bytes()
        self.send_response(200)
        self.send_header("Content-Type", mime)
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    PROFILE.mkdir(parents=True, exist_ok=True)
    srv = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    port = srv.server_address[1]
    t = threading.Thread(target=srv.serve_forever, daemon=True)
    t.start()
    try:
        for name, query in SHOTS:
            dest = OUT / f"{name}.png"
            url = f"http://127.0.0.1:{port}/{query}"
            cmd = [
                CHROME,
                "--headless=new",
                "--disable-gpu",
                "--hide-scrollbars",
                "--force-device-scale-factor=1",
                f"--user-data-dir={PROFILE}",
                "--window-size=1280,820",
                "--virtual-time-budget=1200",
                f"--screenshot={dest}",
                url,
            ]
            res = subprocess.run(cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=30)
            if res.returncode != 0 or not dest.is_file():
                print(f"FAIL {name}: rc={res.returncode} err={res.stderr.decode(errors='ignore')[:200]}")
            else:
                print(f"OK   {name} -> {dest} ({dest.stat().st_size} bytes)")
    finally:
        srv.shutdown()


if __name__ == "__main__":
    main()
