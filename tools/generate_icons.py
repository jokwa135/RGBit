"""Generate crisp 64x64 anti-aliased monochrome alpha icons for RGBit using exact 2D SDFs.
Zero external dependencies (Python stdlib only). Run with: python -I tools/generate_icons.py
"""
import math
import struct
import zlib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
OUT_DIR = ROOT / "assets" / "icons"
SIZE = 64
# Viewbox is 0..24 (Lucide standard 24x24 grid, 1.85px stroke width)
VB = 24.0
STROKE = 1.85
HALF_S = STROKE * 0.5


def clamp(v, lo, hi):
    return lo if v < lo else (hi if v > hi else v)


def sd_segment(px, py, ax, ay, bx, by):
    pax, pay = px - ax, py - ay
    bax, bay = bx - ax, by - ay
    d2 = bax * bax + bay * bay
    h = clamp((pax * bax + pay * bay) / d2, 0.0, 1.0) if d2 > 1e-12 else 0.0
    dx, dy = pax - bax * h, pay - bay * h
    return math.hypot(dx, dy)


def sd_circle_ring(px, py, cx, cy, r):
    return abs(math.hypot(px - cx, py - cy) - r)


def sd_circle_fill(px, py, cx, cy, r):
    return math.hypot(px - cx, py - cy) - r


def sd_rbox_fill(px, py, cx, cy, hx, hy, r):
    qx = abs(px - cx) - (hx - r)
    qy = abs(py - cy) - (hy - r)
    return math.hypot(max(qx, 0.0), max(qy, 0.0)) + min(max(qx, qy), 0.0) - r


def sd_rbox_stroke(px, py, cx, cy, hx, hy, r):
    return abs(sd_rbox_fill(px, py, cx, cy, hx, hy, r))


def sd_arc(px, py, cx, cy, r, a0, a1):
    """Distance to circular arc from angle a0 to a1 (radians, a1 >= a0)."""
    ang = math.atan2(py - cy, px - cx)
    # Normalize ang into [a0, a0 + 2pi)
    while ang < a0:
        ang += math.tau
    while ang >= a0 + math.tau:
        ang -= math.tau
    if ang <= a1:
        return abs(math.hypot(px - cx, py - cy) - r)
    p0x, p0y = cx + r * math.cos(a0), cy + r * math.sin(a0)
    p1x, p1y = cx + r * math.cos(a1), cy + r * math.sin(a1)
    return min(math.hypot(px - p0x, py - p0y), math.hypot(px - p1x, py - p1y))


def sd_polyline(px, py, pts, closed=False):
    d = 1e9
    n = len(pts)
    limit = n if closed else n - 1
    for i in range(limit):
        ax, ay = pts[i]
        bx, by = pts[(i + 1) % n]
        v = sd_segment(px, py, ax, ay, bx, by)
        if v < d:
            d = v
    return d


def sd_quad(px, py, p0, p1, p2, steps=14):
    pts = []
    for i in range(steps + 1):
        t = i / steps
        mt = 1.0 - t
        x = mt * mt * p0[0] + 2 * mt * t * p1[0] + t * t * p2[0]
        y = mt * mt * p0[1] + 2 * mt * t * p1[1] + t * t * p2[1]
        pts.append((x, y))
    return sd_polyline(px, py, pts, closed=False)


# ---------- Icon SDF definitions (returns signed distance; <= 0 is solid) ----------

def icon_light(x, y):
    # Spark / Aura sun: clean core ring + 8 crisp tapered rays
    d = sd_circle_ring(x, y, 12, 12, 4.0) - HALF_S
    for i in range(8):
        a = i * math.tau / 8.0
        ca, sa = math.cos(a), math.sin(a)
        r0 = 7.2 if i % 2 == 0 else 7.6
        r1 = 10.2 if i % 2 == 0 else 9.6
        d = min(d, sd_segment(x, y, 12 + ca * r0, 12 + sa * r0, 12 + ca * r1, 12 + sa * r1) - HALF_S * 0.92)
    return d


def icon_devices(x, y):
    # Clean modern stacked/grid device hub (4 crisp rounded tiles, one highlighted outline)
    d = sd_rbox_stroke(x, y, 7.0, 7.0, 3.6, 3.6, 1.3) - HALF_S * 0.95
    d = min(d, sd_rbox_stroke(x, y, 17.0, 7.0, 3.6, 3.6, 1.3) - HALF_S * 0.95)
    d = min(d, sd_rbox_stroke(x, y, 7.0, 17.0, 3.6, 3.6, 1.3) - HALF_S * 0.95)
    d = min(d, sd_rbox_stroke(x, y, 17.0, 17.0, 3.6, 3.6, 1.3) - HALF_S * 0.95)
    return d


