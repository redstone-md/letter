"""Draws the faces of the paper letters: fronts, backs and written sheets."""
import math
import random
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

from fonts import FONTS

HERE = Path(__file__).parent
OUT = HERE / "build" / "paper"
W, H = 1020, 720
INK = "#33416c"
# The accounts of the demo, with the colours the program gives them.
STAMPS = [("M", "#1d5fae"), ("O", "#a5372a"), ("At", "#6a43a8"), ("Sc", "#0f6f68"), ("C", "#9d2f69"), ("So", "#47546f")]
MAIL = [
    ("Harbour Print", "Quote 1187", "#ffffff"),
    ("PayService", "New terms", "#e9eefb"),
    ("Host Nord", "Invoice 2208", "#ffffff"),
    ("Sale, last day", "Save 40 %", "#f3eee2"),
    ("Cloud builds", "Weekly digest", "#cfd9f2"),
    ("Club Harbour", "Newsletter 51", "#f7f4ec"),
    ("Parcel desk", "Your order", "#ffffff"),
    ("Skylane", "Winter fares", "#8ea1d3"),
]
# The senders of the three rows with a yellow flag in the screenshot, from top to bottom.
SOURCES = [("Host Nord", "O", "#a5372a"), ("Маяк Домены", "At", "#6a43a8"), ("Причал Хостинг", "Ps", "#8a5a12")]


def font(size, weight="Medium"):
    return ImageFont.truetype(str(FONTS / f"Onest-{weight}.ttf"), size)


def save(img, name):
    """Every paper exists twice: the pale print is for the letters close to the lower edge."""
    img.save(OUT / f"{name}.png")
    plain = Image.new("RGB", img.size, img.getpixel((W // 2, 45)))
    Image.blend(img, plain, 0.6).save(OUT / f"{name}-pale.png")


def stamp(img, x, y, color, letter):
    """A perforated stamp of the program, turned a little, with its postmark."""
    w, h, r = 132, 156, 7
    s = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    d = ImageDraw.Draw(s)
    d.rectangle((0, 0, w, h), fill="#fdfdfb")
    d.rectangle((14, 14, w - 15, h - 15), fill=color)
    d.text((w / 2, h / 2), letter, font=font(68 if len(letter) == 1 else 54, "Bold"), fill="#ffffff", anchor="mm")
    for i in range(7):
        cx = (i + 0.5) * w / 7
        for cy in (0, h):
            d.ellipse((cx - r, cy - r, cx + r, cy + r), fill=(0, 0, 0, 0))
    for i in range(8):
        cy = (i + 0.5) * h / 8
        for cx in (0, w):
            d.ellipse((cx - r, cy - r, cx + r, cy + r), fill=(0, 0, 0, 0))
    shade = Image.new("RGBA", s.size, (20, 29, 56, 90))
    img.paste(shade, (x + 3, y + 4), s.getchannel("A").point(lambda a: a // 3))
    img.paste(s, (x, y), s)


def postmark(d, x, y):
    for r in (62, 44):
        d.ellipse((x - r, y - r, x + r, y + r), outline=INK, width=4)
    d.text((x, y), "28 DEC", font=font(19, "SemiBold"), fill=INK, anchor="mm")
    for i in range(4):
        pts = [(x + 62 + t * 6, y - 36 + i * 24 + 7 * math.sin(t / 2.6)) for t in range(34)]
        d.line(pts, fill=INK, width=4)


def front(n, name, subject, color):
    img = Image.new("RGB", (W, H), color)
    d = ImageDraw.Draw(img)
    if n % 4 == 1:
        for i in range(-2, 60):
            for band in ((0, 20), (H - 20, H)):
                x = i * 44
                d.polygon([(x, band[1]), (x + 20, band[1]), (x + 34, band[0]), (x + 14, band[0])],
                          fill="#1f4fd1" if i % 2 else "#a9bbea")
    d.text((64, 62), name, font=font(46, "Bold"), fill="#141d38")
    d.text((64, 122), subject, font=font(32), fill="#525d7c")
    for i, t in enumerate(("Mira Sol", "Harbour Street 4", "Northwind")):
        d.text((430, 400 + i * 62), t, font=font(48 if not i else 40, "SemiBold" if not i else "Regular"), fill="#2a3560")
    stamp(img, W - 200, 54, *reversed(STAMPS[n % 6]))
    postmark(d, W - 330, 140)
    save(img, f"front{n}")
    # Seen from below a face is mirrored, so the lower side gets a mirrored picture.
    save(img.transpose(Image.Transpose.FLIP_LEFT_RIGHT), f"under{n}")


def source(n, name, mark, color):
    """The front of a letter that a ribbon comes out of: only the sender, large."""
    img = Image.new("RGB", (W, H), "#fdfcf8")
    d = ImageDraw.Draw(img)
    d.text((64, 70), name, font=font(74, "Bold"), fill="#141d38")
    stamp(img, W - 200, 60, color, mark)
    img.save(OUT / f"source{n}.png")


def back(n, color):
    img = Image.new("RGB", (W, H), color)
    d = ImageDraw.Draw(img)
    line = tuple(int(c * 0.84) for c in img.getpixel((0, 0)))
    # The flap ends in the middle; the lower seams run up to it and stop there.
    for a, b in (((0, 0), (W * .5, H * .6)), ((W, 0), (W * .5, H * .6)),
                 ((0, H), (W * .4545, H * .5455)), ((W, H), (W * .5455, H * .5455))):
        d.line((a, b), fill=line, width=5)
    save(img, f"back{n}")


def sheet(n):
    rnd = random.Random(n)
    img = Image.new("RGB", (W, 1400), ["#ffffff", "#f7f8fc", "#fbf8f1"][n % 3])
    d = ImageDraw.Draw(img)
    name, subject, _ = MAIL[(n * 3 + 1) % len(MAIL)]
    d.text((90, 90), name, font=font(60, "Bold"), fill="#141d38")
    d.text((90, 180), subject, font=font(40), fill="#525d7c")
    y = 310
    while y < 1240:
        for _ in range(rnd.randint(3, 6)):
            x = 90
            end = 930 - rnd.randint(0, 60)
            while x < end:
                w = min(rnd.randint(30, 130), end - x)
                d.rounded_rectangle((x, y, x + w, y + 13), 6, fill="#8b95b3")
                x += w + 16
            y += 36
        y += 34
    save(img, f"sheet{n}")


def big_stamp(n):
    """The field and the letter of a loose stamp; its teeth are cut in the scene."""
    img = Image.new("RGB", (516, 612), "#fdfdfb")
    d = ImageDraw.Draw(img)
    d.rectangle((62, 62, 454, 550), fill=STAMPS[n][1])
    d.text((258, 306), STAMPS[n][0], font=font(300 if len(STAMPS[n][0]) == 1 else 230, "Bold"), fill="#ffffff", anchor="mm")
    img.save(OUT / f"stamp{n}.png")


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    for n, (name, subject, color) in enumerate(MAIL):
        front(n, name, subject, color)
        back(n, color)
    for n, sender in enumerate(SOURCES):
        source(n, *sender)
    for n in range(3):
        sheet(n)
    for n in range(len(STAMPS)):
        big_stamp(n)


if __name__ == "__main__":
    main()
