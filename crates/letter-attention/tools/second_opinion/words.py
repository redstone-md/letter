"""Cuts a sentence into the pieces of the table, exactly as `words.rs` does."""

import re
from functools import lru_cache

SIGNS = ["<zero>", "<num>", "<date>", "<?>", "<!>", "<%>", "<money>", "<link>", "<unk>"]
MARKS = {"?": "<?>", "!": "<!>", "%": "<%>", "€": "<money>", "$": "<money>", "£": "<money>"}
MOST_PIECES, LONGEST = 80, 24
DIGITS = "0123456789"
APOSTROPHES = "'’ʼ"
ACCENT = re.compile("[\u0300-\u036f\u00ad\u200b-\u200f]")
NUMBER = re.compile(r"[0-9]+(?:[.,:/\-][0-9]+)*")


def digest(piece: str, start: int = 0x811C9DC5) -> int:
    """FNV-1a, of which every beginning of a word costs one step."""
    for byte in piece.encode():
        start = ((start ^ byte) * 0x01000193) & 0xFFFFFFFF
    return start


def is_address(chunk: str) -> bool:
    return "://" in chunk or chunk.startswith(("www.", "mailto:")) or "@" in chunk.strip("@")


def kind(number: str) -> str:
    if all(sign in "0.,:" for sign in number):
        return "<zero>"
    groups = re.split(r"[./:\-]", number)
    if all(re.fullmatch("[0-9]*", group) for group in groups):
        if is_date([len(group) for group in groups], number):
            return "<date>"
    return "<num>"


def is_date(lengths: list[int], number: str) -> bool:
    if len(lengths) == 2 and ":" in number:
        return lengths[0] <= 2 and lengths[1] == 2
    if len(lengths) == 2:
        return lengths[0] <= 2 and lengths[1] <= 2 and "-" not in number
    if len(lengths) == 3 and "-" in number:
        return lengths == [4, 2, 2]
    return len(lengths) == 3 and lengths[0] <= 2 and lengths[1] <= 2 and lengths[2] in (2, 4)


class Words:
    def __init__(self, pieces: list[str]):
        self.names = pieces
        self.at: dict[int, int] = {}
        # Like the program, by digest: two pieces of the same digest are one.
        for number, piece in enumerate(pieces):
            self.at.setdefault(digest(piece), number)
        self.sign = {sign: len(pieces) + number for number, sign in enumerate(SIGNS)}
        self.word = lru_cache(None)(self._word)
        self.pieces = lru_cache(None)(self._pieces)

    def _word(self, word: str) -> tuple[int, ...]:
        rest = ACCENT.sub("", word).replace("’", "'").replace("ʼ", "'").lower()
        found, is_start = [], True
        while rest:
            mark = digest("▁" if is_start else "")
            beginnings = []
            for sign in rest[: LONGEST - is_start]:
                mark = digest(sign, mark)
                beginnings.append(self.at.get(mark))
            known = [end for end, piece in enumerate(beginnings) if piece is not None]
            if known:
                found.append(beginnings[known[-1]])
                rest = rest[known[-1] + 1 :]
            elif not is_start:
                found.append(self.sign["<unk>"])
                rest = rest[1:]
            is_start = False
        return tuple(found)

    def _pieces(self, sentence: str) -> list[int]:
        chunks = sentence.split()
        found = [self.sign["<link>"]] if any(map(is_address, chunks)) else []
        number = ""
        for chunk, following in zip(chunks, chunks[1:] + [""]):
            if is_address(chunk):
                continue
            at = 0
            while at < len(chunk):
                sign = chunk[at]
                if sign in DIGITS:
                    match = NUMBER.match(chunk, at)
                    number += match.group()
                    at = match.end()
                    # "1 962" goes on in the next chunk.
                    if at < len(chunk) or not following or following[0] not in DIGITS:
                        found.append(self.sign[kind(number)])
                        number = ""
                elif sign.isalpha():
                    end = end_of_word(chunk, at)
                    found += self.word(chunk[at:end])
                    at = end
                else:
                    if sign in MARKS:
                        found.append(self.sign[MARKS[sign]])
                    at += 1
        return found[:MOST_PIECES]


def end_of_word(chunk: str, at: int) -> int:
    while at < len(chunk):
        joins = chunk[at] in APOSTROPHES and chunk[at + 1 : at + 2].isalpha()
        if not (chunk[at].isalpha() or ACCENT.match(chunk[at]) or joins):
            break
        at += 1
    return at
