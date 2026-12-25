#!/usr/bin/env python3
"""Puts the pictures that test/ui/pictures.mjs took into their frames, for the README: docs/assets/*.webp.

    python3 scripts/pictures.py FOLDER_WITH_THE_SCREENSHOTS
"""

import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter

shots = Path(sys.argv[1])
root = Path(__file__).resolve().parent.parent
out = root / "docs/assets"

# The desk of the program itself, behind a window that floats a little over it.
WIDTH, HEIGHT = 1408, 880
desk = Image.open(root / "web/src/assets/desk-dark.webp").convert("RGB")
k = max(WIDTH / desk.width, HEIGHT / desk.height)
desk = desk.resize((round(desk.width * k), round(desk.height * k)), Image.LANCZOS).crop((0, 0, WIDTH, HEIGHT))

for name in ["search", "map", "compare", "race", "flight", "wind"]:
    shot = Image.open(shots / f"{name}.png").convert("RGB")
    x, y = (WIDTH - shot.width) // 2, (HEIGHT - shot.height) // 2
    box = (x - 2, y - 2, x + shot.width + 1, y + shot.height + 1)
    shade = Image.new("L", (WIDTH, HEIGHT), 0)
    ImageDraw.Draw(shade).rectangle((box[0], box[1] + 14, box[2], box[3] + 14), fill=170)
    page = desk.copy()
    page.paste("#000000", mask=shade.filter(ImageFilter.GaussianBlur(22)))
    ImageDraw.Draw(page).rectangle(box, outline="#4d4f52", width=2)
    page.paste(shot, (x, y))
    page.save(out / f"readme-{name}-dark.webp", quality=88, method=6)

# The drawings, on a page of either color.
for name in ["how-it-works", "architecture", "request"]:
    for theme in ["dark", "light"]:
        Image.open(shots / f"{name}-{theme}.png").convert("RGB").save(out / f"{name}-{theme}.webp", quality=90, method=6)

# The moving picture, and one still of it for those who asked their system for less motion.
frames = [Image.open(f).convert("RGB") for f in sorted(shots.glob("hero-*.png"))]
for f in frames:
    ImageDraw.Draw(f).rectangle((0, 0, f.width - 1, f.height - 1), outline="#3a3c3f")
frames[0].save(out / "hero-dark.webp", save_all=True, append_images=frames[1:], duration=80, loop=0, quality=66, method=4, minimize_size=False)
frames[56].save(out / "hero-still-dark.webp", quality=88, method=6)
for f in sorted(out.glob("*.webp")):
    print(f"{f.name}: {f.stat().st_size // 1024} KB")
