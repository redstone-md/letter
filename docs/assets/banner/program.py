"""The program: its window, the flags in it, the ribbons and the letters they come from."""
from math import pi, radians, sin

import bpy  # noqa: F401  brings bmesh
import bmesh
from mathutils import Euler, Matrix, Vector

import layout as L
from kit import HERE, add, bevel, material, plate, rounded

SUN, SUN_SIDE = "#ffc629", "#d99a00"


def px(x, y):
    """Logical pixels of the 1010 x 690 window to local units."""
    return x / 100, L.WIN_H - y / 100


# Top and bottom of each yellow flag, then its right end above and below, in pixels of the screenshot.
FLAGS = [((153.3, 187.5), 171.2, 159.6), ((265.0, 299.2), 147.5, 135.8), ((320.8, 355.0), 147.5, 135.8)]


def window(theme, lang):
    m = L.window_matrix()
    screen = material("screen", image=HERE / f"screen-{lang}.webp", rough=0.42, glow=theme["glow"], spec=0.3)
    slab = material("slab", theme["slab"], rough=0.32, spec=0.6)
    sun = material("flag", image=HERE / f"screen-{lang}.webp", rough=0.5, spec=0.15, glow=theme["flag"], matt=theme["sun"]["matt"])
    edge = material("sheet edge", "#b4c2ea", rough=0.6)
    sun_side = material("sun side", SUN_SIDE, rough=0.5, glow=theme["glow"] * 0.6)
    plate("window", rounded(0, 0, L.WIN_W, L.WIN_H, 0.17), 0.0, L.WIN_T, screen, slab, m, 0.035)
    x0, z1 = px(56, 40.2)
    x1, z0 = px(1001.8, 533.6)
    plate("sheet", rounded(x0, z0, x1, z1, 0.10), -0.13, 0.13, screen, edge, m, 0.014)
    for i, ((top, bottom), right_top, right_bottom) in enumerate(FLAGS):
        a, b, c, d = px(56, top), px(right_top, top), px(right_bottom, bottom), px(56, bottom)
        plate(f"flag{i}", [d, c, b, a], -0.19, 0.055, sun, sun_side, m, 0.008)


SOURCES = [((-3.72, -1.55, 1.28), (-9, 7, -7)), ((-2.12, -1.85, 1.10), (-7, -5, 4)), ((-0.58, -2.15, 0.96), (-10, 4, -3))]


def source_matrix(i):
    loc, (tilt, roll, turn) = SOURCES[i]
    return Matrix.Translation(loc) @ Euler((radians(tilt), radians(roll), radians(turn)), "XYZ").to_matrix().to_4x4()


def sources():
    """Three opened letters stand in the heap; each ribbon comes out of its letter."""
    white = material("inside", "#f1efe8", rough=0.75, spec=0.2)
    lining = material("lining", "#b9c6e2", rough=0.8, spec=0.1)
    w, h = 1.52, 1.08
    for i in range(3):
        m = source_matrix(i)
        face = material(f"source{i}", image=HERE / "build" / "paper" / f"source{i}.png", rough=0.7, spec=0.2, glow=0.04)
        rows, cols, verts, uvs = 8, 14, [], []
        for j in range(rows + 1):
            for k in range(cols + 1):
                a, b = 2 * k / cols - 1, 2 * j / rows - 1
                verts.append((a * w / 2, -0.02 - 0.06 * (1 - a * a) * (0.35 + 0.65 * j / rows), b * h / 2))
                uvs.append((k / cols, j / rows))
        faces = [(j * (cols + 1) + k, j * (cols + 1) + k + 1, (j + 1) * (cols + 1) + k + 1, (j + 1) * (cols + 1) + k)
                 for j in range(rows) for k in range(cols)]
        o = add(f"source{i}", verts, faces, [face, lining], uvs, m, smooth=True)
        s = o.modifiers.new("card", "SOLIDIFY")
        s.thickness, s.offset, s.material_offset = 0.014, -1, 1
        x, z, top = w / 2, h / 2, h / 2 + h * 0.62
        back = [(-x, -z), (x, -z), (x, z), (0.10, top - 0.02), (0.05, top), (-0.05, top), (-0.10, top - 0.02), (-x, z)]
        verts = [(a, 0.045 + max(0, b - z) * 0.16, b) for a, b in back]
        o = add(f"source back{i}", verts, [(0, 1, 2, 7), (7, 2, 3, 4, 5, 6)], [lining, white], None, m)
        s = o.modifiers.new("card", "SOLIDIFY")
        s.thickness, s.offset, s.material_offset_rim = 0.016, 1, 1


def ribbon(theme):
    """Yellow strips run from the flags over the edge of the window down into the heap. Returns their middle lines."""
    m = L.window_matrix()
    rot = m.to_3x3()
    sun = material("sun", SUN, rough=0.5, spec=0.15, **theme["sun"])
    lines = []
    for i, ((top, bottom), _, _) in enumerate(FLAGS):
        x, zt = px(56, top)
        _, zb = px(56, bottom)
        half = (zt - zb) / 2
        start = m @ Vector((x + 0.004, -0.19, (zt + zb) / 2))
        left, normal0 = rot @ Vector((-1, 0, 0)), rot @ Vector((0, -1, 0))
        (ex, ey, ez), _ = SOURCES[i]
        end = Vector((ex, ey, ez - 0.2))
        reach = start.x - ex
        p = [start, start + left * (reach * 0.92), Vector((ex - 0.12, ey + 0.1, start.z * 0.68)), end]
        normal1 = source_matrix(i).to_3x3() @ Vector((0, -1, 0))
        verts, line, n = [], [], 72
        for s in range(n + 1):
            t = s / n
            u = 1 - t
            c = p[0] * u**3 + p[1] * 3 * u * u * t + p[2] * 3 * u * t * t + p[3] * t**3
            tan = ((p[1] - p[0]) * 3 * u * u + (p[2] - p[1]) * 6 * u * t + (p[3] - p[2]) * 3 * t * t).normalized()
            ease = t * t * (3 - 2 * t)
            nor = normal0.lerp(normal1, ease) + Vector((-0.42, 0, 0.2)) * sin(pi * t)
            wide = tan.cross(nor).normalized() * half
            if s == 0:
                wide = rot @ Vector((0, 0, -half)) * (1 if wide.dot(rot @ Vector((0, 0, -1))) > 0 else -1)
            verts += [c - wide, c + wide]
            line.append(c)
        faces = [(2 * s, 2 * s + 1, 2 * s + 3, 2 * s + 2) for s in range(n)]
        o = add(f"ribbon{i}", verts, faces, [sun], smooth=True)
        bm = bmesh.new()
        bm.from_mesh(o.data)
        bm.faces.ensure_lookup_table()
        if bm.faces[0].normal.dot(normal0) < 0:
            bmesh.ops.reverse_faces(bm, faces=bm.faces)
        bm.to_mesh(o.data)
        sol = o.modifiers.new("card", "SOLIDIFY")
        sol.thickness, sol.offset = 0.035, -1
        bevel(o, 0.006, 2)
        lines.append(line)
    return lines