def icon_keyboard(x, y):
    # Sleek 65% mechanical keyboard: rounded body, crisp keycaps, spacebar
    d = sd_rbox_stroke(x, y, 12.0, 12.0, 9.8, 6.2, 2.2) - HALF_S * 0.95
    # Row 1 & Row 2 keycaps (small crisp pills)
    for ry in (9.2, 12.1):
        for rx in (6.2, 9.1, 12.0, 14.9, 17.8):
            d = min(d, sd_rbox_fill(x, y, rx, ry, 0.78, 0.72, 0.35))
    # Spacebar
    d = min(d, sd_rbox_fill(x, y, 12.0, 15.1, 4.2, 0.72, 0.38))
    return d


def icon_mouse(x, y):
    # Ergonomic gaming mouse: sleek vertical shell, split top, scroll wheel capsule
    d = sd_rbox_stroke(x, y, 12.0, 12.0, 5.8, 9.4, 5.4) - HALF_S * 0.95
    # Top button split
    d = min(d, sd_segment(x, y, 12.0, 2.8, 12.0, 10.2) - HALF_S * 0.72)
    # Subtle horizontal curve across buttons
    d = min(d, sd_segment(x, y, 6.5, 10.2, 17.5, 10.2) - HALF_S * 0.65)
    # Scroll wheel pill
    d = min(d, sd_rbox_fill(x, y, 12.0, 7.0, 0.95, 2.0, 0.9))
    return d


def icon_headset(x, y):
    # Commercial gaming headset: headband arc, plush earcups, boom mic
    # Top headband arc (upper half, pi to 2pi)
    d = sd_arc(x, y, 12.0, 12.4, 7.8, math.pi, math.tau) - HALF_S * 0.95
    # Left earcup
    d = min(d, sd_rbox_stroke(x, y, 5.2, 14.8, 2.0, 3.3, 1.3) - HALF_S * 0.9)
    # Right earcup
    d = min(d, sd_rbox_stroke(x, y, 18.8, 14.8, 2.0, 3.3, 1.3) - HALF_S * 0.9)
    # Boom mic swooping from right earcup to chin
    d = min(d, sd_quad(x, y, (18.8, 18.2), (18.5, 21.3), (13.6, 21.3)) - HALF_S * 0.85)
    d = min(d, sd_rbox_fill(x, y, 12.6, 21.3, 1.35, 0.85, 0.8))
    return d


def icon_board(x, y):
    # Commercial CPU / Motherboard microchip (Lucide Cpu style)
    d = sd_rbox_stroke(x, y, 12.0, 12.0, 6.5, 6.5, 1.8) - HALF_S * 0.95
    d = min(d, sd_rbox_stroke(x, y, 12.0, 12.0, 2.6, 2.6, 0.7) - HALF_S * 0.82)
    for k in (9.0, 12.0, 15.0):
        # top & bottom pins
        d = min(d, sd_segment(x, y, k, 2.6, k, 5.2) - HALF_S * 0.82)
        d = min(d, sd_segment(x, y, k, 18.8, k, 21.4) - HALF_S * 0.82)
        # left & right pins
        d = min(d, sd_segment(x, y, 2.6, k, 5.2, k) - HALF_S * 0.82)
        d = min(d, sd_segment(x, y, 18.8, k, 21.4, k) - HALF_S * 0.82)
    return d


def icon_ram(x, y):
    # Sleek DDR memory module with heatsink fins and bottom pins
    d = sd_rbox_stroke(x, y, 12.0, 11.2, 9.5, 4.6, 1.4) - HALF_S * 0.95
    # 3 IC blocks / diffuser bars
    for rx in (6.8, 12.0, 17.2):
        d = min(d, sd_rbox_fill(x, y, rx, 11.2, 1.5, 2.0, 0.5))
    # Bottom edge pins
    for px in (5.0, 7.6, 10.2, 13.8, 16.4, 19.0):
        d = min(d, sd_segment(x, y, px, 16.0, px, 18.6) - HALF_S * 0.82)
    return d


