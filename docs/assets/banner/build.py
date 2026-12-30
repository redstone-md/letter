"""Makes every banner and the social preview. Run it with build.sh."""
import argparse
import subprocess
import sys
from pathlib import Path

from PIL import Image, ImageDraw

import motion
from calm import calm

HERE = Path(__file__).parent
WORK = HERE / "build"
REGION = (0.30, 0.66, 0.14, 0.80)


def run(*args):
    subprocess.run([sys.executable, *map(str, args)], cwd=HERE, check=True)


def corners(img):
    """Round corners, transparent, so the picture sits on any page."""
    w, h = img.size
    mask = Image.new("L", (w * 4, h * 4), 0)
    ImageDraw.Draw(mask).rounded_rectangle((0, 0, w * 4 - 1, h * 4 - 1), w * 4 // 80, fill=255)
    out = img.convert("RGBA")
    out.putalpha(mask.resize((w, h), Image.LANCZOS))
    return out


def social(out):
    """GitHub's preview of a link: small and seen for a moment, so it shows the logo instead of the desk."""
    big = WORK / "social.png"
    if not big.exists():
        run("social/render.py", big)
    Image.open(big).convert("RGB").resize((1280, 640), Image.LANCZOS).save(out / "social.png", optimize=True)


def main():
    a = argparse.ArgumentParser()
    a.add_argument("--out", type=Path, default=HERE.parent)
    a.add_argument("--samples", default=96)
    a.add_argument("--heap", action="store_true", help="let the letters fall anew instead of using heap.json")
    args = a.parse_args()
    WORK.mkdir(exist_ok=True)
    run("paper.py")
    if args.heap:
        run("heap.py")
    for theme in ("dark", "light"):
        for lang in ("en", "ru"):
            name = f"{theme}-{lang}"
            full, bare, lines = WORK / f"{name}.png", WORK / f"{name}-bare.png", WORK / "lines.json"
            scene = ("scene.py", "--theme", theme, "--lang", lang, "--samples", args.samples)
            if not full.exists():
                run(*scene, "--out", full, "--lines", lines)
            if not bare.exists():
                run(*scene, "--out", bare, "--bare", "--region", *REGION)
            sharp = Image.open(full).convert("RGB")
            empty = motion.paste_bare(sharp, Image.open(bare).convert("RGB"), REGION)
            picture, empty = calm(sharp), calm(empty)
            still = args.out / f"banner-{name}.webp"
            corners(picture).save(still, quality=90, method=6)
            moving = args.out / f"banner-{name}-motion.webp"
            count = motion.make(picture, empty, lines, corners, moving)
            print(name, still.stat().st_size, moving.stat().st_size, count, "frames", flush=True)
    social(args.out)


if __name__ == "__main__":
    main()
