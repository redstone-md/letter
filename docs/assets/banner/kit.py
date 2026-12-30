"""Small tools: colours, materials, meshes cut out of card, area lights."""
from math import cos, radians, sin
from pathlib import Path

import bpy
import bmesh  # bpy brings it, so it comes second
from mathutils import Vector

import layout as L

HERE = Path(__file__).parent


def rgb(hexa):
    out = []
    for i in (1, 3, 5):
        c = int(hexa[i:i + 2], 16) / 255
        out.append(c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4)
    return (*out, 1.0)


def material(name, color=None, image=None, rough=0.6, glow=0.0, spec=0.35, grain=0.0, matt=1.0):
    """Paper or coated card; `glow` lifts the screen a little, as if it were lit from behind.
    `matt` below 1 takes in less of the lamps, so that a strong colour does not bleach."""
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    nt = m.node_tree
    p = nt.nodes["Principled BSDF"]
    p.inputs["Roughness"].default_value = rough
    p.inputs["Specular IOR Level"].default_value = spec
    if image:
        t = nt.nodes.new("ShaderNodeTexImage")
        t.image = bpy.data.images.load(str(image), check_existing=True)
        t.interpolation = "Cubic"
        t.extension = "EXTEND"
        dim = nt.nodes.new("ShaderNodeVectorMath")
        dim.operation = "SCALE"
        dim.inputs["Scale"].default_value = matt
        nt.links.new(t.outputs["Color"], dim.inputs[0])
        nt.links.new(dim.outputs[0], p.inputs["Base Color"])
        nt.links.new(t.outputs["Color"], p.inputs["Emission Color"])
    else:
        p.inputs["Base Color"].default_value = (*(c * matt for c in rgb(color)[:3]), 1.0)
        p.inputs["Emission Color"].default_value = rgb(color)
    p.inputs["Emission Strength"].default_value = glow
    if grain:
        n = nt.nodes.new("ShaderNodeTexNoise")
        n.inputs["Scale"].default_value = 55
        n.inputs["Detail"].default_value = 4
        b = nt.nodes.new("ShaderNodeBump")
        b.inputs["Strength"].default_value = grain
        b.inputs["Distance"].default_value = 0.01
        nt.links.new(n.outputs["Fac"], b.inputs["Height"])
        nt.links.new(b.outputs["Normal"], p.inputs["Normal"])
    return m


def add(name, verts, faces, mats, uvs=None, matrix=None, smooth=False):
    me = bpy.data.meshes.new(name)
    me.from_pydata(verts, [], faces)
    if uvs:
        layer = me.uv_layers.new()
        for loop in me.loops:
            layer.data[loop.index].uv = uvs[loop.vertex_index]
    for m in mats:
        me.materials.append(m)
    if smooth:
        me.shade_smooth()
    o = bpy.data.objects.new(name, me)
    bpy.context.collection.objects.link(o)
    if matrix:
        o.matrix_world = matrix
    return o


def bevel(o, width, segments=3):
    b = o.modifiers.new("bevel", "BEVEL")
    b.width, b.segments, b.limit_method, b.angle_limit = width, segments, "ANGLE", radians(40)
    return b


def rounded(x0, z0, x1, z1, r, steps=14):
    pts = []
    for cx, cz, a in ((x1 - r, z1 - r, 0), (x0 + r, z1 - r, 90), (x0 + r, z0 + r, 180), (x1 - r, z0 + r, 270)):
        for i in range(steps + 1):
            t = radians(a + 90 * i / steps)
            pts.append((cx + r * cos(t), cz + r * sin(t)))
    return pts


def plate(name, pts, front, thick, face_mat, side_mat, matrix, edge):
    """An outline cut out of card. The face shows the pixels of the screenshot at the same place."""
    n = len(pts)
    verts = [(x, front, z) for x, z in pts] + [(x, front + thick, z) for x, z in pts]
    faces = [tuple(range(n - 1, -1, -1)), tuple(range(n, 2 * n))]
    faces += [(i, (i + 1) % n, n + (i + 1) % n, n + i) for i in range(n)]
    uvs = [(x / L.WIN_W, z / L.WIN_H) for x, z in pts] * 2
    o = add(name, verts, faces, [face_mat, side_mat], uvs, matrix)
    for p in o.data.polygons[1:]:
        p.material_index = 1
    bm = bmesh.new()
    bm.from_mesh(o.data)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bm.to_mesh(o.data)
    b = bevel(o, edge)
    b.material = 1
    return o


def area(name, loc, target, size, power, color):
    d = bpy.data.lights.new(name, "AREA")
    d.shape, d.size, d.size_y, d.energy = "RECTANGLE", size[0], size[1], power
    d.color = rgb(color)[:3]
    o = bpy.data.objects.new(name, d)
    bpy.context.collection.objects.link(o)
    o.location = loc
    o.visible_glossy = name == "key"  # the others would leave streaks on the screen
    o.rotation_euler = (Vector(target) - Vector(loc)).to_track_quat("-Z", "Y").to_euler()
