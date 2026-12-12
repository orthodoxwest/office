#!/usr/bin/env python3
"""Generate and package Apple App Store and Google Play store media.

Produces deterministic, 24-bit RGB (no alpha) assets rooted in the parish's own
materials (baked limewash plaster, vaulted apse sky, genicons' chipped gold-leaf
consecration cross, genstars' 8-ray/4-ray stars, ornaments/powder.svg rosettes,
and EB Garamond faces):

  banners   Google Play Feature Graphic (1024x500, Concept A: Apse Vault & Frieze),
            Google Play App Icon (512x512), and Apple App Store Creative Assets
            (wordless Concept A at 3840x1646, 3840x2560, and 5244x2950).
  ios       Composes Restrained Illuminated Book-Plates for iPhone 6.3" (1206x2622)
            and iPhone 6.9" (1320x2868), packages pure full-bleed iPad 13"
            (2064x2752) screenshots, and writes Apple's Creative Assets.
  play      Composes Restrained Illuminated Book-Plates for Android Phone
            (1242x2208, 9:16), packages pure full-bleed 7" (2176x1224, 16:9) and
            10" (2560x1440, 16:9) landscape tablet screenshots, exports optional
            Apse Home alternates, and writes the Play Feature Graphic & 512px icon.
  validate  Checks every generated PNG for exact dimensions, RGB mode (no alpha),
            file size limits, and non-blank content.

Requires tools/requirements.txt. Seeded for reproducible output.
"""
from __future__ import annotations

import argparse
import dataclasses
import re
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter
from scipy import ndimage as ndi

ROOT = Path(__file__).resolve().parents[1]
WEB = ROOT / "apps/office-web/static"

sys.path.insert(0, str(Path(__file__).resolve().parent))
import genicons as gi  # noqa: E402
import genstars  # noqa: E402


@dataclasses.dataclass(frozen=True)
class PlateSpec:
    slug: str
    dark: bool
    kicker: str
    headline: str
    micro: str
    # Fraction of raw top height to trim on iOS (blank status-bar safe area above the header).
    ios_top_trim: float = 0.048


# Canonical 9-shot catalog, shared by iOS (all 9; App Store allows up to 10) and
# Google Play (8-shot cap + optional alt-home-apse in alternates/).
PLATES: dict[str, PlateSpec] = {
    "home-nave": PlateSpec(
        slug="home-nave",
        dark=False,
        kicker="Benedictine Divine Office",
        headline="Open an hour and pray.",
        micro="Lauds through Compline, offline · No ads or accounts",
        ios_top_trim=0.052,
    ),
    "hour-nave": PlateSpec(
        slug="hour-nave",
        dark=False,
        kicker="Assembled for the Day",
        headline="Psalms, hymns, and rubrics on one page.",
        micro="1662 Coverdale Psalter · Private, Deacon, and Priest forms",
        ios_top_trim=0.048,
    ),
    "home-apse": PlateSpec(
        slug="home-apse",
        dark=True,
        kicker="The Apse Theme",
        headline="A starry vault for evening prayer.",
        micro="Nave limewash by day, painted apse by night",
        ios_top_trim=0.052,
    ),
    "chant-nave": PlateSpec(
        slug="chant-nave",
        dark=False,
        kicker="Optional Chant Notation",
        headline="Sing the hymns in Gregorian chant.",
        micro="Native square-note engraving, built in offline",
        ios_top_trim=0.032,
    ),
    "ordo-nave": PlateSpec(
        slug="ordo-nave",
        dark=False,
        kicker="The Liturgical Year",
        headline="Follow the archdiocesan Ordo.",
        micro="Feasts, ranks, colours, fasts, and daily office details",
        ios_top_trim=0.048,
    ),
    "feast-nave": PlateSpec(
        slug="feast-nave",
        dark=False,
        kicker="Feast & Saint Lookup",
        headline="Every feast’s prayers and coming dates.",
        micro="Including Western Rite Orthodox saints",
        ios_top_trim=0.048,
    ),
    "compline-apse": PlateSpec(
        slug="compline-apse",
        dark=True,
        kicker="Night Prayer",
        headline="Quiet Compline, gentle on the eyes.",
        micro="Deep night plaster · Screen stays awake while you pray",
        ios_top_trim=0.048,
    ),
    "reminders-nave": PlateSpec(
        slug="reminders-nave",
        dark=False,
        kicker="Gentle Reminders",
        headline="Timed to your clock—or to the sun.",
        micro="One soft bell, scheduled privately on your device",
        ios_top_trim=0.048,
    ),
    "horologium-apse": PlateSpec(
        slug="horologium-apse",
        dark=True,
        kicker="New to the Hours",
        headline="Start with one hour, learn as you go.",
        micro="Built-in guide to the hours, rubrics, and marks",
        ios_top_trim=0.032,
    ),
}

# Upload order per store (zero consecutive dark plates on either store).
IOS_ORDER = [
    "home-nave",
    "hour-nave",
    "home-apse",
    "chant-nave",
    "ordo-nave",
    "feast-nave",
    "compline-apse",
    "reminders-nave",
    "horologium-apse",
]

PLAY_ORDER = [
    "home-nave",
    "hour-nave",
    "compline-apse",
    "chant-nave",
    "ordo-nave",
    "feast-nave",
    "horologium-apse",
    "reminders-nave",
]
PLAY_ALTERNATES = ["home-apse"]

