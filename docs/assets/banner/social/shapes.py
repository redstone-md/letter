"""Outlines of the Letter logo and of the stamp, turned into bevelled solids."""

import math

import bpy

LOGO_W, LOGO_H = 20.0, 16.0
FOLD = [(1.7, 2.76), (10.0, 9.4), (18.3, 2.76)]


def logo(x, y):
    """Coordinates of crates/letter-app/assets/icons/logo-*.svg, centred, y up."""
    return x - LOGO_W / 2, LOGO_H / 2 - y


def arc(cx, cy, r, start, end, steps=12):
    return [
        (cx + r * math.cos(math.radians(start + (end - start) * i / steps)),
         cy + r * math.sin(math.radians(start + (end - start) * i / steps)))
        for i in range(steps + 1)
    ]


def rounded(w, h, r, steps=14):
    x, y = w / 2 - r, h / 2 - r
    return (arc(x, y, r, 0, 90, steps) + arc(-x, y, r, 90, 180, steps)
            + arc(-x, -y, r, 180, 270, steps) + arc(x, -y, r, 270, 360, steps))


def perforated(columns, rows, pitch, r, steps=12):
    """Counter-clockwise stamp outline with one half-round bite per pitch."""
    w, h = columns * pitch / 2, rows * pitch / 2
    out = []
    for i in range(columns):
        out += arc(-w + (i + .5) * pitch, -h, r, 180, 0, steps)
    out.append((w, -h))
    for i in range(rows):
        out += arc(w, -h + (i + .5) * pitch, r, 270, 90, steps)
    out.append((w, h))
    for i in range(columns):
        out += arc(w - (i + .5) * pitch, h, r, 0, -180, steps)
    out.append((-w, h))
    for i in range(rows):
        out += arc(-w, h - (i + .5) * pitch, r, 90, -90, steps)
    out.append((-w, -h))
    return out


def solid(name, outlines, depth, bevel, material, z=0.0, parent=None, segments=4):
    """Extrude outlines (the first is the body, the rest are holes); back face at z."""
    curve = bpy.data.curves.new(name, "CURVE")
    curve.dimensions, curve.fill_mode = "2D", "BOTH"
    for points in outlines:
        spline = curve.splines.new("POLY")
        spline.points.add(len(points) - 1)
        for point, (x, y) in zip(spline.points, points):
            point.co = (x, y, 0, 1)
        spline.use_cyclic_u = True
    return _finish(name, curve, depth, bevel, material, z, parent, segments)


def lettering(name, body, font, size, depth, bevel, material, at, spacing=1.0):
    curve = bpy.data.curves.new(name, "FONT")
    curve.body, curve.size, curve.font = body, size, font
    curve.space_character = spacing
    curve.resolution_u = 24
    obj = _finish(name, curve, depth, bevel, material, at[2], None, 5)
    obj.location.x, obj.location.y = at[0], at[1]
    return obj


def _finish(name, curve, depth, bevel, material, z, parent, segments):
    curve.bevel_depth, curve.bevel_resolution = bevel, segments
    curve.offset = -bevel
    curve.extrude = max(depth / 2 - bevel, 0)
    curve.materials.append(material)
    obj = bpy.data.objects.new(name, curve)
    bpy.context.collection.objects.link(obj)
    obj.location.z = z + depth / 2
    obj.parent = parent
    return obj


def band(points, width):
    """A mitred stroke around an open line: the fold of the envelope."""
    left, right = [], []
    for i, (x, y) in enumerate(points):
        before = points[max(i - 1, 0)]
        after = points[min(i + 1, len(points) - 1)]
        a = _normal(before, (x, y)) if i else _normal((x, y), after)
        b = _normal((x, y), after) if i < len(points) - 1 else a
        mx, my = a[0] + b[0], a[1] + b[1]
        scale = width / (mx * a[0] + my * a[1])
        left.append((x + mx * scale / 2, y + my * scale / 2))
        right.append((x - mx * scale / 2, y - my * scale / 2))
    return right + left[::-1]


def _normal(a, b):
    dx, dy = b[0] - a[0], b[1] - a[1]
    n = math.hypot(dx, dy)
    return -dy / n, dx / n
