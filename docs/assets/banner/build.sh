#!/bin/sh
# Builds all banners into the folder above. Needs uv; the first run fetches Blender as a Python package (bpy).
# build/ keeps finished renders: delete it to render again.
cd "$(dirname "$0")" && exec uv run --no-project --python 3.11 --with-requirements requirements.txt python build.py "$@"