IOS_SIZES = {
    "iphone-6.3": (1206, 2622),
    "iphone-6.9": (1320, 2868),
    "ipad-13": (2064, 2752),
}

PLAY_SIZES = {
    "phone": (1242, 2208),
    "tablet-7": (2176, 1224),
    "tablet-10": (2560, 1440),
}

APPLE_CREATIVE_SPECS = {
    # (filename, width, height, safe_box (x, y, w, h), cross_diam, star_count, star_scale, star_gap, seed)
    "product-page-header-3840x1646.png": (3840, 1646, (1097, 493, 1646, 661), 520, 96, 3.6, 150, 1121),
    "search-results-3840x2560.png": (3840, 2560, (836, 765, 2168, 1030), 780, 118, 4.1, 165, 1129),
    "universal-5244x2950.png": (5244, 2950, (1921, 660, 1402, 962), 740, 150, 4.6, 195, 1137),
}

MAX_SCREENSHOT_BYTES = 8 * 1024 * 1024
MAX_FEATURE_GRAPHIC_BYTES = 15 * 1024 * 1024
MAX_PLAY_ICON_BYTES = 1024 * 1024


# ---------------------------------------------------------------- helpers
def hex_rgb(h: str) -> np.ndarray:
    return np.array([int(h[i:i + 2], 16) for i in (1, 3, 5)], np.float32) / 255.0


def arr_to_img(a: np.ndarray) -> Image.Image:
    return Image.fromarray((np.clip(a, 0, 1) * 255 + 0.5).astype(np.uint8), "RGB")


def draw_tracked_text(
    draw: ImageDraw.ImageDraw,
    cx: float,
    y: float,
    text: str,
    font,
    fill: tuple[int, int, int],
    anchor: str = "ms",
    tracking_em: float = 0.0,
) -> float:
    """Draw tracked text centered/aligned on `cx`; returns total advance width."""
    if not tracking_em:
        draw.text((cx, y), text, font=font, fill=fill, anchor=anchor)
        return float(draw.textlength(text, font=font))
    adv = [draw.textlength(ch, font=font) + tracking_em * font.size for ch in text]
    total = sum(adv) - tracking_em * font.size
    if anchor[0] == "m":
        x = cx - total / 2.0
    elif anchor[0] == "r":
        x = cx - total
    else:
        x = cx
    v = anchor[1]
    for ch, a in zip(text, adv):
        draw.text((x, y), ch, font=font, fill=fill, anchor="l" + v)
        x += a
    return float(total)


def fit_font(draw: ImageDraw.ImageDraw, font_name: str, text: str, max_px: int, start_size: int, min_size: int = 18):
    """Largest EB Garamond size <= start_size whose single-line width fits inside max_px."""
    for size in range(start_size, min_size - 1, -1):
        f = gi.font(font_name, size)
        if draw.textlength(text, font=f) <= max_px:
            return f
    return gi.font(font_name, min_size)


# ---------------------------------------------------------------- materials
_powder_polys_cache: list[list[tuple[float, float]]] | None = None


def powder_polygons() -> list[list[tuple[float, float]]]:
    """Parse exact six-petal rosette polygons from ornaments/powder.svg (96x168 tile)."""
    global _powder_polys_cache
    if _powder_polys_cache is None:
        svg = (WEB / "ornaments/powder.svg").read_text(encoding="utf-8")
        polys: list[list[tuple[float, float]]] = []
        for sub in re.findall(r"M([^Z]+)Z", svg):
            nums = [float(v) for v in re.findall(r"-?\d+(?:\.\d+)?", sub)]
            polys.append([(nums[i], nums[i + 1]) for i in range(0, len(nums) - 1, 2)])
        _powder_polys_cache = polys
    return _powder_polys_cache


def plaster_bg(w: int, h: int, dark: bool) -> np.ndarray:
    """Cover-fit the parish plaster wall tinted cleanly for Nave or Apse plate ground."""
    tex_path = WEB / ("plaster-wide.jpg" if w > h else "plaster.jpg")
    im = Image.open(tex_path).convert("L")
    scale = max(w / im.width, h / im.height)
    nw, nh = round(im.width * scale), round(im.height * scale)
    im = im.resize((nw, nh), Image.LANCZOS)
    x0, y0 = (nw - w) // 2, (nh - h) // 2
    p = np.asarray(im.crop((x0, y0, x0 + w, y0 + h)), np.float32)
    p = (p - p.mean()) / (p.std() + 1e-6)
    if dark:
        # Settled post-Compline night plaster so the Apse UI stands out gently.
        clouds = np.clip(p * 0.16 + 0.35, 0, 1)[..., None]
        col = hex_rgb("#0d1522") * (1 - clouds) + hex_rgb("#162335") * clouds
        return np.clip(col, 0, 1)
    # Half-step warmer than Nave #faf3e9 so the inset page separates without looking boxed.
    clouds = np.clip(-p * 0.14 + 0.12, 0, 1)[..., None]
    col = hex_rgb("#f3eadb") * (1 - clouds) + hex_rgb("#e5d7c2") * clouds
    return np.clip(col, 0, 1)


