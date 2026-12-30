"""Builds the studio, the window, the ribbons and the heap, and renders one banner.

scene.py --theme dark|light --lang en|ru [--width 2560] [--samples 256] --out file.png
"""
import argparse
import json
from math import cos, pi, sin
from pathlib import Path

import bpy
from bpy_extras.object_utils import world_to_camera_view
from mathutils import Vector

import layout as L
from fonts import FONTS
from kit import add, area, material, rgb
from letters import letters
from program import ribbon, sources, window

TEXT = {
    "en": ("The mail that needs you,\npulled out of the pile.", 0.76),
    "ru": ("Достаёт из кучи письма,\nкоторые ждут вас.", 0.76),
}
LEFT = 0.043  # the optical left edge of the name and the line below it
THEMES = {
    "dark": dict(wall="#1f3070", word="#f6f8ff", side="#9fb0e6", line="#c3cdee", key=2700, fill=300, rim=420, title=420, halo=750,
                 world="#24346e", world_power=0.32, slab="#7f9bf0", glow=0.40,
                 sun=dict(glow=0.68, matt=0.30), flag=0.73),
    "light": dict(wall="#d3def6", word="#0a1a5c", side="#8da2ea", line="#33416c", key=1700, fill=420, rim=250, title=60, halo=0,
                  world="#eaf0ff", world_power=0.62, slab="#2c3f86", glow=0.18,
                  sun=dict(glow=0.47, matt=0.48), flag=0.50),
}


def text(body, font, size, depth, mats, left, y, z, edge, leading=1.0, tracking=1.0):
    """Raised words on the wall. `left` is where their front begins in the picture, 0 to 1."""
    c = bpy.data.curves.new("text", "FONT")
    c.body, c.size, c.extrude, c.bevel_depth, c.bevel_resolution = body, size, depth, edge, 2
    c.space_line, c.space_character = leading, tracking
    c.font = bpy.data.fonts.load(str(FONTS / font), check_existing=True)
    c.resolution_u = 24
    flat = bpy.data.objects.new("text", c)
    me = bpy.data.meshes.new_from_object(flat)
    me.materials.clear()
    for m in mats:
        me.materials.append(m)
    for p in me.polygons:
        p.material_index = 0 if p.normal.z > 0.9 else 1
    o = bpy.data.objects.new("text", me)
    bpy.context.collection.objects.link(o)
    front = y - depth - edge
    start = L.EYE.x + (left - 0.5 + L.SHIFT[0]) * L.SENSOR / L.LENS * (front - L.EYE.y)
    o.location = (start - min(v.co.x for v in me.vertices), y, z)
    o.rotation_euler = (pi / 2, 0, 0)


def words(theme, lang):
    word = material("word", theme["word"], rough=0.6, spec=0.12, glow=0.05)
    side = material("word side", theme["side"], rough=0.5, spec=0.3)
    line = material("line", theme["line"], rough=0.6, spec=0.1, glow=0.12)
    body, size = TEXT[lang]
    y = L.WALL_Y
    text("Letter", "Onest-Bold.ttf", 3.72, 0.19, (word, side), LEFT, y - 0.21, 5.35, 0.02, tracking=1.09)
    text(body, "Onest-SemiBold.ttf", size, 0.02, (line, line), LEFT, y - 0.03, 4.12, 0.0, 1.12)


def studio(theme):
    wall = material("wall", theme["wall"], rough=0.85, spec=0.15)
    r, y1, prof = 1.6, L.WALL_Y, [(-40.0, 0.0)]
    prof += [(y1 - r + r * sin(t * pi / 32), r - r * cos(t * pi / 32)) for t in range(17)]
    prof.append((y1, 40.0))
    verts = [(x, y, z) for y, z in prof for x in (-60, 60)]
    faces = [(2 * i, 2 * i + 1, 2 * i + 3, 2 * i + 2) for i in range(len(prof) - 1)]
    add("studio", verts, faces, [wall], smooth=True)


