"""Computes the weights once more from `trained.bin`, to check the program.

    LETTER_CORPUS=... LETTER_SENTENCES=list.jsonl \\
        cargo run --release -p letter-attention --example second_opinion
    python compare.py list.jsonl

Without a list it prints the weights that `tests/second_opinion.rs` expects.
"""

import json
import struct
import sys
from pathlib import Path

import numpy as np

import vectors
from net import ALONE
from train import TRAINED
from words import SIGNS, Words, digest

EXAMPLES = [
    ["Invoice 12", "You paid 1.240,00 € twice, didn't you?"],
    ["Срок 31.12.2026", "Сервер web-1 не отвечает, см. https://status.example/7"],
    ["お知らせ", "Τα στοιχεία: 98 % ΟΚ!"],
]


class Numbers:
    def __init__(self, path: Path):
        self.bytes = path.read_bytes()
        width, hidden = struct.unpack("<II", self.bytes[8:16])
        self.at = 16
        self.scales = self._floats(width)
        self.gate = self._floats(hidden, width + 1), self._floats(1, hidden + 1)
        self.mail = self._floats(hidden, width), self._floats(1, hidden + 1)
        alone_scale = self._floats(1)
        columns = width + 1
        count = (len(self.bytes) - self.at) // (4 + columns)
        digests = np.frombuffer(self.bytes, "<u4", count, self.at)
        table = np.frombuffer(self.bytes, np.uint8, offset=self.at + 4 * count).reshape(count, columns)
        self.words = Words(vectors.pieces())
        names = [digest(name) for name in self.words.names + SIGNS]
        self.rows = (table[np.searchsorted(digests, names)].astype(np.float32) - 128) * np.append(self.scales, alone_scale)

    def _floats(self, *shape: int) -> np.ndarray:
        count = int(np.prod(shape))
        found = np.frombuffer(self.bytes, "<f4", count, self.at).reshape(shape)
        self.at += 4 * count
        return found

    def weigh(self, sentences: list[str]) -> float | None:
        shares = []
        for place, sentence in enumerate(sentences):
            pieces = self.words.pieces(sentence)
            if pieces:
                rows = self.rows[pieces]
                matters = np.exp(rows[:, :1])
                sums = np.concatenate([matters, rows[:, 1:-1] * matters, rows[:, -1:], np.ones((len(rows), 1))], 1).sum(0)
                gate = 1 / (1 + np.exp(-through(self.gate, np.append(mean(sums), place == 0))))
                shares.append((place, sums * np.append(np.full(len(sums) - 1, gate), gate**2)))
        if not shares:
            return None
        subject = sum(share for place, share in shares if place == 0)
        single = [self._total(subject + share) - ALONE for place, share in shares if place > 0]
        return max([self._total(sum(share for _, share in shares)), *single])

    def _total(self, sums: np.ndarray) -> float:
        return float(through(self.mail, mean(sums)) + sums[-2] / np.sqrt(sums[-1] + 1))


def mean(sums: np.ndarray) -> np.ndarray:
    return sums[1:-2] / (sums[0] + 1)


def through(layers: tuple[np.ndarray, np.ndarray], point: np.ndarray) -> float:
    first, last = layers
    hidden = np.maximum(first[:, :-1] @ point + first[:, -1], 0)
    return (last[:, :-1] @ hidden + last[:, -1])[0]


def main() -> None:
    numbers = Numbers(TRAINED)
    if len(sys.argv) == 1:
        for sentences in EXAMPLES:
            print(sentences, round(numbers.weigh(sentences), 6))
        return
    differences = []
    for line in Path(sys.argv[1]).read_text().splitlines():
        mail = json.loads(line)
        weights = [weight for part in mail["parts"] if (weight := numbers.weigh(part)) is not None]
        if weights:
            differences.append(abs(max(weights) - mail["weight"]))
    print(f"{len(differences)} mails, greatest difference {max(differences):.6f}")


if __name__ == "__main__":
    main()
