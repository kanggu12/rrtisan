# The quiet picture behind the map: sheets of paper cut along the contour lines of a landscape and laid over each
# other, seen from above. Large curves and soft shadows only, so that the map in front stays the one thing to look at.
#
#   python art/desk.py dark src/assets/desk-dark.webp
#   python art/desk.py light src/assets/desk-light.webp
#
# It needs numpy, scipy and pillow; the app does not. Commit the two pictures.
import sys

import numpy as np
from PIL import Image
from scipy.ndimage import gaussian_filter

theme, out = sys.argv[1], sys.argv[2]
W, H = 2560, 1600
dark = theme == "dark"
# The darkest and the lightest tone the picture may have: words lie over it.
LOW, HIGH = (0.028, 0.125) if dark else (0.82, 0.955)

# A landscape of a few wide hills.
rng = np.random.default_rng(11)
y, x = np.mgrid[0:H, 0:W] / H
land = np.zeros((H, W))
for size, share in ((0.62, 1.0), (0.34, 0.3)):
    for _ in range(int(5 / size)):
        cx, cy, a = rng.uniform(-0.1, W / H + 0.1), rng.uniform(-0.1, 1.1), rng.uniform(-1, 1)
        sx, sy = size * rng.uniform(0.6, 1.2), size * rng.uniform(0.6, 1.2)
        turn = rng.uniform(0, np.pi)
        u = (x - cx) * np.cos(turn) + (y - cy) * np.sin(turn)
        v = -(x - cx) * np.sin(turn) + (y - cy) * np.cos(turn)
        land += share * a * np.exp(-((u / sx) ** 2) - (v / sy) ** 2)
land = (land - land.min()) / (land.max() - land.min())

sheets = 7
tone = np.full((H, W), 0.18)
for k in range(1, sheets):
    # Where this sheet lies, with a soft edge one pixel wide.
    slope = np.hypot(*np.gradient(land)) + 1e-9
    on = np.clip((land - k / sheets) / slope + 0.5, 0, 1)
    # Its shadow falls down and to the right on what lies below: a close one and a wide one.
    for blur, move, depth in ((8, 6, 0.26), (50, 30, 0.42)):
        fall = gaussian_filter(np.roll(on, (move, int(move * 0.7)), (0, 1)), blur, mode="nearest")
        tone *= 1 - depth * fall * (1 - on)
    # Light comes from the upper left: a sheet is brighter there, and its edge catches a little.
    face = 0.18 + 0.82 * k / (sheets - 1) - 0.16 * (x * H / W * 0.6 + y * 0.4)
    rim = np.clip(on - np.roll(on, (2, 2), (0, 1)), 0, 1)
    tone = tone * (1 - on) + (face + 0.1 * gaussian_filter(rim, 0.8)) * on

tone = np.clip((tone - tone.min()) / (tone.max() - tone.min()), 0, 1)
# Noise below one step of gray, against bands in the wide shades.
gray = (LOW + (HIGH - LOW) * tone) * 255 + rng.uniform(-0.5, 0.5, (H, W))
# Pure gray: the colours of a compressed picture are coarse, and any tint would show as patches.
gray = np.clip(gray + 0.5, 0, 255).astype(np.uint8)
Image.fromarray(np.stack([gray] * 3, -1)).save(out, quality=90, method=6)
