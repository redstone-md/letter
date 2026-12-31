"""The shapes of the banner as flat drawings: envelopes, stamps, the yellow ribbon."""

from pathlib import Path

from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen
from fontTools.ttLib import TTFont

ROOT = Path(__file__).parents[2]
FONT = ROOT / "crates/letter-app/assets/fonts/Onest-Bold.ttf"
YELLOW = "#ffc72c"

LIGHT = {
    "wall": ("#e6edfd", "#c6d4f5"), "word": "#0a1a5c", "edge": "#8da2ea",
    "white": "#ffffff", "flap": "#e9eefb", "blue": "#8fa8e6", "blue_flap": "#7b96dc",
    "cream": "#f1ece1", "cream_flap": "#e5decf", "line": "#b3c1e8", "shade": "#5c74bd",
}
DARK = {
    "wall": ("#26387e", "#151f4d"), "word": "#f6f8ff", "edge": "#4a62b8",
    "white": "#e4eaf9", "flap": "#cbd5f0", "blue": "#4f6cc4", "blue_flap": "#4460b6",
    "cream": "#d9d2c3", "cream_flap": "#c9c1b0", "line": "#93a4d8", "shade": "#060b22",
}


def word(text: str, x: float, y: float, size: float, fill: str) -> str:
    """Words as outlines, so that the picture needs no font."""
    font = TTFont(FONT)
    glyphs, names = font.getGlyphSet(), font.getBestCmap()
    scale = size / font["head"].unitsPerEm
    pen = SVGPathPen(glyphs, ntos=lambda number: f"{number:.2f}")
    for letter in text:
        glyph = glyphs[names[ord(letter)]]
        glyph.draw(TransformPen(pen, (scale, 0, 0, -scale, x, y)))
        x += glyph.width * scale
    return f'<path fill="{fill}" d="{pen.getCommands()}"/>'


def stamp(x: float, y: float, size: float, fill: str) -> str:
    """A stamp with its teeth, as beside every mail in the program."""
    step = size / 5
    teeth = "".join(
        f'<circle cx="{x + a * step:.2f}" cy="{y + b * step:.2f}" r="{step * .3:.2f}"/>'
        for a in range(6) for b in range(6) if a in (0, 5) or b in (0, 5)
    )
    return (f'<g fill="{fill}"><rect x="{x}" y="{y}" width="{size}" height="{size}"/>{teeth}</g>'
            f'<path d="M{x + size * .28} {y + size * .36}h{size * .44}v{size * .3}h{-size * .44}zl{size * .22} {size * .17} '
            f'{size * .22} {-size * .17}" fill="none" stroke="#fff" stroke-width="{size * .07}" stroke-linejoin="round"/>')


def envelope(x: float, y: float, width: float, turn: float, colours: dict, paper: str,
             stamped: str = "", is_open: bool = False) -> str:
    """The front without a flap shows a stamp, the back shows its flap."""
    height = width * 0.62
    fill = colours[paper]
    flap = colours["flap" if paper == "white" else f"{paper}_flap"]
    line = colours["line"]
    parts = [f'<rect x="1.5" y="3" width="{width}" height="{height}" rx="2.4" fill="{colours["shade"]}" opacity=".32"/>']
    if is_open:
        top = f"M1 1.5 {width / 2 - 3} {-height * .55}q3 -2.6 6 0L{width - 1} 1.5z"
        parts.append(f'<path d="{top}" fill="{flap}" stroke="{line}" stroke-width=".7"/>')
    parts.append(f'<rect width="{width}" height="{height}" rx="2.4" fill="{fill}" stroke="{line}" stroke-width=".7"/>')
    if stamped:
        size = width * 0.17
        parts.append(stamp(width - size - width * .06, width * .06, size, stamped))
        for row, long in enumerate((.36, .26)):
            parts.append(f'<path d="M{width * .1} {height * (.62 + row * .15)}h{width * long}" stroke="{line}" stroke-width="1.6" stroke-linecap="round"/>')
    elif not is_open:
        parts.append(f'<path d="M.8 1.2 {width / 2 - 3} {height * .58}q3 2.4 6 0L{width - .8} 1.2" fill="{flap}" stroke="{line}" stroke-width=".9" stroke-linejoin="round"/>')
    return f'<g transform="translate({x} {y}) rotate({turn})">{"".join(parts)}</g>'


def ribbon(path: str, wide: float) -> str:
    return (f'<path d="{path}" transform="translate(1.4 2)" fill="none" stroke="#1b2550" stroke-opacity=".18" stroke-width="{wide}"/>'
            f'<path d="{path}" fill="none" stroke="{YELLOW}" stroke-width="{wide}"/>')


def picture(width: float, height: float, wall: tuple[str, str], inside: str) -> str:
    return (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {width} {height}">'
            f'<linearGradient id="wall" x1="0" y1="0" x2=".5" y2="1"><stop stop-color="{wall[0]}"/>'
            f'<stop offset="1" stop-color="{wall[1]}"/></linearGradient>'
            f'<rect width="{width}" height="{height}" fill="url(#wall)"/>{inside}</svg>')
