"""Generate the LiquidDock application icon (multi-size .ico + PNG preview)."""

from __future__ import annotations

import math
import os

from PIL import Image, ImageDraw, ImageFilter

SIZE = 1024
OUT_DIR = os.path.dirname(os.path.abspath(__file__))


def lerp(a, b, t):
    return tuple(int(a[i] + (b[i] - a[i]) * t) for i in range(3))


def rounded_mask(size, radius):
    mask = Image.new("L", (size, size), 0)
    d = ImageDraw.Draw(mask)
    d.rounded_rectangle((0, 0, size - 1, size - 1), radius=radius, fill=255)
    return mask


def radial_glow(canvas, center, radius, color, alpha):
    layer = Image.new("RGBA", canvas.size, (0, 0, 0, 0))
    d = ImageDraw.Draw(layer)
    steps = 36
    for i in range(steps, 0, -1):
        t = i / steps
        r = radius * t
        a = int(alpha * (1 - t) ** 2)
        d.ellipse(
            (center[0] - r, center[1] - r, center[0] + r, center[1] + r),
            fill=(*color, a),
        )
    canvas.alpha_composite(layer)


def make_icon():
    canvas = Image.new("RGBA", (SIZE, SIZE), (0, 0, 0, 0))

    # Rounded base with a diagonal aurora gradient.
    base = Image.new("RGBA", (SIZE, SIZE))
    px = base.load()
    c1 = (28, 20, 70)
    c2 = (9, 10, 28)
    c3 = (45, 24, 92)
    for y in range(SIZE):
        for x in range(SIZE):
            t = (x + y) / (2 * SIZE)
            if t < 0.5:
                col = lerp(c1, c3, t / 0.5)
            else:
                col = lerp(c3, c2, (t - 0.5) / 0.5)
            px[x, y] = (*col, 255)
    base.putalpha(rounded_mask(SIZE, 232))

    canvas.alpha_composite(base)

    # Colour fields.
    radial_glow(canvas, (230, 250), 560, (126, 92, 255), 190)
    radial_glow(canvas, (830, 330), 480, (41, 214, 255), 140)
    radial_glow(canvas, (520, 860), 520, (255, 79, 216), 120)

    # Subtle rim light.
    rim = Image.new("RGBA", (SIZE, SIZE), (0, 0, 0, 0))
    rd = ImageDraw.Draw(rim)
    rd.rounded_rectangle((16, 16, SIZE - 17, SIZE - 17), radius=220, outline=(255, 255, 255, 120), width=7)
    rd.rounded_rectangle((28, 28, SIZE - 29, SIZE - 29), radius=208, outline=(255, 255, 255, 40), width=3)
    canvas.alpha_composite(rim)

    # Glass dock capsule.
    cap = Image.new("RGBA", (SIZE, SIZE), (0, 0, 0, 0))
    cd = ImageDraw.Draw(cap)
    x0, y0, x1, y1 = 128, 620, 896, 856
    cap_h = y1 - y0
    for i in range(cap_h):
        t = i / cap_h
        a = int(150 - 70 * t)
        cd.line((x0, y0 + i, x1, y0 + i), fill=(255, 255, 255, a))
    mask = Image.new("L", (SIZE, SIZE), 0)
    ImageDraw.Draw(mask).rounded_rectangle((x0, y0, x1, y1), radius=cap_h // 2, fill=255)
    cap.putalpha(Image.composite(cap.getchannel("A"), Image.new("L", (SIZE, SIZE), 0), mask))
    canvas.alpha_composite(cap)

    # Big glossy rim on the capsule.
    rim2 = Image.new("RGBA", (SIZE, SIZE), (0, 0, 0, 0))
    rd2 = ImageDraw.Draw(rim2)
    rd2.rounded_rectangle((x0, y0, x1, y1), radius=cap_h // 2, outline=(255, 255, 255, 210), width=8)
    rd2.rounded_rectangle((x0 + 14, y0 + 14, x1 - 14, y1 - 14), radius=(cap_h - 28) // 2,
                          outline=(255, 255, 255, 70), width=4)
    canvas.alpha_composite(rim2)

    # Four app tiles inside the capsule, with highlights.
    colors = [(255, 208, 92), (72, 220, 190), (126, 140, 255), (255, 122, 190)]
    tile = 136
    gap = 38
    total = 4 * tile + 3 * gap
    tx = (SIZE - total) // 2
    ty = (y0 + y1) // 2 - tile // 2
    icons = Image.new("RGBA", (SIZE, SIZE), (0, 0, 0, 0))
    ids = ImageDraw.Draw(icons)
    for i, col in enumerate(colors):
        ix = tx + i * (tile + gap)
        ids.rounded_rectangle((ix, ty, ix + tile, ty + tile), radius=38,
                              fill=(*col, 255), outline=(255, 255, 255, 180), width=4)
        # inner shading
        ids.rounded_rectangle((ix + 10, ty + 10, ix + tile - 10, ty + tile - 10), radius=30,
                              fill=(255, 255, 255, 0), outline=(255, 255, 255, 60), width=3)
        # glossy top half
        ids.rounded_rectangle((ix + 12, ty + 10, ix + tile - 12, ty + tile // 2 - 12), radius=24,
                              fill=(255, 255, 255, 70))
    icons = icons.filter(ImageFilter.GaussianBlur(0.6))
    canvas.alpha_composite(icons)

    # A soft outer glow so the tile pops on any wallpaper.
    shadow = Image.new("RGBA", (SIZE, SIZE), (0, 0, 0, 0))
    ImageDraw.Draw(shadow).rounded_rectangle((26, 30, SIZE - 26, SIZE - 22), radius=230,
                                             fill=(20, 10, 40, 120))
    shadow = shadow.filter(ImageFilter.GaussianBlur(22))
    shadow.alpha_composite(canvas)
    return shadow


def main():
    icon = make_icon()
    icon.save(os.path.join(OUT_DIR, "icon.png"), "PNG")
    sizes = [(256, 256), (128, 128), (64, 64), (48, 48), (32, 32), (16, 16)]
    frames = []
    for size in sizes:
        frames.append(icon.resize(size, Image.LANCZOS))
    frames[0].save(
        os.path.join(OUT_DIR, "liquiddock.ico"),
        format="ICO",
        sizes=sizes,
        append_images=frames[1:],
    )
    print("wrote", os.path.join(OUT_DIR, "liquiddock.ico"))


if __name__ == "__main__":
    main()
