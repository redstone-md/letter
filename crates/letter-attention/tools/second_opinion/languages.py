"""Measures how well the net tells mail apart in a language it never saw.

    python languages.py

Seven nets are trained, each without five of the languages that have a
collection of their own. The last lines name the weakest: there the reader may
ask the user to look, but may not say that nothing is in a mail.
"""

import numpy as np
import torch
from sklearn.metrics import roc_auc_score

import vectors
from net import fit, weigh
from train import HERE, read_mails
from words import Words

FOLDS = 7


def main() -> None:
    torch.set_num_threads(1)
    words = Words(vectors.pieces())
    table = torch.from_numpy(np.load(HERE / "vectors.npy"))
    mails = read_mails()
    languages = sorted({mail["language"] for mail in mails if mail["set"] == "langs"})
    measured = []
    for fold in range(FOLDS):
        left_out = languages[fold::FOLDS]
        known = [mail for mail in mails if mail["language"] not in left_out]
        net = fit(words, table, known, seed=0)
        for language in left_out:
            unseen = [mail for mail in mails if mail["language"] == language]
            important = [mail["important"] for mail in unseen]
            area = roc_auc_score(important, weigh(net, words, unseen))
            measured.append((area, language, len(unseen)))
    for area, language, count in sorted(measured, reverse=True):
        print(f"{language}: area under the curve {area:.3f} on {count} mails")


if __name__ == "__main__":
    main()
