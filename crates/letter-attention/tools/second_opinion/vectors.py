"""Takes the vectors of our word pieces out of potion-multilingual-128M.

`pieces.xz` lists the pieces of that model that are written in the scripts of
our languages, in lower case, and were met in a sample of sentences from Tatoeba
in the 39 languages of Letter, with all short inner pieces. The vectors are not
in the repository; this program loads the model and writes `vectors.npy`.
"""

import json
import lzma
import unicodedata
from pathlib import Path

import numpy as np
from huggingface_hub import hf_hub_download
from safetensors import safe_open

HERE = Path(__file__).parent
MODEL = "minishlab/potion-multilingual-128M"
REVISION = "73908c3438cf03b6a01bcb9611d62b23d0726f08"
# Another spelling of a piece speaks for it with this part of its weight.
OTHER_SPELLING = 0.25
USUAL_LENGTH = 13


def load(name: str) -> str:
    return hf_hub_download(MODEL, name, revision=REVISION)


def pieces() -> list[str]:
    return lzma.decompress((HERE / "pieces.xz").read_bytes()).decode().split("\n")


def lower(piece: str) -> str:
    return unicodedata.normalize("NFC", piece.lower()).replace("’", "'").replace("ʼ", "'")


def main() -> None:
    known = json.loads(Path(load("tokenizer.json")).read_text())["model"]["vocab"]
    rows = safe_open(load("model.safetensors"), "numpy").get_tensor("embeddings")
    spellings: dict[str, list[int]] = {}
    for number, (piece, _) in enumerate(known):
        spellings.setdefault(lower(piece), []).append(number)
    wanted = pieces()
    vectors = np.zeros((len(wanted), rows.shape[1]), np.float32)
    for at, piece in enumerate(wanted):
        numbers = spellings[piece]
        share = np.array([np.exp(known[n][1]) * (1 if known[n][0] == piece else OTHER_SPELLING) for n in numbers])
        vectors[at] = (rows[numbers].astype(np.float32) * (share / share.sum())[:, None]).sum(0)
    # Rare words have long vectors; the root keeps some of that.
    length = np.linalg.norm(vectors, axis=1, keepdims=True)
    np.save(HERE / "vectors.npy", vectors / (length + 1e-6) * np.sqrt(length / USUAL_LENGTH))


if __name__ == "__main__":
    main()
