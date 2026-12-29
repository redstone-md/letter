# Training the second opinion

What the second opinion is and what it may do stands in
[docs/attention.md](../../../../docs/attention.md). Here are the programs and the
mail that `src/domain/second_opinion/trained.bin` comes from. Letter itself needs
none of this: the table is part of the program, and nothing is loaded or sent.

| File | What it is |
|---|---|
| `mails.jsonl.xz` | 7,973 invented mails in 39 languages, cut into sentences as Letter does it, 3,073 of them important |
| `lines/` | thanks, footers and legal notices in these languages, which are mixed into the mails |
| `pieces.xz` | the 168,519 word pieces of the table |
| `vectors.py` | loads the public word vectors and writes `vectors.npy` (170 MB, not in the repository) |
| `train.py` | trains the net and writes `trained.bin`; `lines.py`, `net.py`, `export.py` and `words.py` belong to it |
| `languages.py` | measures the net in languages it was not trained on; the ten weakest stand in `WEAK_IN` of `src/domain/second_opinion.rs` |
| `compare.py` | computes the weights from the file once more, to check the program |

```sh
python3 -m venv /tmp/letter-train && . /tmp/letter-train/bin/activate
pip install -r requirements.txt
python vectors.py
python train.py
python compare.py
```

`train.py` needs some ten minutes on one processor core, 3 GB of memory and no
graphics card. The same versions on the same machine give the same file, byte for
byte. After a change of the file:

1. put the weights that `compare.py` prints into `tests/second_opinion.rs`;
2. raise `Triage::RULE_VERSION`;
3. compare `WEAK_IN` with the last lines of `python languages.py`;
4. play the streams with `LETTER_READER=own` in the example `measure_corpus`.

`python train.py --without recall --out /tmp/other.bin` leaves one collection
out. `LETTER_READER=/tmp/other.bin` then measures the rules on mail the table has
never seen. A figure for mail that is in `mails.jsonl.xz` says nothing about the
mail of tomorrow.

Every new mail in the collection has to be invented, with example domains.
Licences: [LICENSES.md](LICENSES.md).
