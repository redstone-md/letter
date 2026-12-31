"""The window of the disk image, for dmgbuild.

The extension of Letter.app stays as it is: hiding it writes an attribute into the
folder of the app, and the signature is no longer valid then.
"""

# dmgbuild runs this file and gives it `defines`, the values behind -D.
_app = defines["app"]  # noqa: F821
_pictures = defines["pictures"]  # noqa: F821

files = [_app]
symlinks = {"Applications": "/Applications"}
format = "UDZO"
filesystem = "HFS+"

# background@2x.png beside it is found and packed as well.
background = f"{_pictures}/background.png"
# The height includes the title bar.
window_rect = ((200, 160), (640, 428))
default_view = "icon-view"
icon_size = 112
text_size = 13
icon_locations = {"Letter.app": (170, 190), "Applications": (470, 190)}