def apply_rosette_powder(base: np.ndarray, tile_scale: float, alpha: float = 0.055) -> np.ndarray:
    """Tile the exact ornaments/powder.svg six-petal rosette lattice softly across Nave plaster."""
    h, w = base.shape[:2]
    tw = max(16, round(96 * tile_scale))
    th = max(28, round(168 * tile_scale))
    ss = 2
    tile = Image.new("L", (tw * ss, th * ss), 0)
    d = ImageDraw.Draw(tile)
    sx = (tw * ss) / 96.0
    sy = (th * ss) / 168.0
    for poly in powder_polygons():
        d.polygon([(x * sx, y * sy) for x, y in poly], fill=255)
    tile_arr = np.asarray(tile.resize((tw, th), Image.LANCZOS), np.float32) / 255.0
    # Center the lattice horizontally on the plate so rosettes balance symmetrically.
    reps_y = h // th + 2
    reps_x = w // tw + 2
    tiled = np.tile(tile_arr, (reps_y, reps_x))
    ox = ((reps_x * tw - w) // 2) % tw
    m = tiled[:h, ox:ox + w] * alpha
    return np.clip(base * (1 - m[..., None]) + hex_rgb("#8b1a1a") * m[..., None], 0, 1)


def vaulted_sky(w: int, h: int, bottom_scrim: float = 0.0) -> np.ndarray:
    """Parish apse sky (#172231 -> #233440 -> #2f474d) with seamless sky-wash.jpg brushwork."""
    yy, xx = np.mgrid[0:h, 0:w].astype(np.float32)
    deep, sky, low = (hex_rgb(c) for c in gi.CARD_SKY)
    t = (0.28 + 0.72 * np.clip((yy / h - 0.10) / 0.80, 0, 1))[..., None]
    col = deep * (1 - t) + sky * t
    r = np.hypot((xx - w / 2.0) / (0.85 * w / 2.0 * 1.2), (yy - h) / (0.60 * h * 1.2))
    glow = np.clip(1.0 - r, 0, 1)[..., None] * 0.85
    col = col * (1 - glow) + low * glow

    # sky-wash.jpg is vertically mirrored at height//2 for tall CSS tiling; cropping to its
    # un-mirrored upper half gives one unbroken sweep of diagonal brushwork across wide canvases.
    wash = Image.open(WEB / "sky-wash.jpg").convert("L")
    wash = wash.crop((0, 0, wash.width, wash.height // 2))
    k = max(w / wash.width, h / wash.height)
    nw, nh = max(w, round(wash.width * k)), max(h, round(wash.height * k))
    wash_rs = wash.resize((nw, nh), Image.LANCZOS)
    x0, y0 = (nw - w) // 2, (nh - h) // 2
    b = (np.asarray(wash_rs.crop((x0, y0, x0 + w, y0 + h)), np.float32) / 255.0)[..., None]
    b = 0.5 + (b - 0.5) * 0.85
    soft = np.where(
        b < 0.5,
        2 * col * b + col * col * (1 - 2 * b),
        2 * col * (1 - b) + np.sqrt(np.clip(col, 0, 1)) * (2 * b - 1),
    )
    if bottom_scrim > 0:
        # Quiet darkening toward the lower edge where Apple places gradient/title overlays.
        scrim = np.clip((yy / h - 0.68) / 0.32, 0, 1) ** 1.6 * bottom_scrim
        soft = soft * (1 - scrim[..., None]) + hex_rgb("#101a26") * scrim[..., None]
    return np.clip(soft, 0, 1)


_leaf_tile_cache: dict[int, np.ndarray] = {}
_cross_mask_cache: np.ndarray | None = None


def leaf_texture(w: int, h: int, seed: int, amount: float = 1.0) -> np.ndarray:
    """Hand-laid gold-leaf unevenness multiplier from genicons.gold_leaf()."""
    y = _leaf_tile_cache.get(seed)
    if y is None:
        raw = gi.gold_leaf(seed=seed, cell=70, angle=4).mean(axis=2)
        y = raw / (raw.mean() + 1e-6)
        _leaf_tile_cache[seed] = y
    tiled = np.tile(y, (h // y.shape[0] + 1, w // y.shape[1] + 1))[:h, :w]
    return (1.0 + (tiled - 1.0) * amount)[..., None]


def stamp_leaf_stars(
    base: np.ndarray,
    seed: int,
    count: int,
    scale: float,
    reserves: list[tuple[float, float, float, float]],
    gap: float,
    bottom_fade_start: float = 1.0,
) -> np.ndarray:
    """Place genstars' hand-drawn gold-leaf stars outside all painter's reserves."""
    h, w = base.shape[:2]
    rng = np.random.default_rng(seed)
    pts: list[tuple[float, float]] = []
    tries = 0
    pad = max(12.0, gap * 0.25)
    while len(pts) < count and tries < 40000:
        tries += 1
        x = rng.uniform(-pad * 0.3, w + pad * 0.3)
        y = rng.uniform(-pad * 0.3, h + pad * 0.3)
        if any(a <= x <= b and c <= y <= e for a, c, b, e in reserves):
            continue
        if all((x - px) ** 2 + (y - py) ** 2 > gap * gap for px, py in pts):
            pts.append((x, y))

    # Supersample 2x for crisp star points (cap internal memory on 5K canvases).
    ss = 2 if w <= 3000 else 1
    layer = Image.new("L", (w * ss, h * ss), 0)
    d = ImageDraw.Draw(layer)
    for x, y in pts:
        _, _, _, leaf, poly = genstars.star(rng, 0, 0)
        fade = 1.0
        if bottom_fade_start < 1.0 and y / h > bottom_fade_start:
            fade = max(0.18, 1.0 - ((y / h - bottom_fade_start) / (1.0 - bottom_fade_start)) * 0.82)
        alpha = round(255 * min(1.0, (leaf * 0.90 + 0.08) * fade))
        d.polygon(
            [((x + poly[i] * scale) * ss, (y + poly[i + 1] * scale) * ss) for i in range(0, len(poly), 2)],
            fill=alpha,
        )
    if ss > 1:
        layer = layer.resize((w, h), Image.LANCZOS)
    m = np.asarray(layer, np.float32) / 255.0
    col = np.clip(hex_rgb(gi.CARD_LEAF) * leaf_texture(w, h, seed + 1, 1.4), 0, 1)
    return np.clip(base * (1 - m[..., None]) + col * m[..., None], 0, 1)


def _chipped_cross_mask() -> np.ndarray:
    global _cross_mask_cache
    if _cross_mask_cache is None:
        ring, cross = gi.marks()
        _cross_mask_cache = np.clip(
            gi.chipped(ring, 81, 0.04, 5) + gi.chipped(cross, 82, 0.035, 5, rmin=0.6 * gi.REACH),
            0,
            1,
        )
    return _cross_mask_cache


def stamp_consecration_cross(base: np.ndarray, cx: float, cy: float, diam_px: float, seed: int = 3) -> np.ndarray:
    """Stamp genicons' chipped matte gold-leaf consecration cross with subtle gesso relief."""
    m = _chipped_cross_mask()
    n = max(32, round(gi.N * diam_px / (2 * gi.RING_OUT)))
    m_rs = np.asarray(Image.fromarray((m * 255).astype(np.uint8)).resize((n, n), Image.LANCZOS), np.float32) / 255.0
    h, w = base.shape[:2]
    x0, y0 = round(cx - n / 2.0), round(cy - n / 2.0)
    x1, y1 = x0 + n, y0 + n
    sh_sigma = max(2.0, diam_px * 0.042)
    sh_shift = max(1, round(diam_px * 0.017))
    pad = int(round(sh_sigma * 4.0)) + sh_shift + 16
    px0, py0 = max(0, x0 - pad), max(0, y0 - pad)
    px1, py1 = min(w, x1 + pad), min(h, y1 + pad)
    if px1 <= px0 or py1 <= py0:
        return base
    ph, pw = py1 - py0, px1 - px0
    patch = np.zeros((ph, pw), np.float32)
    ix0, iy0 = max(px0, x0), max(py0, y0)
    ix1, iy1 = min(px1, x1), min(py1, y1)
    if ix1 <= ix0 or iy1 <= iy0:
        return base
    patch[iy0 - py0:iy1 - py0, ix0 - px0:ix1 - px0] = m_rs[iy0 - y0:iy1 - y0, ix0 - x0:ix1 - x0]
    ys = np.nonzero((patch > 0.05).any(axis=1))[0]
    if len(ys) == 0:
        return base
    t = np.clip((np.arange(ph, dtype=np.float32) - ys.min()) / max(ys.max() - ys.min(), 1), 0, 1)[:, None, None]
    t = np.clip((t - 0.15) / 0.55, 0, 1)
    col = (hex_rgb(gi.CARD_LEAF_HI) * (1 - t) + hex_rgb(gi.CARD_LEAF) * t) * leaf_texture(pw, ph, seed)
    # Soft cast shadow beneath the raised leaf, computed strictly inside the padded patch.
    shade = ndi.gaussian_filter(patch, sh_sigma) * 0.28
    shifted = np.zeros_like(shade)
    if sh_shift < ph:
        shifted[sh_shift:, :] = shade[:ph - sh_shift, :]
    sub = base[py0:py1, px0:px1]
    out_sub = sub * (1 - shifted)[..., None]
    out_sub = out_sub * (1 - patch[..., None]) + np.clip(col, 0, 1) * patch[..., None]
    # Low gesso relief from upper left.
    lit = gi.relief(patch, soft=max(1.0, diam_px / 140.0), strength=1.2, amount=0.07)
    lit_out = np.clip(out_sub * lit[..., None], 0, 1)
    out_sub = np.where(patch[..., None] > 0.02, lit_out * patch[..., None] + out_sub * (1 - patch[..., None]), out_sub)
    out = base.copy()
    out[py0:py1, px0:px1] = out_sub
    return out


def stamp_frieze(base: np.ndarray, y0: float, y1: float, ss: float = 2.0, seed: int = 9) -> np.ndarray:
    """Home's green-earth, oxblood, and matte-leaf frieze with subtle hand wander."""
    h, w = base.shape[:2]
    tex = Image.open(WEB / "plaster-panel.jpg").convert("L").resize((w, max(h, round(w * 2126 / 800))), Image.LANCZOS)
    t = (np.asarray(tex, np.float32) / 255.0)[:h, :w]
    t = ((t - t.mean()) / (t.std() + 1e-6))[..., None]
    yy = np.arange(h, dtype=np.float32)[:, None]
    wander = ndi.gaussian_filter(np.random.default_rng(seed).standard_normal((2, w)), (0, 65 * ss)) * (16 * ss)
    out = base.copy()

    def band(a: float, b: float, colour: np.ndarray, alpha: float, wa: int, wb: int) -> None:
        m = (
            np.clip((yy - (a + wander[wa][None, :] * 0.25)) + 0.5, 0, 1)
            * np.clip(((b + wander[wb][None, :] * 0.25) - yy) + 0.5, 0, 1)
        )
        out[:] = out * (1 - m[..., None] * alpha) + colour * (m[..., None] * alpha)

    sh = np.clip(1 - np.abs(yy - (y0 + y1) / 2.0) / ((y1 - y0) / 2.0 + 7 * ss), 0, 1) ** 0.5
    out *= (1 - 0.10 * ndi.gaussian_filter(np.repeat(sh, w, axis=1), 3 * ss))[..., None]
    band(y0, y1, np.clip(hex_rgb(gi.FRIEZE_GROUND) * (1 + 0.035 * t), 0, 1), 1.0, 0, 1)
    bar = max(2.0, (y1 - y0) * 0.095)
    fillet = max(1.0, (y1 - y0) * 0.038)
    band(y0, y0 + bar, hex_rgb(gi.FRIEZE_RULE), 0.95, 0, 0)
    band(y1 - bar, y1, hex_rgb(gi.FRIEZE_RULE), 0.95, 1, 1)
    band(y0 + bar + fillet * 1.4, y0 + bar + fillet * 2.4, hex_rgb(gi.FRIEZE_INK) * 0.86, 0.55, 0, 0)
    band(y1 - bar - fillet * 2.4, y1 - bar - fillet * 1.4, hex_rgb(gi.FRIEZE_INK) * 0.86, 0.55, 1, 1)
    return np.clip(out, 0, 1)


# ---------------------------------------------------------------- banners & icons
def render_play_feature_graphic() -> Image.Image:
    """Google Play mandatory Feature Graphic: 1024x500 RGB (Concept A: Apse Vault & Frieze)."""
    W, H, ss = 1024, 500, 2
    w, h = W * ss, H * ss
    sky = vaulted_sky(w, h)
    # Frieze sits cleanly inside Play's central 80% safe box (y <= 450) with calm sky bleed below.
    y0, y1 = 408 * ss, 448 * ss
    # Generous painter's reserves clearing the cross, all three text lines, and the frieze.
    reserves = [
        (434 * ss, 28 * ss, 590 * ss, 174 * ss),     # Consecration cross
        (170 * ss, 168 * ss, 854 * ss, 398 * ss),    # Title + subtitle + quiet offline line
        (-20 * ss, y0 - 20 * ss, w + 20 * ss, h + 20 * ss),  # Frieze & bottom bleed
    ]
    a = stamp_leaf_stars(sky, seed=1117, count=42, scale=1.45 * ss, reserves=reserves, gap=58 * ss)
    a = stamp_consecration_cross(a, 512 * ss, 102 * ss, 94 * ss, seed=3)
    a = stamp_frieze(a, y0, y1, ss=ss, seed=9)

    img = arr_to_img(a)
    d = ImageDraw.Draw(img)
    d.text((512 * ss, 256 * ss), "Daily Office", font=gi.font("eb-garamond-regular", 96 * ss),
           fill=(239, 233, 216), anchor="ms")
    d.text((512 * ss, 322 * ss), "The Benedictine Divine Office of the Western Rite",
           font=gi.font("eb-garamond-italic", 32 * ss), fill=(217, 189, 132), anchor="ms")
    d.text((512 * ss, 366 * ss), "Lauds through Compline  ·  Free & offline",
           font=gi.font("eb-garamond-regular", 23 * ss), fill=(186, 177, 155), anchor="ms")

    f_fr = gi.font("eb-garamond-regular", 19 * ss)
    label = "PRAY THE HOURS"
    tw = draw_tracked_text(d, 512 * ss, 435 * ss, label, f_fr, (236, 217, 160), anchor="ms", tracking_em=0.25)
    half = tw / 2.0
    for side in (-1, 1):
        cx, cy, r = 512 * ss + side * (half + 24 * ss), 428 * ss, 4.5 * ss
        d.polygon([(cx, cy - r), (cx + r, cy), (cx, cy + r), (cx - r, cy)], fill=(236, 217, 160))

    return img.resize((W, H), Image.LANCZOS).convert("RGB")


def render_play_icon() -> Image.Image:
    """Google Play 512x512 high-resolution app icon from genicons' apse tile."""
    canonical = WEB / "icons/icon-512.png"
    if canonical.is_file():
        with Image.open(canonical) as im:
            icon = im.convert("RGB")
        if icon.size == (512, 512):
            return icon
    night, _ = gi.apse()
    return gi.to_image(gi.tile(night)).resize((512, 512), Image.LANCZOS).convert("RGB")


def render_apple_creative_asset(
    w: int,
    h: int,
    safe_box: tuple[int, int, int, int],
    cross_diam: int,
    star_count: int,
    star_scale: float,
    star_gap: float,
    seed: int,
) -> Image.Image:
    """Wordless Concept A Apple Creative Asset respecting Apple's exact art safe area."""
    sx, sy, sw, sh = safe_box
    cx = sx + sw / 2.0
    cy = sy + sh / 2.0
    # Painter's reserve comfortably encircling the consecration cross so no star crowds the ring.
    r_res = cross_diam * 0.68
    reserves = [(cx - r_res, cy - r_res, cx + r_res, cy + r_res)]
    sky = vaulted_sky(w, h, bottom_scrim=0.26)
    a = stamp_leaf_stars(
        sky,
        seed=seed,
        count=star_count,
        scale=star_scale,
        reserves=reserves,
        gap=star_gap,
        bottom_fade_start=0.72,
    )
    a = stamp_consecration_cross(a, cx, cy, float(cross_diam), seed=3)
    return arr_to_img(a).convert("RGB")


def write_banners(play_out: Path | None, apple_out: Path | None) -> None:
    if play_out is not None:
        play_out.mkdir(parents=True, exist_ok=True)
        fg = render_play_feature_graphic()
        fg_path = play_out / "feature-graphic-1024x500.png"
        fg.save(fg_path, optimize=True)
        print("wrote", fg_path)

        icon = render_play_icon()
        icon_path = play_out / "app-icon-512x512.png"
        icon.save(icon_path, optimize=True)
        print("wrote", icon_path)

    if apple_out is not None:
        apple_out.mkdir(parents=True, exist_ok=True)
        for name, (w, h, safe_box, diam, count, scale, gap, seed) in APPLE_CREATIVE_SPECS.items():
            img = render_apple_creative_asset(w, h, safe_box, diam, count, scale, gap, seed)
            out_path = apple_out / name
            img.save(out_path, optimize=True)
            print("wrote", out_path)


# ---------------------------------------------------------------- illuminated phone plates
def compose_phone_plate(
    raw_path: Path,
    spec: PlateSpec,
    target_size: tuple[int, int],
    platform: str,
) -> Image.Image:
    """Compose a Restrained Illuminated Book-Plate (zero hardware bezels, zero bottom clipping).

    Fits the entire trimmed UI cleanly inside the plaster plate below a quiet EB Garamond
    kicker, headline, italic micro-line, and parish terracotta/gilt lozenge hairline.
    """
    W, H = target_size
    s = W / 1206.0  # reference unit: iPhone 6.3" width

    bg = plaster_bg(W, H, dark=spec.dark)
    if not spec.dark:
        bg = apply_rosette_powder(bg, tile_scale=1.32 * s, alpha=0.055)
    canvas = arr_to_img(bg)
    d = ImageDraw.Draw(canvas)

    # Typography calibrated to stay crisp at both full view and ~116px search thumbnails.
    is_short_aspect = (H / W) < 1.95  # Android 9:16 (1.778) vs iPhone 6.3"/6.9" (2.174)
    header_scale = 0.90 if is_short_aspect else 1.0

    f_kicker = gi.font("eb-garamond-regular", round(36 * s * header_scale))
    max_text_w = round(W * 0.88)
    f_head = fit_font(d, "eb-garamond-regular", spec.headline, max_text_w, round(76 * s * header_scale), round(52 * s))
    f_micro = fit_font(d, "eb-garamond-italic", spec.micro, max_text_w, round(40 * s * header_scale), round(30 * s))

    c_kicker = (216, 188, 116) if spec.dark else (147, 65, 44)
    c_head = (239, 233, 216) if spec.dark else (36, 28, 23)
    c_micro = (184, 175, 155) if spec.dark else (107, 93, 84)
    c_rule = (168, 134, 82) if spec.dark else (168, 90, 72)
    c_loz = (216, 188, 116) if spec.dark else (154, 115, 40)

    y_kicker = round((118 if is_short_aspect else 142) * s)
    y_head = round((214 if is_short_aspect else 252) * s)
    y_micro = round((286 if is_short_aspect else 334) * s)
    y_rule = round((338 if is_short_aspect else 394) * s)

    draw_tracked_text(d, W / 2.0, y_kicker, spec.kicker.upper(), f_kicker, c_kicker, anchor="ms", tracking_em=0.18)
    d.text((W / 2.0, y_head), spec.headline, font=f_head, fill=c_head, anchor="ms")
    d.text((W / 2.0, y_micro), spec.micro, font=f_micro, fill=c_micro, anchor="ms")

    # Parish terracotta/gold hairline broken by a centered gilt lozenge.
    rule_w = max(2, round(2 * s))
    loz_r = round(7.5 * s)
    gap_loz = round(24 * s)
    d.line((round(W * 0.22), y_rule, W / 2.0 - gap_loz, y_rule), fill=c_rule, width=rule_w)
    d.line((W / 2.0 + gap_loz, y_rule, round(W * 0.78), y_rule), fill=c_rule, width=rule_w)
    d.polygon(
        [(W / 2.0, y_rule - loz_r), (W / 2.0 + loz_r, y_rule), (W / 2.0, y_rule + loz_r), (W / 2.0 - loz_r, y_rule)],
        fill=c_loz,
    )

    # Load and gently trim blank top status-bar area on iOS; Android has zero top inset.
    with Image.open(raw_path) as im:
        shot = im.convert("RGB")
    trim_top = round(shot.height * spec.ios_top_trim) if platform == "ios" else 0
    if trim_top > 0:
        shot = shot.crop((0, trim_top, shot.width, shot.height))

    # Uniformly fit the ENTIRE trimmed UI inside the remaining box with clean margins on all 4 sides
    # so zero lines of prayer text or arch bottom borders are ever clipped.
    top_y = y_rule + round((40 if is_short_aspect else 48) * s)
    bot_pad = round((36 if is_short_aspect else 44) * s)
    min_side_pad = round(68 * s)
    avail_h = H - top_y - bot_pad
    avail_w = W - 2 * min_side_pad
    fit_scale = min(avail_w / shot.width, avail_h / shot.height)
    dw = round(shot.width * fit_scale)
    dh = round(shot.height * fit_scale)
    dx = (W - dw) // 2
    dy = top_y + (avail_h - dh) // 2
    shot_rs = shot.resize((dw, dh), Image.LANCZOS)

    # Whisper ambient paper shadow beneath the flat inset plate.
    r_corner = round(30 * s)
    shadow = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    sd = ImageDraw.Draw(shadow)
    sh_alpha = 115 if spec.dark else 46
    sd.rounded_rectangle(
        (dx - round(2 * s), dy + round(8 * s), dx + dw + round(2 * s), dy + dh + round(14 * s)),
        radius=r_corner,
        fill=(10, 8, 6, sh_alpha),
    )
    shadow = shadow.filter(ImageFilter.GaussianBlur(round(20 * s)))
    canvas = Image.alpha_composite(canvas.convert("RGBA"), shadow).convert("RGB")

    # Crisp 4-corner rounded clip + fine 1px architectural hairline edge.
    mask = Image.new("L", (dw, dh), 0)
    ImageDraw.Draw(mask).rounded_rectangle((0, 0, dw - 1, dh - 1), radius=r_corner, fill=255)
    canvas.paste(shot_rs, (dx, dy), mask)

    d2 = ImageDraw.Draw(canvas)
    edge_col = (84, 103, 127) if spec.dark else (204, 189, 170)
    d2.rounded_rectangle((dx, dy, dx + dw - 1, dy + dh - 1), radius=r_corner, outline=edge_col, width=max(2, round(1.8 * s)))
    return canvas.convert("RGB")


def flatten_full_bleed(raw_path: Path, expected_size: tuple[int, int]) -> Image.Image:
    """Flatten a tablet raw capture to strict opaque 24-bit RGB at exact expected dimensions."""
    with Image.open(raw_path) as im:
        shot = im.convert("RGB")
    if shot.size != expected_size:
        raise SystemExit(
            f"{raw_path}: size is {shot.size[0]}x{shot.size[1]}, expected {expected_size[0]}x{expected_size[1]}"
        )
    return shot


# ---------------------------------------------------------------- pipelines
def build_ios(raw: Path, out: Path, with_creative: bool = True) -> None:
    """Build iPhone 6.3", iPhone 6.9" (Illuminated Plates), iPad 13" (Full-Bleed), and Creative Assets."""
    for folder, size in IOS_SIZES.items():
        src_dir = raw / folder
        if not src_dir.is_dir():
            # Allow flat raw directory for single-device testing if prefixed (e.g. ipad-home-nave.png).
            if folder == "ipad-13" and (raw / "ipad-home-nave.png").is_file():
                src_dir = raw
            elif folder == "iphone-6.3" and (raw / "home-nave.png").is_file():
                src_dir = raw
            else:
                raise SystemExit(f"Missing raw iOS store folder: {src_dir}")
        dst_dir = out / folder
        dst_dir.mkdir(parents=True, exist_ok=True)
        for old in dst_dir.glob("*.png"):
            old.unlink()
        for n, slug in enumerate(IOS_ORDER, 1):
            spec = PLATES[slug]
            prefix = "ipad-" if folder == "ipad-13" and not (src_dir / f"{slug}.png").is_file() else ""
            src = src_dir / f"{prefix}{slug}.png"
            if not src.is_file():
                raise SystemExit(f"Missing raw iOS store shot: {src}")
            if folder == "ipad-13":
                img = flatten_full_bleed(src, size)
            else:
                img = compose_phone_plate(src, spec, size, platform="ios")
            dst = dst_dir / f"{n}-{slug}.png"
            img.save(dst, optimize=True)
            print("wrote", dst)

    if with_creative:
        write_banners(play_out=None, apple_out=out / "creative-assets")


def build_play(raw: Path, out: Path, with_banners: bool = True) -> None:
    """Build Google Play Phone (Illuminated Plates), 7" & 10" Landscape Tablets (Full-Bleed), Alternates & Banners."""
    prefix_map = {"phone": "phone", "tablet-7": "tablet7", "tablet-10": "tablet10"}
    alt_dir = out / "alternates"
    alt_dir.mkdir(parents=True, exist_ok=True)

    for folder, size in PLAY_SIZES.items():
        pfx = prefix_map[folder]
        dst_dir = out / folder
        dst_dir.mkdir(parents=True, exist_ok=True)
        for old in dst_dir.glob("*.png"):
            old.unlink()
        for n, slug in enumerate(PLAY_ORDER, 1):
            src = raw / f"{pfx}-{slug}.png"
            if not src.is_file():
                raise SystemExit(f"Missing raw Android store shot: {src}")
            if folder == "phone":
                img = compose_phone_plate(src, PLATES[slug], size, platform="android")
            else:
                img = flatten_full_bleed(src, size)
            dst = dst_dir / f"{n}-{slug}.png"
            img.save(dst, optimize=True)
            print("wrote", dst)

        for slug in PLAY_ALTERNATES:
            src = raw / f"{pfx}-{slug}.png"
            if src.is_file():
                if folder == "phone":
                    img = compose_phone_plate(src, PLATES[slug], size, platform="android")
                else:
                    img = flatten_full_bleed(src, size)
                dst = alt_dir / f"{pfx}-alt-{slug}.png"
                img.save(dst, optimize=True)
                print("wrote", dst)

    if with_banners:
        write_banners(play_out=out, apple_out=None)


def is_effectively_blank(img: Image.Image) -> bool:
    """Sanity check: reject any solid-color / undrawn PNG."""
    grey = img.convert("L").resize((min(360, img.width), min(360, img.height)), Image.BILINEAR)
    hist = grey.histogram()
    common = max(range(256), key=hist.__getitem__)
    near = sum(hist[max(0, common - 8):common + 9])
    total = grey.width * grey.height
    return (total - near) / total < 0.005


def validate_tree(root: Path) -> list[str]:
    """Validate every PNG under root against Apple App Store and Google Play rules."""
    errors: list[str] = []
    pngs = sorted(root.rglob("*.png"))
    if not pngs:
        return [f"No PNG files found under {root}"]

    for p in pngs:
        rel = p.relative_to(root).as_posix()
        size_bytes = p.stat().st_size
        with Image.open(p) as im:
            mode, dims = im.mode, im.size
            blank = is_effectively_blank(im)

        if mode != "RGB":
            errors.append(f"{rel}: mode is {mode!r}, expected 'RGB' (no alpha channel)")
        if blank:
            errors.append(f"{rel}: image appears blank (single flat colour)")

        # Check exact dimension and size rules by asset class.
        name = p.name
        parent = p.parent.name
        if name == "feature-graphic-1024x500.png":
            if dims != (1024, 500):
                errors.append(f"{rel}: {dims} != (1024, 500)")
            if size_bytes > MAX_FEATURE_GRAPHIC_BYTES:
                errors.append(f"{rel}: {size_bytes} bytes exceeds 15 MB limit")
        elif name == "app-icon-512x512.png":
            if dims != (512, 512):
                errors.append(f"{rel}: {dims} != (512, 512)")
            if size_bytes > MAX_PLAY_ICON_BYTES:
                errors.append(f"{rel}: {size_bytes} bytes exceeds 1 MB limit")
        elif name in APPLE_CREATIVE_SPECS:
            ew, eh = APPLE_CREATIVE_SPECS[name][0], APPLE_CREATIVE_SPECS[name][1]
            if dims != (ew, eh):
                errors.append(f"{rel}: {dims} != ({ew}, {eh})")
        elif parent in IOS_SIZES:
            if dims != IOS_SIZES[parent]:
                errors.append(f"{rel}: {dims} != {IOS_SIZES[parent]}")
        elif parent in PLAY_SIZES:
            if dims != PLAY_SIZES[parent]:
                errors.append(f"{rel}: {dims} != {PLAY_SIZES[parent]}")
            if size_bytes > MAX_SCREENSHOT_BYTES:
                errors.append(f"{rel}: {size_bytes} bytes exceeds Play 8 MB screenshot limit")
        elif parent == "alternates":
            if name.startswith("phone-") and dims != PLAY_SIZES["phone"]:
                errors.append(f"{rel}: {dims} != {PLAY_SIZES['phone']}")
            elif name.startswith("tablet7-") and dims != PLAY_SIZES["tablet-7"]:
                errors.append(f"{rel}: {dims} != {PLAY_SIZES['tablet-7']}")
            elif name.startswith("tablet10-") and dims != PLAY_SIZES["tablet-10"]:
                errors.append(f"{rel}: {dims} != {PLAY_SIZES['tablet-10']}")
            if size_bytes > MAX_SCREENSHOT_BYTES:
                errors.append(f"{rel}: {size_bytes} bytes exceeds Play 8 MB screenshot limit")

    # Enforce per-folder slot counts where directories exist.
    for folder in IOS_SIZES:
        d = root / folder
        if d.is_dir():
            files = sorted(d.glob("*.png"))
            if len(files) != len(IOS_ORDER):
                errors.append(f"{folder}: found {len(files)} PNGs, expected {len(IOS_ORDER)}")
    for folder in PLAY_SIZES:
        d = root / folder
        if d.is_dir():
            files = sorted(d.glob("*.png"))
            if len(files) != len(PLAY_ORDER):
                errors.append(f"{folder}: found {len(files)} PNGs, expected {len(PLAY_ORDER)} (Play cap is 8)")
            if len(files) > 8:
                errors.append(f"{folder}: {len(files)} exceeds Google Play's 8-screenshot maximum")

    return errors


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    sub = parser.add_subparsers(dest="cmd", required=True)

    b = sub.add_parser("banners", help="Generate Play Feature Graphic, 512px icon, and Apple Creative Assets")
    b.add_argument("--out", type=Path, required=True)

    i = sub.add_parser("ios", help="Compose iOS store sets (iPhone 6.3/6.9 plates + iPad 13 full-bleed + Creative Assets)")
    i.add_argument("--raw", type=Path, required=True)
    i.add_argument("--out", type=Path, required=True)
    i.add_argument("--no-creative", action="store_true")

    p = sub.add_parser("play", help="Compose Google Play store sets (Phone plates + 7\"/10\" tablets + Feature Graphic + Icon)")
    p.add_argument("--raw", type=Path, required=True)
    p.add_argument("--out", type=Path, required=True)
    p.add_argument("--no-banners", action="store_true")

    v = sub.add_parser("validate", help="Validate dimensions, RGB mode, file size, and non-blank content")
    v.add_argument("dir", type=Path)

    args = parser.parse_args(argv)
    if args.cmd == "banners":
        write_banners(play_out=args.out / "play", apple_out=args.out / "ios/creative-assets")
        errs = validate_tree(args.out)
    elif args.cmd == "ios":
        build_ios(args.raw, args.out, with_creative=not args.no_creative)
        errs = validate_tree(args.out)
    elif args.cmd == "play":
        build_play(args.raw, args.out, with_banners=not args.no_banners)
        errs = validate_tree(args.out)
    else:
        errs = validate_tree(args.dir)

    if errs:
        for e in errs:
            print(f"ERROR: {e}", file=sys.stderr)
        return 1
    print("OK: all store media validated cleanly.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
