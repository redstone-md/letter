# Mail

## Store

Messages live in SQLite with a full-text index (FTS5). Lists, chats and search
read only the store, so they work offline.

- The first synchronisation takes the newest 500 messages of each folder.
- HTML messages are shown as text. Remote images are never requested, so
  senders cannot track opening.
- Attachments are listed by name and size. They cannot be opened or sent yet.
- Gmail's virtual folders, such as All Mail, are skipped: they repeat others.

## Threads and chats

A **thread** follows `References` and `In-Reply-To`. A **chat** in the
messenger view is everything exchanged with one person, group or mailing list
in one account. Quoted text is hidden in bubbles, and a subject is shown only
where it changes. Spam, trash and drafts are left out of both.

## Changes

`Outbox` changes the server first and the store second when moving, because a
local move alone would be undone by the next synchronisation. If the target
folder does not exist, it is created. A copy of sent mail is filed in Sent,
except on Gmail, which files its own.

Once SMTP accepted a message, problems with filing the copy are only logged:
reporting them as a failure would make the user send the message twice.
