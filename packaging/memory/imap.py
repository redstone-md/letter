"""An IMAP server with invented mail, made from numbers and never stored.

Usage: python imap.py <port> <mailboxes> <mails in each> [home of Letter]
With a home it also writes the accounts and settings there and ends.
"""

import asyncio
import pathlib
import re
import sys

from mails import mail, structure

FOLDERS = {"INBOX": "", "Sent": "\\Sent", "Junk": "\\Junk", "Archive": "\\Archive"}
SHARE = {"INBOX": 0.7, "Sent": 0.05, "Junk": 0.05, "Archive": 0.2}
ABILITIES = "CAPABILITY IMAP4rev1 IDLE UIDPLUS MOVE CONDSTORE"
ITEM = re.compile(rb"BODY(?:\.PEEK)?\[([^\]]*)\](?:<(\d+)\.(\d+)>)?|[A-Z0-9.]+")


def count(folder, total):
    return int(total * SHARE[folder])


def numbers(text, last):
    for piece in text.split(","):
        low, _, high = piece.partition(":")
        low = last if low == "*" else int(low)
        high = low if not high else last if high == "*" else int(high)
        yield from range(min(low, high), min(max(low, high), last) + 1)


def literal(name, data):
    return b"%s {%d}\r\n%s" % (name, len(data), data)


def fetched(message, uid, items):
    answer = []
    for found in ITEM.finditer(items):
        word = found.group(0)
        if word.startswith(b"BODY") and found.group(1) is not None:
            section = found.group(1).decode()
            data, name = message.section(section), b"BODY[%s]" % found.group(1)
            if found.group(2):
                start, length = int(found.group(2)), int(found.group(3))
                data, name = data[start : start + length], name + b"<%d>" % start
            answer.append(literal(name, data))
        elif word == b"FLAGS":
            answer.append(b"FLAGS (%s)" % (b"\\Seen" if message.seen else b""))
        elif word == b"INTERNALDATE":
            answer.append(b'INTERNALDATE "%s"' % message.internal.encode())
        elif word == b"RFC822.SIZE":
            answer.append(b"RFC822.SIZE %d" % len(message.raw))
        elif word == b"BODYSTRUCTURE":
            answer.append(b"BODYSTRUCTURE " + structure(message))
        elif word == b"UID":
            answer.append(b"UID %d" % uid)
    return b"* %d FETCH (%s)\r\n" % (uid, b" ".join(answer))


class Session:
    def __init__(self, total, reader, writer):
        self.total, self.reader, self.writer = total, reader, writer
        self.box, self.folder = 0, "INBOX"

    async def say(self, *lines):
        self.writer.write("".join(line + "\r\n" for line in lines).encode())
        await self.writer.drain()

    async def serve(self):
        await self.say(f"* OK [{ABILITIES}] ready")
        while line := await self.reader.readline():
            tag, _, rest = line.decode().strip().partition(" ")
            verb, _, arguments = rest.partition(" ")
            if verb.upper() == "UID":
                verb, _, arguments = arguments.partition(" ")
            if not await self.answer(tag, verb.upper(), arguments):
                break
        self.writer.close()

    async def answer(self, tag, verb, arguments):
        last = count(self.folder, self.total)
        if verb == "CAPABILITY":
            await self.say(f"* {ABILITIES}")
        elif verb == "LOGIN":
            self.box = int(re.search(r"box(\d+)@", arguments).group(1))
        elif verb == "LIST":
            await self.say(*(f'* LIST ({role}) "/" "{name}"' for name, role in FOLDERS.items()))
        elif verb == "STATUS":
            name = re.match(r'"?(\w+)"?', arguments).group(1)
            size = count(name, self.total)
            facts = f"MESSAGES {size} UIDNEXT {size + 1} UIDVALIDITY 7 UNSEEN 3 HIGHESTMODSEQ 9"
            await self.say(f'* STATUS "{name}" ({facts})')
        elif verb in ("SELECT", "EXAMINE"):
            self.folder = re.match(r'"?(\w+)"?', arguments).group(1)
            size = count(self.folder, self.total)
            await self.say(
                "* FLAGS (\\Seen \\Flagged)", f"* {size} EXISTS", "* 0 RECENT",
                "* OK [UIDVALIDITY 7] valid", f"* OK [UIDNEXT {size + 1}] next",
                "* OK [HIGHESTMODSEQ 9] state",
            )
        elif verb == "SEARCH":
            await self.say("* SEARCH " + self.search(arguments, last))
        elif verb == "FETCH":
            await self.fetch(arguments, last)
        elif verb == "IDLE":
            await self.say("+ idling")
            if not await self.reader.readline():
                return False
        elif verb == "LOGOUT":
            await self.say("* BYE", f"{tag} OK")
            return False
        await self.say(f"{tag} OK done")
        return True

    def search(self, query, last):
        if query.startswith("SINCE"):
            return " ".join(map(str, range(max(1, last - last // 24), last + 1)))
        if "UNSEEN" in query:
            unread = (uid for uid in range(1, last + 1) if not mail(self.box, self.folder, uid, last).seen)
            return " ".join(map(str, unread))
        return ""

    async def fetch(self, arguments, last):
        which, _, items = arguments.partition(" ")
        if "CHANGEDSINCE" in items:
            return
        for uid in numbers(which, last):
            message = mail(self.box, self.folder, uid, last)
            self.writer.write(fetched(message, uid, items.encode()))
            await self.writer.drain()


def write_home(home, port, boxes):
    config = pathlib.Path(home) / "config"
    config.mkdir(parents=True, exist_ok=True)
    accounts = []
    for box in range(boxes):
        address = f"box{box}@mail{box}.example"
        accounts.append(f'[[accounts]]\nid = "{address}"\nname = "Box {box}"\naddress = "{address}"\n')
        for kind, number in (("imap", port), ("smtp", port + 1)):
            accounts.append(
                f'[accounts.{kind}]\nhost = "127.0.0.1"\nport = {number}\n'
                f'security = "plain"\nusername = "{address}"\n'
            )
    (config / "accounts.toml").write_text("\n".join(accounts), "utf-8")
    (config / "settings.toml").write_text(
        "[notifications]\nkeep-watching = true\nis-checked = true\n"
        "[updates]\ndaily = false\n[welcome]\nintro = true\ntour = true\n"
        "[start]\ncounts-all = true\n", "utf-8",
    )


async def main(port, total):
    server = await asyncio.start_server(
        lambda reader, writer: Session(total, reader, writer).serve(), "127.0.0.1", port
    )
    await server.serve_forever()


if __name__ == "__main__":
    PORT, BOXES, TOTAL = map(int, sys.argv[1:4])
    if len(sys.argv) > 4:
        write_home(sys.argv[4], PORT, BOXES)
    else:
        asyncio.run(main(PORT, TOTAL))