def icon_gpu(x, y):
    # Dual-fan graphics card shroud + PCIe finger tab + backplate bracket
    d = sd_rbox_stroke(x, y, 12.5, 11.5, 8.8, 5.2, 1.6) - HALF_S * 0.95
    # Left I/O bracket lip
    d = min(d, sd_segment(x, y, 3.5, 5.2, 3.5, 18.6) - HALF_S * 0.95)
    d = min(d, sd_segment(x, y, 2.0, 5.2, 3.5, 5.2) - HALF_S * 0.95)
    # Dual fans
    for fx in (8.8, 16.2):
        d = min(d, sd_circle_ring(x, y, fx, 11.5, 2.6) - HALF_S * 0.78)
        d = min(d, sd_circle_fill(x, y, fx, 11.5, 0.85))
    # PCIe connector bar along bottom
    d = min(d, sd_segment(x, y, 7.2, 18.5, 16.2, 18.5) - HALF_S * 0.88)
    return d


def icon_strip(x, y):
    # LED light strip ribbon with 3 glowing diode nodes
    d = sd_rbox_stroke(x, y, 12.0, 12.0, 9.6, 3.4, 1.7) - HALF_S * 0.92
    for rx in (6.6, 12.0, 17.4):
        d = min(d, sd_circle_fill(x, y, rx, 12.0, 1.25))
    # Subtle glow rays above & below center
    for rx in (6.6, 12.0, 17.4):
        d = min(d, sd_segment(x, y, rx, 4.6, rx, 6.2) - HALF_S * 0.72)
        d = min(d, sd_segment(x, y, rx, 17.8, rx, 19.4) - HALF_S * 0.72)
    return d


def icon_fan(x, y):
    # Crisp 4-blade curved turbine fan (Lucide Fan style)
    d = sd_circle_ring(x, y, 12.0, 12.0, 9.6) - HALF_S * 0.82
    d = min(d, sd_circle_fill(x, y, 12.0, 12.0, 1.75))
    for i in range(4):
        a = i * math.tau / 4.0
        ca, sa = math.cos(a), math.sin(a)
        pa, qa = -sa, ca
        # Curved blade from hub to rim
        p0 = (12.0 + ca * 1.8, 12.0 + sa * 1.8)
        p1 = (12.0 + ca * 5.2 + pa * 3.8, 12.0 + sa * 5.2 + qa * 3.8)
        p2 = (12.0 + ca * 8.2 + pa * 0.6, 12.0 + sa * 8.2 + qa * 0.6)
        p3 = (12.0 + ca * 5.0 - pa * 0.9, 12.0 + sa * 5.0 - qa * 0.9)
        d = min(d, sd_quad(x, y, p0, p1, p2) - HALF_S * 0.85)
        d = min(d, sd_quad(x, y, p2, p3, p0) - HALF_S * 0.72)
    return d


def icon_gear(x, y):
    # Sleek modern Settings Sliders (Lucide SlidersHorizontal style)
    d = 1e9
    rows = [(6.5, 15.0), (12.0, 9.0), (17.5, 16.0)]
    for ry, kx in rows:
        d = min(d, sd_segment(x, y, 3.2, ry, kx - 2.3, ry) - HALF_S * 0.9)
        d = min(d, sd_segment(x, y, kx + 2.3, ry, 20.8, ry) - HALF_S * 0.9)
        d = min(d, sd_circle_ring(x, y, kx, ry, 2.15) - HALF_S * 0.92)
    return d


def icon_moon(x, y):
    # Clean Lucide crescent moon (difference of two circles)
    outer = sd_circle_fill(x, y, 11.4, 12.6, 8.2)
    cut = sd_circle_fill(x, y, 15.6, 8.4, 7.2)
    crescent = max(outer, -cut)
    return abs(crescent) - HALF_S * 0.9


def icon_power(x, y):
    # Clean power symbol (gap at top + vertical stem)
    gap = 0.68
    d = sd_arc(x, y, 12.0, 12.6, 7.6, -math.pi * 0.5 + gap, math.pi * 1.5 - gap) - HALF_S
    d = min(d, sd_segment(x, y, 12.0, 3.0, 12.0, 11.8) - HALF_S)
    return d


def icon_refresh(x, y):
    # Crisp circular refresh arrow
    a0, a1 = -0.55, math.pi * 1.38
    d = sd_arc(x, y, 12.0, 12.0, 7.6, a0, a1) - HALF_S * 0.95
    # Arrowhead at a0
    tip = (12.0 + 7.6 * math.cos(a0), 12.0 + 7.6 * math.sin(a0))
    d = min(d, sd_segment(x, y, tip[0], tip[1], tip[0] - 4.2, tip[1] - 0.5) - HALF_S * 0.9)
    d = min(d, sd_segment(x, y, tip[0], tip[1], tip[0] - 0.6, tip[1] - 4.2) - HALF_S * 0.9)
    return d


