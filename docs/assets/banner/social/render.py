"""Renders the picture that GitHub shows when the repository is linked: the logo as a stamp, 1280 x 640."""

import argparse
import math
import sys
from pathlib import Path

import bpy
from mathutils import Matrix, Vector

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent)]

import materials as m  # noqa: E402
import stamp  # noqa: E402
from fonts import FONTS  # noqa: E402
from shapes import lettering, solid  # noqa: E402

LINE = "The mail that needs you,\npulled out of the pile."
THEMES = {
    "dark": dict(wall="#10172f", shelf="#161f42", title="#f6f4ec", line="#e4e8f8",
                 world=.10, key=1.7, fill=1.0, sky=(.45, .58, 1, 1)),
    "light": dict(wall="#dce4f6", shelf="#eef2fb", title="#141d38", line="#26335c",
                  world=.36, key=1.3, fill=.7, sky=(.93, .96, 1, 1)),
}
WIDTH = 100.0
SHELF = -15.6


def lamp(name, at, target, size, power, colour=(1, 1, 1)):
    data = bpy.data.lights.new(name, "AREA")
    data.shape, data.size, data.size_y = "RECTANGLE", *size
    data.energy, data.color = power, colour
    obj = bpy.data.objects.new(name, data)
    bpy.context.collection.objects.link(obj)
    obj.location = at
    obj.rotation_euler = (Vector(target) - Vector(at)).to_track_quat("-Z", "Y").to_euler()
    return obj


def stage(theme):
    wall = m.paper("wall", theme["wall"], .5)
    bpy.ops.mesh.primitive_plane_add(size=600)
    bpy.context.object.data.materials.append(wall)
    shelf = m.lacquer("shelf", theme["shelf"])
    solid("shelf", [[(-200, SHELF - 12), (200, SHELF - 12), (200, SHELF), (-200, SHELF)]],
          25, .3, shelf, -1)


def words(theme):
    bold = bpy.data.fonts.load(str(FONTS / "Onest-Bold.ttf"))
    medium = bpy.data.fonts.load(str(FONTS / "Onest-SemiBold.ttf"))
    title = m.paper("title", theme["title"], .25)
    line = m.paper("line", theme["line"], .1)
    lettering("title", "Letter", bold, 20, 2.6, .12, title, (-44.4, 2.6, 0), 1.075)
    small = lettering("line", LINE, medium, 5.2, .3, .035, line, (-44.2, -5.2, 0))
    small.visible_glossy = False  # its mirror image on the shelf reads as dirt


def place(root, yaw, lean):
    """Stand the stamp on the shelf, turned to the title, its back to the wall."""
    turn = (Matrix.Rotation(math.radians(yaw), 4, "Y") @ Matrix.Rotation(math.radians(lean), 4, "X"))
    root.matrix_world = turn
    bpy.context.view_layer.update()
    half = root["height"] / 2
    low = min((turn @ Vector((0, -half, z))).y for z in (0, root["thickness"]))
    back = min((turn @ Vector((x, y, 0))).z for x in (-17.25, 17.25) for y in (-half, half))
    root.matrix_world = Matrix.Translation((24.4, SHELF - low, .15 - back)) @ turn


def lights(theme):
    k, f = theme["key"], theme["fill"]
    aim = (12, -2, 0)
    lamp("key", (-34, 52, 62), aim, (34, 22), 52000 * k, (1, .965, .91))
    lamp("rim", (74, 26, 30), (26, 0, 2), (6, 60), 13000 * f, (.80, .88, 1))
    # Seen as a slanted window in the enamel, because the stamp faces it.
    window = lamp("window", (-62, 24, 66), (26, 0, 2), (16, 70), 6500 * f, (.92, .95, 1))
    window.rotation_euler.rotate_axis("Z", math.radians(24))
    world = bpy.context.scene.world or bpy.data.worlds.new("world")
    bpy.context.scene.world = world
    world.use_nodes = True
    back = world.node_tree.nodes["Background"]
    back.inputs[0].default_value = theme["sky"]
    back.inputs[1].default_value = theme["world"]


def camera():
    data = bpy.data.cameras.new("camera")
    obj = bpy.data.objects.new("camera", data)
    bpy.context.collection.objects.link(obj)
    distance = 135
    data.angle = 2 * math.atan(WIDTH / 2 / distance)
    data.clip_end = 2000
    obj.location = (0, 0, distance)
    bpy.context.scene.camera = obj


def settings(args):
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    cycles = scene.cycles
    cycles.device, cycles.samples, cycles.use_denoising = "CPU", args.samples, True
    cycles.use_adaptive_sampling, cycles.adaptive_threshold = True, .015
    cycles.max_bounces, cycles.sample_clamp_indirect, cycles.blur_glossy = 8, 6, .3
    # Without it the mirror edges of the metal stay jagged after tone mapping.
    cycles.sample_clamp_direct = 1.5
    scene.render.threads_mode, scene.render.threads = "FIXED", args.threads
    scene.render.resolution_x, scene.render.resolution_y = args.width, args.width // 2
    scene.view_settings.view_transform = "Khronos PBR Neutral"
    scene.render.image_settings.file_format = "PNG"
    scene.render.filepath = str(Path(args.out).resolve())


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("out")
    parser.add_argument("--theme", choices=THEMES, default="dark")
    parser.add_argument("--width", type=int, default=2560)
    parser.add_argument("--samples", type=int, default=64)
    parser.add_argument("--threads", type=int, default=3)
    parser.add_argument("--yaw", type=float, default=-27)
    parser.add_argument("--open", type=float, default=0, help="extra lift of the flap, degrees")
    args = parser.parse_args()

    bpy.ops.wm.read_factory_settings(use_empty=True)
    theme = THEMES[args.theme]
    stage(theme)
    words(theme)
    place(stamp.build(args.open), args.yaw, -7)
    lights(theme)
    camera()
    settings(args)
    bpy.ops.render.render(write_still=True)


main()
