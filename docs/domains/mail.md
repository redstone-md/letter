# Mail

## Store

Messages live in SQLite with a full-text index (FTS5). Lists, chats and search
read only the store, so they work offline.

- The first synchronisation takes the newest 500 messages of each folder.
- The HTML of a message and the pictures inside it are kept compressed, apart
  from its text. Search, the spam filter, chats and AI use the text.
- After an update that changes the store, mail is downloaded again.
- Attachments are listed by name and size. They cannot be opened or sent yet.
- Gmail's virtual folders, such as All Mail, are skipped: they repeat others.

## Threads and chats

A **thread** follows `References` and `In-Reply-To`. A **chat** in the
messenger view is everything exchanged with one person, group or mailing list
in one account. Quoted text is hidden in bubbles, and a subject is shown only
where it changes. Spam, trash and drafts are left out of both.

## HTML messages

`letter-html` draws a message in the mail view as its sender designed it. A
button in its header switches to text. Chats always show text.

- **No tracking.** Pictures from the internet are blocked until the user asks
  for them, for one message or for all from a sender. In spam they are never
  loaded on their own. Requests carry no cookies and no referrer.
- **No reach into the computer.** Scripts, frames and forms do not exist, local
  files are refused, and so are addresses in the local network. Behind an HTTP
  proxy, names are resolved by the proxy and only literal addresses are checked.
- **Honest links.** Only web and mail links open. Their real address is shown
  while the pointer is over them.
- **Colours.** A message that brings colours is shown on white paper. One
  without takes the theme, the font and the text size.
- **Width.** Messages wider than the window shrink to fit, to 45 % at most.
- **Quotes.** In a thread, repeated earlier messages are behind a "•••" button.

A page is drawn in strips of 400 pixels, and only strips near the visible part
are kept. SVG pictures are not shown.

## Changes

`Outbox` changes the server first and the store second when moving, because a
local move alone would be undone by the next synchronisation. If the target
folder does not exist, it is created. A copy of sent mail is filed in Sent,
except on Gmail, which files its own.

Once SMTP accepted a message, problems with filing the copy are only logged:
reporting them as a failure would make the user send the message twice.
