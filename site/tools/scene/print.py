"""Prints everything that is on paper: the atlas of the heap, the three letters that need you, the grain of the paper."""
import math
import random
from functools import cache
from io import BytesIO
from pathlib import Path

import numpy as np
from fontTools.ttLib import TTFont
from PIL import Image, ImageDraw, ImageFilter, ImageFont

HERE = Path(__file__).resolve().parent
OUT = HERE.parent.parent / "public" / "scene"
ONEST = HERE.parents[2] / "crates" / "letter-app" / "assets" / "fonts"
S = 2
CW, CH = 512 * S, 384 * S
INK, SOFT, PEN = "#1a2444", "#5b6788", "#26407f"
STAMPS = [("M", "#1d5fae"), ("O", "#a5372a"), ("At", "#6a43a8"), ("Sc", "#0f6f68"), ("C", "#9d2f69"), ("So", "#47546f")]
MAIL = [("Harbour Print", "Quote 1187"), ("PayService", "New terms of the payment service"), ("Host Nord", "Invoice 2208"),
        ("Shelf Life", "From the shelf, no. 5"), ("Cloud builds", "Weekly digest"), ("Club Harbour", "Newsletter 51"),
        ("Parcel desk", "Your order is on its way"), ("Skylane", "Winter fares")]
HEROES = [("Host Nord", "“the IP address|may be locked”", STAMPS[1]),
          ("Маяк Домены", "“домен будет|заблокирован”", STAMPS[2]),
          ("Причал Хостинг", "“сервер буде|вимкнено”", ("Ps", "#8a5a12"))]


def onest(size, weight="Medium"):
    return ImageFont.truetype(str(ONEST / f"Onest-{weight}.ttf"), int(size * S))


@cache
def handwriting(name):
    font = TTFont(HERE / "node_modules/@fontsource" / name.rsplit("-", 3)[0] / "files" / f"{name}.woff2")
    font.flavor = None
    data = BytesIO()
    font.save(data)
    return data.getvalue()


def pen(name, size):
    return ImageFont.truetype(BytesIO(handwriting(name)), int(size * S))


