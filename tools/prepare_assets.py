"""Reproducible RGBit icon mark generator.
Run with Python -I. Pillow is build-time only.
"""
from pathlib import Path
from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parents[1]
ASSETS = ROOT / "assets"
ASSETS.mkdir(exist_ok=True)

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
print("Prepared PNG, ICO and runtime RGBA icons")
