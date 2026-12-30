"""Quiets the lowest part of the picture, so that the heap does not compete with the name."""
import numpy as np
from PIL import Image, ImageFilter

START, FULL = 0.83, 1.0  # from here down the letters lose focus and contrast, 0 to 1 from the top


def calm(picture):
    w, h = picture.size
    t = np.clip((np.arange(h) / h - START) / (FULL - START), 0, 1)
    t = (t * t * (3 - 2 * t))[:, None, None]
    sharp = np.asarray(picture, np.float32)
    soft, softer = (np.asarray(picture.filter(ImageFilter.GaussianBlur(w * r)), np.float32) for r in (0.0006, 0.0014))
    near = np.clip(t * 2, 0, 1)
    far = np.clip(t * 2 - 1, 0, 1)
    out = sharp + (soft - sharp) * near
    out += (softer - out) * far
    mean = np.asarray(picture.filter(ImageFilter.GaussianBlur(w * 0.06)), np.float32)
    out += (mean - out) * 0.32 * t
    return Image.fromarray(np.clip(out + 0.5, 0, 255).astype(np.uint8))
