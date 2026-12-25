"""Reproducible RGBit mark and licensed, embedded type assets.
Run with Python -I. Pillow and fontTools are build-time only.
"""
from pathlib import Path
import urllib.request
from PIL import Image, ImageDraw
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont

ROOT = Path(__file__).resolve().parents[1]
ASSETS = ROOT / "assets"
DOWNLOADS = Path("D:/AI/Temp/tmp/rgbit-font-sources")
ASSETS.mkdir(exist_ok=True)
for family, directory in [("Geist", "geist"), ("GeistMono", "geistmono")]:
    dest = DOWNLOADS / directory
    dest.mkdir(parents=True, exist_ok=True)
    src = dest / f"{family}-variable.ttf"
    url = f"https://raw.githubusercontent.com/google/fonts/main/ofl/{directory}/{family}%5Bwght%5D.ttf"
    if not src.exists():
        urllib.request.urlretrieve(url, src)
    weights = [400, 600] if family == "Geist" else [400]
    for weight in weights:
        out = ASSETS / f"{family}-{weight}.ttf"
        if not out.exists():
            font = instantiateVariableFont(TTFont(src), {"wght": weight}, inplace=False)
            font.save(out)
    license_path = ASSETS / f"{family}-OFL.txt"
    if not license_path.exists():
        urllib.request.urlretrieve(f"https://raw.githubusercontent.com/google/fonts/main/ofl/{directory}/OFL.txt", license_path)

# Three light channels crossing a cut square. Draw large, then antialias.
n = 1024
im = Image.new("RGBA", (n, n), (0, 0, 0, 0))
d = ImageDraw.Draw(im)
d.rounded_rectangle((36, 36, 988, 988), radius=220, fill="#191d24", outline="#48505c", width=8)
for x, y, color in [(235, 385, "#ff9b83"), (430, 285, "#b3e2b0"), (625, 185, "#9acbfa")]:
    d.rounded_rectangle((x, y, x + 150, y + 440), radius=52, fill=color)
im = im.resize((256, 256), Image.Resampling.LANCZOS)
im.save(ASSETS / "rgbit.png")
im.save(ASSETS / "rgbit.ico", sizes=[(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)])
for size in [32, 64]:
    (ASSETS / f"rgbit-{size}.rgba").write_bytes(im.resize((size, size), Image.Resampling.LANCZOS).tobytes())
print("Prepared embedded fonts, licenses, PNG, ICO and runtime RGBA icons")