def stamp(img, x, y, mark, color, w=62, h=74, tilt=0):
    w, h = w * S, h * S
    r = w * 0.052
    s = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    d = ImageDraw.Draw(s)
    d.rectangle((0, 0, w, h), fill="#fdfdfb")
    m = w * 0.11
    d.rectangle((m, m, w - m, h - m), fill=color)
    f = ImageFont.truetype(str(ONEST / "Onest-Bold.ttf"), int(w * (0.5 if len(mark) == 1 else 0.4)))
    d.text((w / 2, h / 2), mark, font=f, fill="#fff", anchor="mm")
    for n, along, across in ((7, w, h), (8, h, w)):
        for i in range(n):
            c = (i + 0.5) * along / n
            for e in (0, across):
                p = (c, e) if n == 7 else (e, c)
                d.ellipse((p[0] - r, p[1] - r, p[0] + r, p[1] + r), fill=(0, 0, 0, 0))
    s = s.rotate(tilt, Image.Resampling.BICUBIC, expand=True)
    a = s.getchannel("A")
    img.paste(Image.new("RGB", s.size, "#1a2444"), (int(x * S + 2 * S), int(y * S + 2 * S)), a.filter(ImageFilter.GaussianBlur(2 * S)).point(lambda v: v // 4))
    img.paste(s, (int(x * S), int(y * S)), a)


def postmark(img, x, y, rnd):
    layer = Image.new("L", img.size, 0)
    d = ImageDraw.Draw(layer)
    x, y = x * S, y * S
    for r in (31, 22):
        d.ellipse((x - r * S, y - r * S, x + r * S, y + r * S), outline=150, width=2 * S)
    d.text((x, y), "28 DEC", font=onest(9, "SemiBold"), fill=170, anchor="mm")
    for i in range(4):
        d.line([(x + (31 + t * 3) * S, y + (-18 + i * 12 + 3.5 * math.sin(t / 2.6)) * S) for t in range(30)], fill=140, width=2 * S)
    wear = Image.effect_noise((img.width // 6, img.height // 6), 90).resize(img.size).point(lambda v: min(255, max(0, v + 70)))
    layer = Image.fromarray((np.asarray(layer, float) * np.asarray(wear, float) / 255).astype("uint8"))
    img.paste(Image.new("RGB", img.size, "#2c3a68"), (0, 0), layer.rotate(rnd.uniform(-6, 6), center=(x, y)))


def airmail(d, w, h, band=9):
    step, slant = 22 * S, 8 * S
    for i in range(-2, w // step + 3):
        c = "#b8232f" if i % 2 else "#1f4fd1"
        for y0, y1 in ((0, band * S), (h - band * S, h)):
            x = i * step
            d.polygon([(x, y1), (x + step * 0.55, y1), (x + step * 0.55 + slant, y0), (x + slant, y0)], fill=c)
        for x0, x1 in ((0, band * S), (w - band * S, w)):
            y = i * step
            d.polygon([(x0, y + slant), (x0, y + slant + step * 0.55), (x1, y + step * 0.55), (x1, y)], fill=c)


def front(n):
    rnd = random.Random(n)
    img = Image.new("RGB", (CW, CH), "#fff")
    d = ImageDraw.Draw(img)
    if n in (1, 6):
        airmail(d, CW, CH)
    name, subject = MAIL[n]
    d.text((34 * S, 30 * S), name, font=onest(23, "Bold"), fill=INK)
    d.text((34 * S, 62 * S), subject, font=onest(14), fill=SOFT)
    if n in (0, 3, 5):
        for i, t in enumerate(("Mira Sol", "Harbour Street 4", "Northwind")):
            d.text(((196 + i * 5) * S, (196 + i * 40) * S), t, font=pen("caveat-latin-600-normal", 44), fill=PEN)
    elif n in (2, 7):
        d.rounded_rectangle((200 * S, 196 * S, 454 * S, 318 * S), 10 * S, fill="#f3f5fa", outline="#c5cde0", width=2 * S)
        for i, t in enumerate(("Mira Sol", "Harbour Street 4", "Northwind")):
            d.text((220 * S, (214 + i * 31) * S), t, font=onest(20, "SemiBold" if not i else "Regular"), fill=INK)
    else:
        for i, t in enumerate(("Mira Sol", "Harbour Street 4", "Northwind")):
            d.text((214 * S, (212 + i * 32) * S), t, font=onest(22, "SemiBold" if not i else "Regular"), fill="#2a3560")
    postmark(img, 352, 74, rnd)
    stamp(img, 404, 28, *STAMPS[n % 6], tilt=rnd.uniform(-4, 4))
    return img


def back(square):
    """The flap and the seams, with the soft shadow each edge throws on the paper below it."""
    a = np.full((CH, CW), 1.0)
    yy, xx = np.mgrid[0:CH, 0:CW]
    u, v = xx / CW, yy / CH

    def edge(dist, dark, width):
        a[:] *= np.where(dist > 0, 1 - dark * np.exp(-dist / width), 1 + 0.0 * dist)

    side = np.abs(u - 0.5) * 2
    edge((v - (1 - 0.52 * (1 - side))) * -1, 0.10, 0.012)
    if square:
        flap = np.where(side < 0.93, 0.42, 0.42 * (1 - side) / 0.07)
    else:
        flap = 0.62 * (1 - side) ** 0.94 - 0.02 * np.exp(-(side / 0.06) ** 2)
    under = v - flap
    edge(under, 0.34, 0.010)
    edge(under, 0.10, 0.05)
    a[(under < 0) & (under > -0.006)] = 1.0
    return Image.fromarray((np.clip(a, 0, 1) * 255).astype("uint8")).convert("RGB")


def sheet(n):
    rnd = random.Random(n + 40)
    img = Image.new("RGB", (CH, CW), "#fff")
    d = ImageDraw.Draw(img)
    name, subject = MAIL[(n * 3 + 1) % len(MAIL)]
    d.text((38 * S, 36 * S), name, font=onest(22, "Bold"), fill=INK)
    d.text((38 * S, 68 * S), subject, font=onest(14), fill=SOFT)
    if n == 1:
        f = pen("marck-script-latin-400-normal", 21)
        text = "Dear Mira, thank you for the evening by the harbour. The boats are out of the water now and the club is quiet. I found the picture you asked about, it was behind the shelf all the time. Write when you are back. Until then, warm regards to everybody at home. Leo"
        words, line, y = text.split(), "", 116
        for w in words + [""]:
            if d.textlength(line + w, font=f) > 300 * S or not w:
                d.text((38 * S, y * S), line, font=f, fill=PEN)
                line, y = "", y + 34
            line += w + " "
    else:
        y = 116
        while y < 440:
            for _ in range(rnd.randint(3, 6)):
                x, end = 38, 346 - rnd.randint(0, 40)
                while x < end:
                    w = min(rnd.randint(9, 46), end - x)
                    d.rounded_rectangle((x * S, y * S, (x + w) * S, (y + 4) * S), 2 * S, fill="#8a94b0")
                    x += w + 6
                y += 13
            y += 13
    return img.rotate(90, expand=True)


def save(img, name, small, quality):
    """A phone shows the paper much smaller, so it gets its own files."""
    img.save(OUT / f"{name}.webp", quality=quality, method=6)
    img.resize(small, Image.Resampling.LANCZOS).save(OUT / f"{name}-small.webp", quality=quality, method=6)


def atlas():
    ghost = sheet(0).transpose(Image.Transpose.FLIP_TOP_BOTTOM).filter(ImageFilter.GaussianBlur(3 * S))
    ghost = Image.blend(Image.new("RGB", ghost.size, "#fff"), ghost, 0.10)
    cells = [front(n) for n in range(8)] + [sheet(n) for n in range(3)] + [back(False), back(True), ghost]
    sheet_ = Image.new("RGB", (2048, 1536), "#fff")
    for i, c in enumerate(cells):
        sheet_.paste(c.resize((512, 384), Image.Resampling.LANCZOS), (i % 4 * 512, i // 4 * 384))
    save(sheet_, "paper", (1024, 768), 80)


def heroes():
    """Three fronts, 1.9 x 1.3 units, one below the other. The marked words are the reason the program shows."""
    w, h = 1024, 700
    out = Image.new("RGB", (w, h * 3))
    for i, (name, quote, mark) in enumerate(HEROES):
        img = Image.new("RGB", (w * 2, h * 2), "#fdfcf8")
        d = ImageDraw.Draw(img)
        if i == 0:
            airmail(d, *img.size, band=17)
        d.text((66 * S, 74 * S), name, font=onest(76, "Bold"), fill=INK)
        f = onest(78, "SemiBold")
        for line, text in enumerate(quote.split("|")):
            y, tw = (404 + line * 100) * S, d.textlength(text, font=f)
            d.rectangle((60 * S, y + 66 * S, 74 * S + tw, y + 98 * S), fill="#ffd95c")
            d.text((66 * S, y), text, font=f, fill=INK)
        stamp(img, 1024 - 212, 62, *mark, w=140, h=166, tilt=(-2, 2, -1)[i])
        out.paste(img.resize((w, h), Image.Resampling.LANCZOS), (0, i * h))
    save(out, "heroes", (512, 1050), 84)


def grain():
    """Tileable fibres: red and green hold the slope, blue the small stains."""
    n = 512
    rnd = np.random.default_rng(3)
    field = np.fft.fft2(rnd.standard_normal((n, n)))
    k = np.hypot(np.fft.fftfreq(n)[:, None], np.fft.fftfreq(n)[None]) * n
    height = np.real(np.fft.ifft2(field * (np.exp(-(k / 70) ** 2) * 0.8 + np.exp(-(k / 16) ** 2) * 3)))
    fibres = Image.new("L", (n * 3, n * 3), 0)
    d = ImageDraw.Draw(fibres)
    for _ in range(1500):
        x, y, a, c = rnd.uniform(0, n), rnd.uniform(0, n), rnd.uniform(0, 6.3), rnd.uniform(-0.05, 0.05)
        for ox in range(3):
            for oy in range(3):
                pts, px, py, t = [], x + ox * n, y + oy * n, a
                for _ in range(12):
                    pts.append((px, py))
                    px, py, t = px + 3 * math.cos(t), py + 3 * math.sin(t), t + c
                d.line(pts, fill=int(rnd.uniform(60, 200)), width=1)
    fib = np.asarray(fibres.crop((n, n, 2 * n, 2 * n)).filter(ImageFilter.GaussianBlur(0.7)), float) / 255
    height = height / height.std() + fib * 3.0
    gx, gy = np.roll(height, -1, 1) - np.roll(height, 1, 1), np.roll(height, -1, 0) - np.roll(height, 1, 0)
    stain = np.real(np.fft.ifft2(np.fft.fft2(rnd.standard_normal((n, n))) * np.exp(-(k / 7) ** 2)))
    rgb = np.stack([128 + gx * 34, 128 + gy * 34, 128 + stain / stain.std() * 40 + fib * 20], -1)
    Image.fromarray(np.clip(rgb, 0, 255).astype("uint8")).save(OUT / "grain.webp", quality=60, method=6)


if __name__ == "__main__":
    atlas()
    heroes()
    grain()
