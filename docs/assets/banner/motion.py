"""Turns two stills, with and without ribbons, into a film that plays once: the ribbons grow out of the letters."""
import json

import numpy as np
from PIL import Image

FPS, WIDTH = 30, 1920
WAIT, GROW, STAGGER, SETTLE = 0.5, 1.7, 0.3, 0.4
BAND = 0.0135  # half the width of a ribbon and a little more, in widths of the picture


def ease(t):
    t = min(max(t, 0.0), 1.0)
    return t * t * t * (t * (6 * t - 15) + 10)


def fields(lines, size):
    """For every pixel: how far along the nearest ribbon it lies (0 = letter) and how far beside it."""
    w, h = size
    y, x = np.mgrid[0:h, 0:w].astype(np.float32) + 0.5
    near, along, which = np.full((h, w), 1e9, np.float32), np.zeros((h, w), np.float32), np.zeros((h, w), np.uint8)
    for n, line in enumerate(lines):
        p = np.array(line[::-1], np.float32) * (w, h)
        step = np.hypot(*(p[1:] - p[:-1]).T)
        start = np.concatenate([[0], np.cumsum(step)])
        for i, (a, b) in enumerate(zip(p[:-1], p[1:])):
            d = (b - a) / step[i]
            t = np.clip((x - a[0]) * d[0] + (y - a[1]) * d[1], 0, step[i])
            dx, dy = x - a[0] - t * d[0], y - a[1] - t * d[1]
            far = np.hypot(dx, dy)
            hit = far < near
            near[hit], which[hit] = far[hit], n
            side = np.clip(dx * -d[1] + dy * d[0], -BAND * w, BAND * w)
            # The tip is cut on the slant, like the flags in the program.
            along[hit] = ((start[i] + t - 0.38 * side) / start[-1])[hit]
    return near / w, along, which


def frames(full, bare, lines):
    """From the picture without ribbons to the complete one, which is also the last frame."""
    near, along, which = fields(lines, full.size)
    soft = np.where(near < BAND, 0.004, 0.004 + (near - BAND) * 6)
    a, b = np.asarray(bare, np.float32), np.asarray(full, np.float32)
    grown = WAIT + GROW + (len(lines) - 1) * STAGGER
    yield bare
    for f in range(1, round((grown + SETTLE) * FPS)):
        time = f / FPS
        shown = np.zeros(near.shape, np.float32)
        for n in range(len(lines)):
            since = time - WAIT - n * STAGGER
            head = ease(since / GROW) * 1.12 - 0.06
            m = np.clip((head - along) / soft + 0.5, 0, 1) * ease(since / 0.3)
            shown = np.where(which == n, m, shown)
        # The faint light of the ribbons on the rest of the picture comes in last.
        shown += (1 - shown) * ease((time - grown) / SETTLE)
        yield Image.fromarray((a + (b - a) * shown[..., None] + 0.5).astype(np.uint8))
    yield full


def paste_bare(full, part, region):
    """The bare still is rendered only around the ribbons; its rim fades into the full one."""
    x0, _, _, y1 = region
    w, h = full.size
    left, top = round(x0 * w), h - round(y1 * h)
    y, x = np.mgrid[0:part.height, 0:part.width]
    rim = np.minimum.reduce([x, y, part.width - 1 - x, part.height - 1 - y]) / 30
    out = full.copy()
    out.paste(part, (left, top), Image.fromarray((np.clip(rim, 0, 1) * 255).astype(np.uint8)))
    return out


def make(full, bare, lines_file, finish, out, quality=88):
    size = (WIDTH, round(WIDTH * full.height / full.width))
    small = [i.resize(size, Image.LANCZOS) for i in (full, bare)]
    pics = [finish(f) for f in frames(*small, json.loads(lines_file.read_text()))]
    pics[0].save(out, save_all=True, append_images=pics[1:], duration=round(1000 / FPS), loop=1,
                 quality=quality, method=4, minimize_size=False, kmin=9, kmax=200)
    return len(pics)
