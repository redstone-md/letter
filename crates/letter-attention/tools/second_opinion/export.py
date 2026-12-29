"""Writes a trained net as the file that `second_opinion/layers.rs` reads."""

import struct
from pathlib import Path

import numpy as np
import torch

from net import HIDDEN, POINTS, Net
from words import SIGNS, Words, digest

NAME = b"LETTER-2"


def export(net: Net, words: Words, bar: float, path: Path) -> None:
    """`bar` becomes zero, so that the program compares with nothing else."""
    count = len(words.names) + len(SIGNS)
    with torch.no_grad():
        matters, point = net.rows(torch.arange(count))
        columns = torch.cat([matters, point], 1).numpy()
        limit = np.quantile(np.abs(columns), 0.9995, axis=0)
        limit[0] = 3
        scales = limit / 127
        alone = net.alone.weight.numpy()
        alone_scale = np.quantile(np.abs(alone), 0.9999) / 127 + 1e-9
        table = np.concatenate([as_bytes(columns / scales), as_bytes(alone / alone_scale)], 1)
        layers = [layer(net.gate[0]), layer(net.gate[1]), layer(net.mail[0]), layer(net.mail[1], bar)]
    # Sorted by digest. A sign goes before a word that has the same one.
    digests = np.array([digest(name) for name in words.names + SIGNS], np.uint32)
    kept: dict[int, int] = {}
    for row in [*range(len(words.names), count), *range(len(words.names))]:
        kept.setdefault(int(digests[row]), row)
    order = [kept[mark] for mark in sorted(kept)]
    head = NAME + struct.pack("<II", POINTS + 1, HIDDEN)
    numbers = [floats(scales), *layers, floats([alone_scale])]
    path.write_bytes(head + b"".join(numbers) + digests[order].astype("<u4").tobytes() + table[order].tobytes())


def as_bytes(values: np.ndarray) -> np.ndarray:
    return (np.clip(np.rint(values), -127, 127) + 128).astype(np.uint8)


def layer(part: torch.nn.Linear, less: float = 0.0) -> bytes:
    return floats(np.concatenate([part.weight.numpy(), part.bias.numpy()[:, None] - less], 1))


def floats(values: object) -> bytes:
    return np.asarray(values, "<f4").tobytes()
