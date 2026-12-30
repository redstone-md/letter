"""Measures shared by the fall of the letters and the picture. One unit is 100 px of the program."""
from math import radians

from mathutils import Euler, Matrix, Vector

SEED = 11
LETTERS = 760
WALL_Y = 3.4
WIN_W, WIN_H, WIN_T = 10.10, 6.90, 0.55
WIN_POS = Vector((0.25, -0.55, 0.62))
WIN_ROT = Euler((radians(-5.0), 0, radians(9.0)))

# The camera stands level and looks straight at the wall, so upright lines stay upright; the lens is shifted instead.
EYE = Vector((-1.4, -36.7, 7.0))
SENSOR, LENS, SHIFT, RATIO = 36, 60, (0.0477, -0.1453), 0.4


def window_matrix():
    """Local x to the right, z up, the screen lies on y = 0 and looks to -y."""
    return Matrix.Translation(WIN_POS) @ WIN_ROT.to_matrix().to_4x4()


def on_picture(p):
    """Where a point lands in the picture: 0 to 1 from the top left."""
    d, zoom = p - EYE, LENS / SENSOR
    x = d.x / d.y * zoom - SHIFT[0] + 0.5
    y = d.z / d.y * zoom - SHIFT[1]
    return x, 0.5 - y / RATIO