def icon_remote(x, y):
    # IR / wireless broadcast arcs + emitter dot
    cx, cy = 7.0, 17.0
    d = sd_circle_fill(x, y, cx, cy, 1.8)
    d = min(d, sd_arc(x, y, cx, cy, 5.8, -math.pi * 0.5, 0.0) - HALF_S * 0.92)
    d = min(d, sd_arc(x, y, cx, cy, 10.6, -math.pi * 0.5, 0.0) - HALF_S * 0.92)
    return d


def icon_battery(x, y):
    # Sleek battery shell + terminal cap + charge bars
    d = sd_rbox_stroke(x, y, 10.8, 12.0, 7.8, 4.8, 1.5) - HALF_S * 0.95
    d = min(d, sd_rbox_fill(x, y, 20.6, 12.0, 1.0, 2.2, 0.6))
    for rx in (6.8, 10.6, 14.4):
        d = min(d, sd_rbox_fill(x, y, rx, 12.0, 1.1, 2.4, 0.45))
    return d


ICONS = {
    "light": icon_light,
    "devices": icon_devices,
    "keyboard": icon_keyboard,
    "mouse": icon_mouse,
    "headset": icon_headset,
    "board": icon_board,
    "ram": icon_ram,
    "gpu": icon_gpu,
    "strip": icon_strip,
    "fan": icon_fan,
    "gear": icon_gear,
    "moon": icon_moon,
    "power": icon_power,
    "refresh": icon_refresh,
    "remote": icon_remote,
    "battery": icon_battery,
}


def render_icon(fn, size=SIZE):
    # 4x4 supersampling per pixel -> ultra-clean anti-aliased alpha map
    out = bytearray(size * size)
    aa = VB / size * 0.45
    sub = (-0.375, -0.125, 0.125, 0.375)
    inv_n = 1.0 / 16.0
    for py in range(size):
        for px in range(size):
            acc = 0.0
            for oy in sub:
                vy = (py + 0.5 + oy) / size * VB
                for ox in sub:
                    vx = (px + 0.5 + ox) / size * VB
                    d = fn(vx, vy)
                    cov = clamp(0.5 - d / aa, 0.0, 1.0)
                    acc += cov
            out[py * size + px] = int(clamp(acc * inv_n * 255.0 + 0.5, 0, 255))
    return bytes(out)


def write_png_rgba(path, w, h, rgba):
    def chunk(tag, data):
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF)
    raw = bytearray()
    stride = w * 4
    for y in range(h):
        raw.append(0)
        raw.extend(rgba[y * stride:(y + 1) * stride])
    ihdr = struct.pack(">IIBBBBB", w, h, 8, 6, 0, 0, 0)
    png = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", ihdr) + chunk(b"IDAT", zlib.compress(bytes(raw), 6)) + chunk(b"IEND", b"")
    path.write_bytes(png)


def main():
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    rendered = {}
    for name, fn in ICONS.items():
        alpha = render_icon(fn, SIZE)
        (OUT_DIR / f"{name}.alpha").write_bytes(alpha)
        rendered[name] = alpha

    # Contact sheet preview (4x4 grid, dark bg left half, light bg right half) for visual QA
    cols, rows = 4, 4
    pad = 16
    cell = SIZE + pad * 2
    w = cols * cell
    h = rows * cell
    rgba = bytearray(w * h * 4)
    for y in range(h):
        for x in range(w):
            dark = x < w // 2
            bg = (20, 24, 31) if dark else (242, 244, 247)
            idx = (y * w + x) * 4
            rgba[idx:idx + 4] = bytes([bg[0], bg[1], bg[2], 255])

    for i, (name, alpha) in enumerate(rendered.items()):
        c, r = i % cols, i // cols
        ox, oy = c * cell + pad, r * cell + pad
        dark = (ox + SIZE // 2) < w // 2
        fg = (232, 238, 245) if dark else (26, 35, 44)
        for py in range(SIZE):
            for px in range(SIZE):
                a = alpha[py * SIZE + px] / 255.0
                if a <= 0.0:
                    continue
                idx = ((oy + py) * w + (ox + px)) * 4
                for ch in range(3):
                    rgba[idx + ch] = int(rgba[idx + ch] * (1.0 - a) + fg[ch] * a)

    preview = Path("D:/AI/Temp/tmp/rgbit-icons-preview.png")
    preview.parent.mkdir(parents=True, exist_ok=True)
    write_png_rgba(preview, w, h, rgba)
    print(f"Generated {len(rendered)} icons into {OUT_DIR} and preview {preview}")


if __name__ == "__main__":
    main()
