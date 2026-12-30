"""Draws the download buttons of the README as SVG, with the words as outlines.

GitHub shows no web fonts in pictures, so Onest is turned into paths.
Usage: python3 docs/assets/download/build.py <folder of simple-icons>/icons
It needs fonttools. The marks of Apple, Ubuntu and Linux come from
https://simpleicons.org (CC0); the four panes of Windows are drawn here.
"""

import re
import sys
from pathlib import Path

from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen
from fontTools.ttLib import TTFont

HERE = Path(__file__).parent
FONTS = HERE.parents[2] / "crates/letter-app/assets/fonts"
WIDTH, HEIGHT = 324, 92
PANES = "M0 0h11.2v11.2H0zM12.8 0H24v11.2H12.8zM0 12.8h11.2V24H0zM12.8 12.8H24V24H12.8z"
ARROW = "M12 3v12M6.5 10 12 15.5 17.5 10M5 20.5h14"

# file name: icon, is it one of the main three, then title and line per language
BUTTONS = {
    "windows": ("windows", True, {
        "en": ("Windows", "for 10 and 11"), "ru": ("Windows", "для 10 и 11")}),
    "mac-apple": ("apple", True, {
        "en": ("Mac with M chip", "M1, M2, M3 and newer"), "ru": ("Mac на чипе M", "M1, M2, M3 и новее")}),
    "mac-intel": ("apple", True, {
        "en": ("Mac with Intel", "most Macs before 2021"), "ru": ("Mac на Intel", "почти все Mac до 2021")}),
    "ubuntu": ("ubuntu", False, {
        "en": ("Ubuntu, Debian", "package .deb"), "ru": ("Ubuntu, Debian", "пакет .deb")}),
    "linux": ("linux", False, {
        "en": ("Other Linux", "archive .tar.gz"), "ru": ("Другой Linux", "архив .tar.gz")}),
}


class Face:
    """One weight of Onest that writes words as a path."""

    def __init__(self, weight: str):
        self.font = TTFont(FONTS / f"Onest-{weight}.ttf")
        self.glyphs = self.font.getGlyphSet()
        self.names = self.font.getBestCmap()

    def write(self, words: str, x: float, y: float, size: float) -> str:
        scale = size / self.font["head"].unitsPerEm
        pen = SVGPathPen(self.glyphs, ntos=lambda number: f"{number:.1f}".rstrip("0").rstrip("."))
        for letter in words:
            glyph = self.glyphs[self.names[ord(letter)]]
            glyph.draw(TransformPen(pen, (scale, 0, 0, -scale, x, y)))
            x += glyph.width * scale
        if x > WIDTH - 70:
            raise ValueError(f"{words!r} runs into the arrow")
        return pen.getCommands()


def icon_path(name: str, icons: Path) -> str:
    if name == "windows":
        return PANES
    return re.search(r' d="([^"]+)"', (icons / f"{name}.svg").read_text())[1]


def button(icon: str, is_main: bool, title: str, line: str, bold: Face, regular: Face) -> str:
    fill, edge = ("#1d4fd7", "#4f7bf0") if is_main else ("#1b2550", "#3d4a80")
    return f"""<svg xmlns="http://www.w3.org/2000/svg" width="{WIDTH}" height="{HEIGHT}" viewBox="0 0 {WIDTH} {HEIGHT}">
<clipPath id="c"><rect x="1" y="1" width="{WIDTH - 2}" height="{HEIGHT - 2}" rx="13"/></clipPath>
<g clip-path="url(#c)"><rect width="{WIDTH}" height="{HEIGHT}" fill="{fill}"/>
<path fill="#ffc72c" d="M{WIDTH - 52} 0H{WIDTH}V{HEIGHT}H{WIDTH - 70}z"/></g>
<rect x="1" y="1" width="{WIDTH - 2}" height="{HEIGHT - 2}" rx="13" fill="none" stroke="{edge}" stroke-width="1.5"/>
<path fill="#fff" transform="translate(20 28) scale(1.5)" d="{icon}"/>
<path fill="#fff" d="{bold.write(title, 72, 43, 21)}"/>
<path fill="#dbe4ff" d="{regular.write(line, 72, 67, 14.5)}"/>
<path fill="none" stroke="#111a3c" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round" transform="translate({WIDTH - 44} 32) scale(1.17)" d="{ARROW}"/>
</svg>
"""


def main() -> None:
    icons = Path(sys.argv[1])
    bold, regular = Face("Bold"), Face("Medium")
    for name, (icon, is_main, words) in BUTTONS.items():
        for language, (title, line) in words.items():
            drawn = button(icon_path(icon, icons), is_main, title, line, bold, regular)
            (HERE / f"{name}-{language}.svg").write_text(drawn)


if __name__ == "__main__":
    main()
