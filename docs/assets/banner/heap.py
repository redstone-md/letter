"""Lets some hundred letters fall around the window and stores where they rest."""
import json
import math
import random
from pathlib import Path

import bpy
from mathutils import Matrix, Vector

import layout as L

OUT = Path(__file__).parent / "heap.json"
FRAMES = 270


def body(obj, kind, mass=1.0):
    bpy.context.view_layer.objects.active = obj
    bpy.ops.rigidbody.object_add(type=kind)
    rb = obj.rigid_body
    rb.collision_shape = "BOX"
    rb.friction, rb.restitution, rb.mass = 0.75, 0.0, mass
    rb.use_margin, rb.collision_margin = True, 0.004
    rb.linear_damping, rb.angular_damping = 0.35, 0.6


def box(size, loc, rot=(0, 0, 0)):
    bpy.ops.mesh.primitive_cube_add(size=1, location=loc, rotation=rot)
    o = bpy.context.object
    o.scale = size
    bpy.ops.object.transform_apply(location=False, rotation=False, scale=True)
    return o


def spawn(rnd, i, total):
    """Where letter i starts: most behind and beside the window, a thin tongue under the title."""
    zone = rnd.random()
    if zone < 0.34:
        x, y = rnd.uniform(-1.5, 12.0), rnd.uniform(1.1, 2.4)
    elif zone < 0.47:
        x, y = rnd.uniform(-2.0, 12.0), rnd.uniform(-3.2, -1.6)
    elif zone < 0.76:
        x, y = rnd.gauss(-1.6, 1.3), rnd.gauss(0.2, 1.1)
    else:
        x, y = -12.5 + 12 * math.sqrt(rnd.random()), rnd.uniform(-2.6, 1.6)
    return x, y, 2.2 + i / total * 34


def disturbs(item):
    """True for a letter that covers the timeline, a stamp cut by the lower edge, a stray corner at the right."""
    m, back = Matrix(item["m"]), L.window_matrix().inverted()
    steps = [i / 6 - 0.5 for i in range(7)]
    points = [m @ Vector((a * item["w"], b * item["h"], 0)) for a in steps for b in steps]
    if item["kind"] == "stamp" and any(L.on_picture(p)[1] > 0.97 for p in points):
        return True
    x, y = L.on_picture(m.translation)
    if item["kind"] == "stamp" and 0.31 < x < 0.54 and y < 0.87:
        return True  # only its edge would show, at the feet of the three opened letters
    if any(x > 0.945 and y < 0.79 for x, y in map(L.on_picture, points)):
        return True  # a lone corner between the window and the right edge
    eye = back @ L.EYE
    for p in points:
        q = back @ p
        if q.y > 0:
            continue
        hit = eye.lerp(q, eye.y / (eye.y - q.y))
        if 0.3 < hit.x < 10.4 and 0.36 < hit.z < 6:
            return True
    return False


def tidy():
    """Takes the letters in the way out of a heap that has already fallen."""
    items = json.loads(OUT.read_text())
    kept = [i for i in items if not disturbs(i)]
    OUT.write_text(json.dumps(kept))
    print("taken away:", len(items) - len(kept))


def main():
    rnd = random.Random(L.SEED)
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    bpy.ops.rigidbody.world_add()
    scene.rigidbody_world.substeps_per_frame = 12
    scene.rigidbody_world.solver_iterations = 24
    scene.rigidbody_world.point_cache.frame_end = FRAMES
    scene.frame_end = FRAMES
    body(box((60, 30, 1), (0, 0, -0.5)), "PASSIVE")
    body(box((60, 1, 60), (0, L.WALL_Y - 0.35 + 0.5, 30)), "PASSIVE")
    win = box((L.WIN_W, L.WIN_T, L.WIN_H + 12), (0, 0, 0))
    win.matrix_world = L.window_matrix()
    win.data.transform(Matrix.Translation((L.WIN_W / 2, L.WIN_T / 2, L.WIN_H / 2 + 6)))
    bpy.ops.object.select_all(action="DESELECT")
    win.select_set(True)
    bpy.context.view_layer.objects.active = win
    bpy.ops.object.origin_set(type="ORIGIN_GEOMETRY")
    body(win, "PASSIVE")

    letters = []
    for i in range(L.LETTERS):
        kind = rnd.choices(("front", "back", "sheet"), (5, 3, 2))[0]
        if i % 17 == 16:
            kind = "stamp"
        w, h = (1.42, 1.95) if kind == "sheet" else rnd.choice(((1.7, 1.2), (1.7, 1.2), (2.1, 1.1)))
        if kind == "stamp":
            w, h = 0.86, 1.02
        rot = (rnd.uniform(-0.5, 0.5), rnd.uniform(-0.5, 0.5), rnd.gauss(0, 0.75))
        o = box((w, h, 0.05), spawn(rnd, i, L.LETTERS), rot)
        body(o, "ACTIVE", 0.6)
        letters.append((o, kind, w, h, rnd.randrange(24), rnd.uniform(-1, 1)))
    for f in range(1, FRAMES + 1):
        scene.frame_set(f)
    deps = bpy.context.evaluated_depsgraph_get()
    out = []
    for o, kind, w, h, look, bend in letters:
        m = o.evaluated_get(deps).matrix_world
        if m.translation.z < -0.2 or m.translation.z > 9:
            continue
        leans = abs(m.col[2].normalized().z) < 0.6
        if leans and 0.3 < m.translation.x < 10.6 and -1.7 < m.translation.y < 0.6:
            continue  # nothing may stand before the screen
        if kind == "sheet" and abs(m.col[2].normalized().z) < 0.75 and -1 < m.translation.x < 0.3 and -1.2 < m.translation.y < 0:
            continue  # these push their edges through the letter in front of them
        out.append({"kind": kind, "w": w, "h": h, "look": look, "bend": round(bend, 3),
                    "m": [[round(v, 4) for v in row] for row in m]})
    OUT.write_text(json.dumps(out))
    print("letters at rest:", len(out), "highest:", max(l["m"][2][3] for l in out))


if __name__ == "__main__":
    main()
    tidy()
