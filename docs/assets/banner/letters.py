"""The heap: envelopes, written sheets and loose stamps at the places where they came to rest."""
import json
from math import cos, pi, sin

from mathutils import Matrix

from kit import HERE, add, material


PALE_BEFORE = -2.4  # letters nearer than this carry a pale print, so that the name above stays the loudest


def height(a, b, bend, amount, belly):
    """How far the paper stands off a flat plane at a, b (both -1 to 1): its bend and what lies inside."""
    return amount * ((a * 0.8 + b * 0.4 * bend) ** 2 - 0.3) + belly * (1 - a * a) * (1 - b * b)


def letters():
    rough = dict(rough=0.75, spec=0.2, grain=0.25)
    paper = HERE / "build" / "paper"

    def papers(name, count):
        """Each paper with its plain and its pale print."""
        return [[material(f"{name}{i}{tone}", image=paper / f"{name}{i}{tone}.png", **rough) for i in range(count)]
                for tone in ("", "-pale")]

    fronts, backs, unders, sheets = papers("front", 8), papers("back", 8), papers("under", 8), papers("sheet", 3)
    stamps = [material(f"stamp{i}", image=paper / f"stamp{i}.png", **rough) for i in range(6)]
    blank = material("blank", "#f4f5f9", **rough)
    nx, ny = 14, 10
    for k, item in enumerate(json.loads((HERE / "heap.json").read_text())):
        w, h, look, bend = item["w"], item["h"], item["look"], item["bend"]
        if item["kind"] == "stamp":
            stamp(k, w, h, Matrix(item["m"]), stamps[look % 6], blank)
            continue
        sheet = item["kind"] == "sheet"
        pale = item["m"][1][3] < PALE_BEFORE
        amount = bend * (0.05 if sheet else 0.018)
        verts, uvs = [], []
        for j in range(ny + 1):
            for i in range(nx + 1):
                u, v = i / nx, j / ny
                a, b = 2 * u - 1, 2 * v - 1
                z = height(a, b, bend, amount, 0 if sheet else 0.012)
                verts.append((a * w / 2, b * h / 2, z))
                uvs.append((u, v))
        faces = [(j * (nx + 1) + i, j * (nx + 1) + i + 1, (j + 1) * (nx + 1) + i + 1, (j + 1) * (nx + 1) + i)
                 for j in range(ny) for i in range(nx)]
        if sheet:
            mats = [sheets[pale][look % 3], blank]
        else:
            mats = [fronts[pale][look % 8], backs[pale][look % 8]]
            if item["kind"] == "back":
                mats = [backs[pale][look % 8], unders[pale][look % 8]]
        matrix = Matrix(item["m"])
        o = add(f"letter{k}", verts, faces, mats, uvs, matrix, smooth=True)
        s = o.modifiers.new("card", "SOLIDIFY")
        s.thickness, s.offset = (0.012, 0) if sheet else (0.03, -1)
        s.material_offset = 1
        if item["kind"] == "back":
            flap(k, w, h, bend, amount, matrix, backs[pale][look % 8])


def stamp(k, w, h, matrix, face, side):
    """A loose stamp with real teeth: half circles cut out of all four sides."""
    pts, r = [], 0.036

    def side_of(ax, ay, bx, by, teeth):
        dx, dy = (bx - ax) / teeth, (by - ay) / teeth
        length = (dx * dx + dy * dy) ** 0.5
        ux, uy = dx / length, dy / length
        for i in range(teeth):
            cx, cy = ax + dx * (i + 0.5), ay + dy * (i + 0.5)
            for q in range(7):
                t = pi * q / 6
                pts.append((cx - ux * r * cos(t) - uy * r * sin(t), cy - uy * r * cos(t) + ux * r * sin(t)))

    x, y = w / 2, h / 2
    side_of(-x, -y, x, -y, 7)
    side_of(x, -y, x, y, 8)
    side_of(x, y, -x, y, 7)
    side_of(-x, y, -x, -y, 8)
    n, d = len(pts), 0.02
    verts = [(a, b, z) for z in (d, -d) for a, b in pts]
    faces = [tuple(range(n)), tuple(range(2 * n - 1, n - 1, -1))]
    faces += [(i, n + i, n + (i + 1) % n, (i + 1) % n) for i in range(n)]
    o = add(f"stamp{k}", verts, faces, [face, side], [(a / w + 0.5, b / h + 0.5) for a, b in pts] * 2, matrix)
    for p in o.data.polygons[2:]:
        p.material_index = 1


def flap(k, w, h, bend, amount, matrix, mat):
    """The closing flap, a sheet of its own that lifts a little."""
    n, lift = 10, 0.008 + 0.02 * abs(bend)
    verts, faces = [], []
    for j in range(n + 1):
        t = j / n
        half = w / 2 * (1 - t) ** 0.94 + 0.05 * t
        y = h / 2 - t * h * 0.60
        for x in (-half, 0, half):
            z = height(2 * x / w, 2 * y / h, bend, amount, 0.012)
            verts.append((x, y, z + 0.012 + lift * t * t))
    for j in range(n):
        for i in range(2):
            a = j * 3 + i
            faces.append((a, a + 3, a + 4, a + 1))
    uvs = [(0.03, 0.8)] * len(verts)
    o = add(f"flap{k}", verts, faces, [mat], uvs, matrix, smooth=True)
    s = o.modifiers.new("card", "SOLIDIFY")
    s.thickness, s.offset = 0.012, 0
