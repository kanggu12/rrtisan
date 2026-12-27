#!/usr/bin/env python3
"""Puts the pictures that test/ui/pictures.mjs took into their frames, for the README and docs: docs/assets/*.webp.

    python3 scripts/docs/pictures.py FOLDER_WITH_THE_SCREENSHOTS
"""

import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter, ImageFont

shots = Path(sys.argv[1])
root = Path(__file__).resolve().parent.parent.parent
out = root / "docs/assets"

# The desk of the program itself, behind a window that floats a little over it.
WIDTH, HEIGHT = 1408, 880
desk = Image.open(root / "web/src/assets/desk-dark.webp").convert("RGB")
k = max(WIDTH / desk.width, HEIGHT / desk.height)
desk = desk.resize((round(desk.width * k), round(desk.height * k)), Image.LANCZOS).crop((0, 0, WIDTH, HEIGHT))

for name in ["search", "cores", "steps", "map", "compare", "race", "study", "flight", "wind", "figure", "plain"]:
    shot = Image.open(shots / f"{name}.png").convert("RGB")
    x, y = (WIDTH - shot.width) // 2, (HEIGHT - shot.height) // 2
    box = (x - 2, y - 2, x + shot.width + 1, y + shot.height + 1)
    shade = Image.new("L", (WIDTH, HEIGHT), 0)
    ImageDraw.Draw(shade).rectangle((box[0], box[1] + 14, box[2], box[3] + 14), fill=170)
    page = desk.copy()
    page.paste("#000000", mask=shade.filter(ImageFilter.GaussianBlur(22)))
    ImageDraw.Draw(page).rectangle(box, outline="#4d4f52", width=2)
    page.paste(shot, (x, y))
    page.save(out / f"screen-{name}-dark.webp", quality=88, method=6)

# The figures of docs/studies.md, as the program saved them.
for f in sorted(shots.glob("study-*.png")):
    page = Image.open(f).convert("RGB")
    ImageDraw.Draw(page).rectangle((0, 0, page.width - 1, page.height - 1), outline="#3a3c3f")
    page.save(out / f"{f.stem}-dark.webp", quality=90, method=6)

# The drawings, on a page of either color.
for name in ["how-it-works", "architecture", "request"]:
    for theme in ["dark", "light"]:
        Image.open(shots / f"{name}-{theme}.png").convert("RGB").save(out / f"{name}-{theme}.webp", quality=90, method=6)

# The maps of the papers for docs/maps.md: every one flat and with height beside each other, two pairs in a row.
names = ["Winding pass", "Box trap", "Hooked walls", "Scattered rocks", "Cobblestones"]
names += ["Rubble", "Narrow slit", "Spiral", "Rooms", "Round columns"]
SIDE, GAP, HEAD = 470, 8, 52  # one picture, the room between two of a pair, and that of the name over them
# The letters of the pages.
font = ImageFont.truetype(root / "web/node_modules/pretendard/dist/public/static/Pretendard-SemiBold.otf", 26)
pair, wide = 2 * SIDE + GAP, 40
sheet = Image.new("RGB", (2 * pair + 3 * wide, 5 * (HEAD + SIDE + 24) + 32), "#0d0d0e")
draw = ImageDraw.Draw(sheet)
for i, name in enumerate(names):
    x, y = wide + i % 2 * (pair + wide), 16 + i // 2 * (HEAD + SIDE + 24)
    draw.text((x, y + HEAD - 16), name, "#ececee", font, anchor="ls")
    for k, d in enumerate(["2D", "3D"]):
        at = (x + k * (SIDE + GAP), y + HEAD)
        sheet.paste(Image.open(shots / f"paper-{i}-{d}.png").convert("RGB").resize((SIDE, SIDE), Image.LANCZOS), at)
        draw.rectangle((*at, at[0] + SIDE - 1, at[1] + SIDE - 1), outline="#3a3c3f")
sheet.save(out / "maps-of-the-papers-dark.webp", quality=88, method=6)

# Pictures of maps beside each other, two in a row, each with its words over it.
def side_by_side(name, words):
    wide, edge, line = 640, 24, 40
    pictures = [Image.open(shots / f"{name}-{i}.png").convert("RGB") for i in range(len(words))]
    high = round(wide * pictures[0].height / pictures[0].width)
    rows = len(words) // 2
    sheet = Image.new("RGB", (2 * wide + 3 * edge, rows * (high + line) + 2 * edge - 12 * (2 - rows)), "#0d0d0e")
    draw = ImageDraw.Draw(sheet)
    font = ImageFont.truetype(root / "web/node_modules/pretendard/dist/public/static/Pretendard-SemiBold.otf", 19)
    for i, said in enumerate(words):
        x, y = edge + i % 2 * (wide + edge), 8 + i // 2 * (high + line + edge // 2)
        draw.text((x, y + line - 13), str(i + 1), "#adadad", font, anchor="ls")
        draw.text((x + 22, y + line - 13), said, "#ececee", font, anchor="ls")
        sheet.paste(pictures[i].resize((wide, high), Image.LANCZOS), (x, y + line))
        draw.rectangle((x, y + line, x + wide - 1, y + line + high - 1), outline="#3a3c3f")
    sheet.save(out / f"{name}-dark.webp", quality=90, method=6)


# ApexRRT* at work, for docs/apex-rrt-star.md and the README: four moments of one search.
words = ["Two trees find a path", "Its corners go, one after the other", "Taut: it bends only where it touches"]
side_by_side("apex", words + ["The best of all, and where a better one could still be"])
# The same maze for a vehicle that turns on the spot and for one that needs room, for docs/turns.md.
side_by_side("turns", ["On the spot", "In arcs"])

# The moving picture, and one still of it for those who asked their system for less motion.
frames = [Image.open(f).convert("RGB") for f in sorted(shots.glob("hero-*.png"))]
for f in frames:
    ImageDraw.Draw(f).rectangle((0, 0, f.width - 1, f.height - 1), outline="#3a3c3f")
frames[0].save(out / "hero-dark.webp", save_all=True, append_images=frames[1:], duration=80, loop=0, quality=66, method=4, minimize_size=False)
frames[98].save(out / "hero-still-dark.webp", quality=88, method=6)
for f in sorted(out.glob("*.webp")):
    print(f"{f.name}: {f.stat().st_size // 1024} KB")
