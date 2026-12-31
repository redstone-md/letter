"""Invented mail. The same mailbox, folder and number always give the same mail."""

import base64
import datetime
import functools
import random

SENDERS = [
    ("Nordwind Hosting", "notice@nordwind-host.example"), ("Forgehub", "noreply@forgehub.example"),
    ("Dev Roundup", "news@dev-roundup.example"), ("Clara Whitcombe", "clara@whitcombe-tea.example"),
    ("Banka Orlice", "info@bankaorlice.example"), ("Облачко", "support@oblachko.example"),
    ("Skylane", "notify@skylane-air.example"), ("Paystile", "bills@paystile.example"),
    ("Jana Havelková", "jana@kavarna-lipka.example"), ("Игорь Лаптев", "igor@pochta-lic.example"),
    ("Werkstatt Lindner", "post@lindner-werkstatt.example"), ("Monitor", "root@db-1.severlab.example"),
]
SUBJECTS = [
    "Your invoice {n} is ready", "[panel] build {n} passed on main", "Weekly roundup, issue {n}",
    "Re: the meeting on Thursday, note {n}", "Potvrzení objednávky {n}", "Акт {n} за месяц",
    "Backup of db-{m} finished", "Ihre Bestellung {n} wurde versandt", "Lunch next week?",
    "New comment on ticket {n}", "Please confirm the date of delivery {n}", "Server web-{m} is up again",
]
WORDS = (
    "the report of this week shows that all backups were made and the new server answers faster than before "
    "we send you the overview with prices dates and names please look at it when you have time "
    "zpráva obsahuje přehled objednávek a termínů dodání děkujeme za spolupráci s naším obchodem "
    "сообщаем что заказ принят документы готовы и доступны в личном кабинете спасибо за работу "
    "die lieferung kommt am montag bitte prüfen sie die adresse und die menge vielen dank"
).split()
NOW = datetime.datetime.now(datetime.timezone.utc).replace(microsecond=0)
PICTURES = "".join(f".c{n}{{color:#{n:03x}{n:03x};padding:{n % 20}px}}" for n in range(80))


class Mail:
    def __init__(self, head, content, parts, seen, at):
        self.head, self.content, self.parts, self.seen = head, content, parts, seen
        self.internal = at.strftime("%d-%b-%Y %H:%M:%S +0000")
        self.raw = head + content

    def section(self, name):
        if name == "":
            return self.raw
        if name == "HEADER":
            return self.head
        path, _, wanted = name.partition(".MIME")
        head, body = self.parts.get(path, (b"", b""))
        return head if name.endswith(".MIME") else body


def words(chance, amount):
    lines = (" ".join(chance.choices(WORDS, k=12)) for _ in range(amount))
    return "\r\n".join(lines)


def encoded(text):
    return base64.encodebytes(text.encode()).replace(b"\n", b"\r\n")


@functools.lru_cache(maxsize=256)
def mail(box, folder, uid, last):
    chance = random.Random(f"{box}/{folder}/{uid}")
    name, address = chance.choice(SENDERS)
    own = f"box{box}@mail{box}.example"
    if folder == "Sent":
        name, address = f"Box {box}", own
    age = (last - uid) * 700 / max(last, 1) + chance.random() / 4
    at = NOW - datetime.timedelta(days=age)
    subject = chance.choice(SUBJECTS).format(n=chance.randrange(10**5), m=chance.randrange(9))
    coded = lambda text: f"=?utf-8?B?{base64.b64encode(text.encode()).decode()}?="
    domain = address.split("@")[1]
    head = (
        f"Return-Path: <{address}>\r\n"
        f"Authentication-Results: mx.mail{box}.example; dkim=pass header.d={domain}; dmarc=pass header.from={domain}\r\n"
        f"Received: from out.{domain} (192.0.2.{chance.randrange(1, 250)}) by mx.mail{box}.example; {at:%a, %d %b %Y %H:%M:%S} +0000\r\n"
        f"From: {coded(name)} <{address}>\r\nTo: {own}\r\nSubject: {coded(subject)}\r\n"
        f"Date: {at:%a, %d %b %Y %H:%M:%S} +0000\r\nMessage-ID: <{box}.{folder}.{uid}@{domain}>\r\nMIME-Version: 1.0\r\n"
    )
    kind = chance.random()
    plain = f"{subject}\r\n\r\n{words(chance, chance.randrange(3, 40))}\r\n\r\n{name}\r\n"
    seen = folder != "INBOX" or chance.random() < 0.9
    text_head = b'Content-Type: text/plain; charset="utf-8"\r\nContent-Transfer-Encoding: base64\r\n\r\n'
    if kind < 0.4:
        body = encoded(plain)
        return Mail(head.encode() + text_head, body, {"1": (b"", body)}, seen, at)
    if kind < 0.75:
        head += f"List-Unsubscribe: <https://{domain}/u/{uid}>\r\nPrecedence: bulk\r\n"
    rows = "".join(
        f'<tr><td class="c{n % 80}" style="font-family:Arial;padding:8px">{words(chance, 2)}</td></tr>'
        for n in range(chance.randrange(10, 120))
    )
    html = f"<html><head><style>{PICTURES}</style></head><body><table>{rows}</table></body></html>"
    html_head = text_head.replace(b"plain", b"html")
    parts = {"1": (text_head, encoded(plain)), "2": (html_head, encoded(html))}
    if kind > 0.96:
        file_head = (
            b'Content-Type: application/zip; name="files.zip"\r\nContent-Transfer-Encoding: base64\r\n'
            b'Content-Disposition: attachment; filename="files.zip"\r\n\r\n'
        )
        data = base64.encodebytes(chance.randbytes(chance.randrange(50, 300) * 1024))
        parts["3"] = (file_head, data.replace(b"\n", b"\r\n"))
    content = b"".join(b"--limit\r\n" + top + body + b"\r\n" for top, body in parts.values())
    subtype = "mixed" if "3" in parts else "alternative"
    head += f'Content-Type: multipart/{subtype}; boundary="limit"\r\n\r\n'
    return Mail(head.encode(), content + b"--limit--\r\n", parts, seen, at)


def structure(message):
    """BODYSTRUCTURE as far as Letter reads it."""
    texts = []
    for path, (head, body) in message.parts.items():
        size, lines = len(body), body.count(b"\n")
        if b"application/zip" in head:
            texts.append(
                b'("application" "zip" ("name" "files.zip") NIL NIL "base64" %d NIL '
                b'("attachment" ("filename" "files.zip")) NIL NIL)' % size
            )
        else:
            sort = b"html" if b"text/html" in head else b"plain"
            texts.append(
                b'("text" "%s" ("charset" "utf-8") NIL NIL "base64" %d %d NIL NIL NIL NIL)' % (sort, size, lines)
            )
    if len(texts) == 1:
        return texts[0]
    subtype = b"mixed" if len(texts) == 3 else b"alternative"
    return b"(%s \"%s\" (\"boundary\" \"limit\") NIL NIL NIL)" % (b"".join(texts), subtype)
