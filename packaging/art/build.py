"""Draws the pictures of the setup program for Windows and of the disk image for macOS.

Usage: python3 packaging/art/build.py
It needs fonttools and resvg-py. Its results are kept in the repository, because the
machines that pack a release need nothing but them.
"""

from pathlib import Path

import resvg_py

from draw import DARK, LIGHT, ROOT, YELLOW, envelope, picture, ribbon, word

# What Inno Setup asks for at 100, 125, 150, 175, 200, 225 and 250 % of the usual size.
SIDES = [(202, 386), (269, 515), (336, 643), (403, 772), (430, 824), (498, 953), (534, 1022)]
CORNERS = [58, 77, 97, 116, 124, 143, 159]
IMAGE = (640, 400)


def side(colours: dict) -> str:
    """The picture beside the first and the last page. The ribbon leads to its words."""
    heap = [
        (-26, 262, 92, -14, "blue", ""), (112, 268, 98, 13, "cream", ""),
        (-34, 316, 100, 9, "cream", ""), (128, 318, 92, -9, "blue", ""),
    ]
    front = [
        (-18, 352, 104, -5, "white", "#6440b0"), (62, 346, 92, 7, "blue", ""),
        (122, 358, 100, -6, "white", "#1e60b8"),
    ]
    draw = lambda rows: "".join(envelope(x, y, w, t, colours, p, s) for x, y, w, t, p, s in rows)
    way = "M96 300V214C96 160 132 132 208 132"
    return picture(202, 386, colours["wall"], "".join([
        word("Letter", 18.6, 63.6, 46, colours["edge"]), word("Letter", 17, 62, 46, colours["word"]),
        draw(heap),
        envelope(44, 288, 104, -2, colours, "white", is_open=True),
        ribbon(way, 21),
        envelope(44, 288, 104, -2, colours, "white", "#a53434"),
        draw(front),
    ]))


def corner() -> str:
    """The mark of the program, for a white and for a black page."""
    icon = (ROOT / "packaging/icon.svg").read_text()
    return icon[icon.index("<svg"):]


def image() -> str:
    """The window of the disk image. Its names are black on a light desktop and white on
    a dark one, so the wall is as far from both."""
    wall = ("#7f99e8", "#5f7ad0")
    heap = [
        (-22, 352, 120, -9, "cream", ""), (92, 366, 112, 6, "white", "#6440b0"), (196, 374, 104, -4, "blue", ""),
        (296, 362, 116, 8, "white", "#a53434"), (402, 372, 108, -7, "cream", ""), (500, 360, 118, 5, "white", "#1e60b8"),
        (596, 354, 104, -11, "blue", ""),
    ]
    row = "".join(envelope(x, y, w, t, LIGHT, p, s) for x, y, w, t, p, s in heap)
    arrow = ribbon("M252 176C286 146 330 146 366 168", 20)
    head = f'<path d="M354 185.5 393 184.5 376 149.5z" fill="{YELLOW}"/>'
    return picture(*IMAGE, wall, word("Letter", 28, 58, 34, "#ffffff") + arrow + head + row)


def save(svg: str, path: Path, width: int, height: int) -> None:
    path.parent.mkdir(exist_ok=True)
    path.write_bytes(bytes(resvg_py.svg_to_bytes(svg_string=svg, width=width, height=height)))


def main() -> None:
    windows, macos = ROOT / "packaging/windows/art", ROOT / "packaging/macos"
    for name, colours in (("light", LIGHT), ("dark", DARK)):
        for width, height in SIDES:
            save(side(colours), windows / f"side-{name}-{width}.png", width, height)
    for size in CORNERS:
        save(corner(), windows / f"corner-{size}.png", size, size)
    for scale, ending in ((1, ""), (2, "@2x")):
        save(image(), macos / f"background{ending}.png", IMAGE[0] * scale, IMAGE[1] * scale)


if __name__ == "__main__":
    main()
