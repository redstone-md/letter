"""Where the letters of the banner come from: the fonts that Letter itself carries."""
from pathlib import Path

FONTS = Path(__file__).resolve().parents[3] / "crates" / "letter-app" / "assets" / "fonts"
