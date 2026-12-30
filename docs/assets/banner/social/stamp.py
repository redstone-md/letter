"""The precious object: a perforated stamp that carries the logo of Letter."""

import math

import bpy

import materials as m
from shapes import FOLD, LOGO_H, arc, band, logo, perforated, rounded, solid

PAPER, PANEL, ENVELOPE = 1.15, .42, .55
LOGO_TOP = LOGO_H / 2
FLAP_LIFT = -7


def _empty(name, parent, at=(0, 0, 0)):
    obj = bpy.data.objects.new(name, None)
    bpy.context.collection.objects.link(obj)
    obj.parent, obj.location = parent, at
    return obj


def build(open_by=0.0, pitch=2.3, columns=15, rows=13):
    stock = m.paper("stamp paper", "#f7f4ea")
    sheet = m.paper("letter paper", "#fbfaf6", .55)
    blue = m.guilloche("engraved midnight enamel", "#14276e")
    ink = m.enamel("ink enamel", "#0e1530", 0, .12)
    sun = m.enamel("sun enamel", "#ffc629", .06, .12)
    silver = m.metal("silver", "#c3c9d8")

    root = _empty("stamp", None)
    solid("perforated paper", [perforated(columns, rows, pitch, .66)],
          PAPER, .13, stock, parent=root)
    w, h = columns * pitch - 5.2, rows * pitch - 5.2
    z = PAPER
    solid("frame", [rounded(w + .55, h + .55, 1.0), rounded(w - .15, h - .15, .7)[::-1]],
          PANEL + .16, .09, silver, z - .1, root)
    solid("engraving", [rounded(w, h, .75)], PANEL, .04, blue, z - .1, root)
    z += PANEL - .1
    envelope = _empty("envelope", root, (0, 0, z))
    envelope.scale = (1.14, 1.14, 1.25)
    _envelope(envelope, sheet, ink, sun, silver, FLAP_LIFT - open_by)
    root["thickness"], root["height"] = PAPER, rows * pitch
    return root


def _envelope(root, sheet, ink, sun, silver, lift):
    solid("letter back", [rounded(20, 16, 2)], ENVELOPE, .1, sheet, parent=root)
    top = ENVELOPE
    # Same outline as the letter back, and begun below its bevel, so the rim shows one edge.
    lower = [logo(10, 7.6), *arc(8, -6, 2, -45, -90), *arc(-8, -6, 2, 270, 225)]
    solid("lower fold", [lower], .24, .06, sheet, top - .1, root)
    tail = [logo(12, 5.5), logo(12, 11), logo(16, 8.6), logo(20, 11), logo(20, 2.2)]
    solid("pennant tail", [tail], .36, .07, sun, top, root)

    hinge = _empty("flap", root, (0, LOGO_TOP, top + .1))
    hinge.rotation_euler.x = math.radians(lift)
    crest = lambda x, y: (logo(x, y)[0], logo(x, y)[1] - LOGO_TOP)
    left = [crest(12, 0), *[crest(2 - 2 * math.sin(math.radians(a)), 2 - 2 * math.cos(math.radians(a)))
                            for a in range(0, 91, 9)],
            crest(0, 2.5), crest(9.2, 9.86), crest(10, 10.2), crest(10.8, 9.86), crest(12, 8.9)]
    right = [crest(12, 0), crest(12, 8.9), crest(20, 2.5),
             *[crest(18 + 2 * math.cos(math.radians(a)), 2 - 2 * math.sin(math.radians(a)))
               for a in range(0, 91, 9)]]
    solid("flap", [left], .34, .08, sheet, parent=hinge)
    solid("pennant head", [right], .42, .08, sun, parent=hinge)
    line = [crest(*p) for p in FOLD]
    solid("light edge", [band(line, 2.25)], .34, .13, silver, .36, hinge)
    solid("fold", [band(line, 1.6)], .3, .1, ink, .5, hinge)
