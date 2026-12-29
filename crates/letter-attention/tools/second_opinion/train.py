"""Trains the second opinion and writes `trained.bin`.

    python train.py [--without SET] [--out FILE]

`--without` leaves one collection of `mails.jsonl.xz` out and says how well its
mail is told apart, for measuring on mail that the table never saw.
"""

import argparse
import json
import lzma
from pathlib import Path

import numpy as np
import torch
from sklearn.metrics import roc_auc_score
from sklearn.model_selection import GroupKFold

import vectors
from export import export
from net import fit, weigh
from words import Words

HERE = Path(__file__).parent
TRAINED = HERE / "../../src/domain/second_opinion/trained.bin"
# Share of ordinary mail in which the reader may see something. The rules ask it
# only about mail they have nothing against, and ask more of mail to many.
RAISED = 0.35
# The others hold mail in languages or of kinds that say nothing about an
# ordinary mailbox.
LIKE_A_MAILBOX = {"stream", "recall", "own", "corpus"}


def main() -> None:
    options = argparse.ArgumentParser(description=__doc__)
    options.add_argument("--without")
    options.add_argument("--out", type=Path, default=TRAINED)
    chosen = options.parse_args()
    torch.set_num_threads(1)
    words = Words(vectors.pieces())
    table = torch.from_numpy(np.load(HERE / "vectors.npy"))
    mails = read_mails()
    known = [mail for mail in mails if mail["set"] != chosen.without]
    bar = find_bar(words, table, known)
    net = fit(words, table, known, seed=0)
    export(net, words, bar, chosen.out)
    unseen = [mail for mail in mails if mail["set"] == chosen.without]
    if unseen:
        report(f"without {chosen.without}", unseen, weigh(net, words, unseen))


def read_mails() -> list[dict]:
    lines = lzma.decompress((HERE / "mails.jsonl.xz").read_bytes()).decode().splitlines()
    return [json.loads(line) for line in lines]


def find_bar(words: Words, table: torch.Tensor, mails: list[dict]) -> float:
    """From weights that nets give to mail they were not trained on."""
    weights = np.zeros(len(mails))
    folds = GroupKFold(4).split(mails, groups=[mail["group"] for mail in mails])
    for learnt, left_out in folds:
        net = fit(words, table, [mails[at] for at in learnt], seed=1)
        weights[left_out] = weigh(net, words, [mails[at] for at in left_out])
    report("four folds", mails, weights)
    ordinary = [not mail["important"] and mail["set"] in LIKE_A_MAILBOX for mail in mails]
    return float(np.quantile(weights[ordinary], 1 - RAISED))


def report(name: str, mails: list[dict], weights: np.ndarray) -> None:
    important = np.array([mail["important"] for mail in mails])
    line = [f"{name}: {important.sum()} of {len(mails)} mails important"]
    line.append(f"area under the curve {roc_auc_score(important, weights):.3f}")
    for share in (0.05, 0.1, 0.35):
        bar = np.quantile(weights[~important], 1 - share)
        line.append(f"{(weights[important] > bar).mean():.0%} found when {share:.0%} of the ordinary are raised")
    print(", ".join(line), flush=True)


if __name__ == "__main__":
    main()
