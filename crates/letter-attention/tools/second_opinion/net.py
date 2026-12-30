"""The net that `src/domain/second_opinion/layers.rs` computes."""

from random import Random

import numpy as np
import torch
from torch import nn
from torch.nn import functional

from lines import Mixer
from words import SIGNS, Words

POINTS, HIDDEN = 8, 16
EPOCHS, BATCH = 24, 128
USUAL_LINES, LEGAL_LINES = 0.3, 0.25
# A sentence alone counts a little less than the whole mail.
ALONE = 0.5


class Batch:
    """Mails as one long row of pieces; each piece knows its sentence and mail."""

    def __init__(self, words: Words, mails: list[list[str]]):
        pieces, sentence, mail, subject = [], [], [], []
        for number, sentences in enumerate(mails):
            read = [words.pieces(text) for text in sentences]
            has_subject = bool(read[0])
            read = [found for found in read if found] or [[words.sign["<unk>"]]]
            for place, found in enumerate(read):
                pieces += found
                sentence += [len(mail)] * len(found)
                mail.append(number)
                subject.append(float(has_subject and place == 0))
        self.pieces, self.sentence, self.mail = map(torch.tensor, (pieces, sentence, mail))
        self.subject = torch.tensor(subject)
        self.mails = len(mails)


class Net(nn.Module):
    def __init__(self, vectors: torch.Tensor):
        super().__init__()
        self.vectors = vectors
        width, signs = vectors.shape[1], len(SIGNS)
        self.point = nn.Linear(width, POINTS, bias=False)
        self.matters = nn.Linear(width, 1)
        self.sign_point = nn.Embedding(signs, POINTS)
        self.sign_matters = nn.Embedding(signs, 1)
        self.alone = nn.Embedding(len(vectors) + signs, 1)
        self.gate = nn.ModuleList([nn.Linear(POINTS + 1, HIDDEN), nn.Linear(HIDDEN, 1)])
        self.mail = nn.ModuleList([nn.Linear(POINTS, HIDDEN), nn.Linear(HIDDEN, 1)])
        nn.init.normal_(self.point.weight, std=0.15)
        nn.init.normal_(self.sign_point.weight, std=0.1)
        for part in (self.matters.weight, self.matters.bias, self.sign_matters.weight, self.alone.weight):
            nn.init.zeros_(part)
        nn.init.ones_(self.gate[1].bias)
        self.drop = nn.Dropout(0.3)

    def rows(self, pieces: torch.Tensor) -> tuple[torch.Tensor, torch.Tensor]:
        """For each piece how much it matters, as a logarithm, and its point."""
        known = pieces < len(self.vectors)
        point = torch.empty(len(pieces), POINTS)
        matters = torch.empty(len(pieces), 1)
        vectors, signs = self.vectors[pieces[known]], pieces[~known] - len(self.vectors)
        point[known], matters[known] = self.point(vectors), self.matters(vectors)
        point[~known], matters[~known] = self.sign_point(signs), self.sign_matters(signs)
        return matters.clamp(-3, 3), point

    def forward(self, batch: Batch) -> torch.Tensor:
        matters, point = self.rows(batch.pieces)
        matters = matters.exp()
        if self.training:
            matters = matters * (torch.rand(len(matters), 1) > 0.15).float()
        words = torch.cat([point * matters, matters, self.alone(batch.pieces), torch.ones(len(matters), 1)], 1)
        said = torch.zeros(len(batch.mail), words.shape[1]).index_add(0, batch.sentence, words)
        gate = self._through(self.gate, torch.cat([self._mean(said), batch.subject[:, None]], 1))
        gate = torch.sigmoid(gate)
        # Of the count only the root is taken.
        shares = torch.cat([gate.expand(-1, POINTS + 2), gate**2], 1)
        mail = torch.zeros(batch.mails, words.shape[1]).index_add(0, batch.mail, said * shares)
        alone, count = mail[:, POINTS + 1], mail[:, POINTS + 2]
        return self._through(self.mail, self._mean(mail))[:, 0] + alone / torch.sqrt(count + 1)

    def _mean(self, sums: torch.Tensor) -> torch.Tensor:
        return self.drop(sums[:, :POINTS] / (sums[:, POINTS : POINTS + 1] + 1))

    def _through(self, layers: nn.ModuleList, point: torch.Tensor) -> torch.Tensor:
        return layers[1](self.drop(torch.relu(layers[0](point))) if layers is self.mail else torch.relu(layers[0](point)))


def fit(words: Words, vectors: torch.Tensor, mails: list[dict], seed: int) -> Net:
    torch.manual_seed(seed)
    dice = Random(seed)
    net = Net(vectors)
    deep = [part for name, part in net.named_parameters() if not name.startswith("alone")]
    groups = [dict(params=deep, lr=4e-3, weight_decay=0.02), dict(params=[net.alone.weight], lr=2e-2, weight_decay=0.05)]
    steps = torch.optim.AdamW(groups)
    important = sum(mail["important"] for mail in mails)
    quiet: dict[str, list[list[str]]] = {}
    for mail in mails:
        if not mail["important"] and len(mail["parts"][0]) > 1:
            quiet.setdefault(mail["language"], []).append(mail["parts"][0])
    mixer = Mixer(quiet, USUAL_LINES, LEGAL_LINES)
    total = EPOCHS * (len(mails) // BATCH + 1)
    pace = torch.optim.lr_scheduler.OneCycleLR(steps, [group["lr"] for group in groups], total_steps=total)
    for _ in range(EPOCHS):
        order = dice.sample(mails, len(mails))
        for start in range(0, len(order), BATCH):
            chosen = order[start : start + BATCH]
            texts = [mixer.mix(dice.choice(mail["parts"]), mail["language"], mail["important"], dice) for mail in chosen]
            wanted = torch.tensor([float(mail["important"]) for mail in chosen])
            rare = torch.tensor((len(mails) - important) / important)
            loss = functional.binary_cross_entropy_with_logits(net(Batch(words, texts)), wanted, pos_weight=rare)
            steps.zero_grad()
            loss.backward()
            nn.utils.clip_grad_norm_(net.parameters(), 1.0)
            steps.step()
            pace.step()
    return net.eval()


def weigh(net: Net, words: Words, mails: list[dict]) -> np.ndarray:
    """As the program does: the whole mail or its strongest sentence."""
    texts, owner, less = [], [], []
    for number, mail in enumerate(mails):
        for part in mail["parts"]:
            views = [part] + [[part[0], sentence] for sentence in part[1:]]
            texts += views
            owner += [number] * len(views)
            less += [0.0] + [ALONE] * (len(views) - 1)
    weights = np.full(len(mails), -np.inf)
    with torch.no_grad():
        for start in range(0, len(texts), 256):
            part = slice(start, start + 256)
            found = net(Batch(words, texts[part])).numpy() - np.array(less[part])
            np.maximum.at(weights, owner[part], found)
    return weights
