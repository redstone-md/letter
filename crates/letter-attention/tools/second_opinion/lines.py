"""Lines that change nothing about a mail: thanks, footers and legal notices.

The reader has to learn that a kind word does not take the news back, and that
"delete this mail at once" under a mail is no news. So training mails get such
lines, important and ordinary ones alike.
"""

from pathlib import Path
from random import Random

FOLDER = Path(__file__).parent / "lines"
OWN_LANGUAGE = 0.75
LEGAL_FOOTER = 0.6


def read(name: str) -> dict[str, list[str]]:
    lines = (FOLDER / f"{name}.txt").read_text().splitlines()
    return {line.split("|")[0]: line.split("|")[1:] for line in lines}


class Mixer:
    """Adds lines with the chance `usual`, and legal notices more often."""

    def __init__(self, quiet: dict[str, list[list[str]]], usual: float, legal: float):
        self.friendly = read("friendly")
        self.footers = read("footers")
        self.legal = read("disclaimers")
        self.quiet = quiet
        self.usual = usual
        self.more_legal = legal

    def mix(self, sentences: list[str], language: str, important: bool, dice: Random) -> list[str]:
        mail = list(sentences)
        if dice.random() < self.usual and self.quiet.get(language):
            other = dice.choice(self.quiet[language])
            mail += other[1:7] if dice.random() < 0.5 else other[:6]
        if dice.random() < self.usual:
            kind = self.friendly.get(language) or self.friendly["en"]
            for _ in range(dice.choice([1, 1, 2, 3])):
                place = dice.choice([1, 1, len(mail), dice.randint(1, len(mail))])
                mail.insert(place, dice.choice(kind))
        # The words of lawyers sound like trouble, so ordinary mail has them
        # more often here than important mail.
        more = self.more_legal * (1 if important else 1.5)
        if dice.random() < self.usual:
            is_legal = dice.random() < LEGAL_FOOTER
            return mail + (self._notice(language, dice) if is_legal else self._footer(language, dice))
        return mail + self._notice(language, dice) if dice.random() < more else mail

    def _footer(self, language: str, dice: Random) -> list[str]:
        own = self.footers.get(language) if dice.random() < OWN_LANGUAGE else None
        return cut(dice.choice(own or self.footers["en"]))

    def _notice(self, language: str, dice: Random) -> list[str]:
        own = self.legal.get(language) if dice.random() < OWN_LANGUAGE else self.legal["en"]
        # The first footer of every language is a legal notice.
        texts = own or self.footers.get(language, self.legal["en"])[:1]
        if dice.random() < 0.5:
            return cut(dice.choice(texts))
        lines = [line for text in texts for line in cut(text)]
        dice.shuffle(lines)
        return lines[: dice.randint(1, 5)]


def cut(text: str) -> list[str]:
    return text.replace(". ", ".\n").split("\n")