def lights(theme):
    area("key", (-9.5, -13, 14), (1.5, 0, 2.2), (4.5, 4.5), theme["key"], "#fff3df")
    area("fill", (14, -16, 7), (4, 0, 3), (9, 9), theme["fill"], "#c6d5ff")
    area("rim", (12.5, -1.5, 11.5), (4, -0.4, 3), (3, 3), theme["rim"], "#8fabff")
    area("title", (-9.5, -4.5, 11), (-7.5, L.WALL_Y, 4.9), (3, 3), theme["title"], "#ffffff")
    if theme["halo"]:
        # It hangs behind the window and lights the wall, so the dark slab stands out from the dark blue.
        behind = L.window_matrix() @ Vector((L.WIN_W / 2, L.WIN_T + 0.35, L.WIN_H * 0.56))
        area("halo", behind, behind + Vector((-0.16, 1, 0)), (8.6, 4.6), theme["halo"], "#7f99ff")
    w = bpy.data.worlds.new("world")
    w.use_nodes = True
    bg = w.node_tree.nodes["Background"]
    bg.inputs[0].default_value = rgb(theme["world"])
    bg.inputs[1].default_value = theme["world_power"]
    bpy.context.scene.world = w


def camera():
    d = bpy.data.cameras.new("camera")
    d.sensor_width, d.lens = L.SENSOR, L.LENS
    o = bpy.data.objects.new("camera", d)
    bpy.context.collection.objects.link(o)
    o.location = L.EYE
    o.rotation_euler = (pi / 2, 0, 0)
    d.shift_x, d.shift_y = L.SHIFT
    d.dof.use_dof = False
    bpy.context.scene.camera = o


def main():
    a = argparse.ArgumentParser()
    a.add_argument("--theme", choices=THEMES, default="dark")
    a.add_argument("--lang", choices=TEXT, default="en")
    a.add_argument("--width", type=int, default=2560)
    a.add_argument("--samples", type=int, default=256)
    a.add_argument("--out", required=True)
    a.add_argument("--region", type=float, nargs=4, metavar=("X0", "X1", "Y0", "Y1"), help="only a part, 0 to 1")
    a.add_argument("--bare", action="store_true", help="leave the ribbons out, for the first frame of the loop")
    a.add_argument("--lines", help="also write the middle lines of the ribbons, 0 to 1 from the top left")
    args = a.parse_args()
    theme = THEMES[args.theme]

    bpy.ops.wm.read_factory_settings(use_empty=True)
    studio(theme)
    window(theme, args.lang)
    lines = [] if args.bare else ribbon(theme)
    sources()
    letters()
    words(theme, args.lang)
    lights(theme)
    camera()

    s = bpy.context.scene
    s.render.engine = "CYCLES"
    s.render.resolution_x, s.render.resolution_y = args.width, round(args.width * L.RATIO)
    s.cycles.samples = args.samples
    s.cycles.use_adaptive_sampling, s.cycles.adaptive_threshold = True, 0.02
    s.cycles.use_denoising, s.cycles.denoiser = True, "OPENIMAGEDENOISE"
    s.cycles.max_bounces, s.cycles.diffuse_bounces, s.cycles.glossy_bounces = 5, 3, 2
    s.cycles.sample_clamp_indirect = 4
    if args.lines:
        bpy.context.view_layer.update()
        flat = [[world_to_camera_view(s, s.camera, p) for p in line] for line in lines]
        Path(args.lines).write_text(json.dumps([[(p.x, 1 - p.y) for p in line] for line in flat]))
    if args.region:
        s.render.use_border = s.render.use_crop_to_border = True
        (s.render.border_min_x, s.render.border_max_x,
         s.render.border_min_y, s.render.border_max_y) = args.region
    s.render.film_transparent = False
    s.render.filter_size = 1.2
    s.render.threads_mode, s.render.threads = "FIXED", 3
    s.view_settings.view_transform = "Standard"
    s.render.image_settings.file_format = "PNG"
    s.render.filepath = str(Path(args.out).resolve())
    bpy.ops.render.render(write_still=True)


if __name__ == "__main__":
    main()

