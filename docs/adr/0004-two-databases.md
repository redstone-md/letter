# 0004. Two databases

- Status: accepted
- Date: 2026-12-28

## Context
Most of what Letter stores is a copy of the servers and can be read again. Cases, decisions,
reminders and drafts exist nowhere else. In one file, a damaged index or an update of the mail
tables would put both at risk, and every daily copy would hold gigabytes of mail.

## Decision
`mail.sqlite3` belongs to `letter-mail` and holds what the servers have. It may be thrown away
at any time: after damage or an update that changes it, the mail is read again. `work.sqlite3`
belongs to `letter-work` and holds the rest. It changes only by numbered migrations, is copied
before each of them and once a day, and is never emptied by the program.

Both files name a message by its account and a key made of Message-ID, date and sender, or of all
headers when it has no Message-ID, never by a row number. SQLite cannot write to both at once
without risk, so there is a fixed order: first `work.sqlite3`, then the place of the message,
then the alert. Every write may be repeated.

## Consequences
Losing the mail loses no decision, and copies stay small. Between two writes the files may
disagree for a moment or after a crash, so a repair at the start and every hour compares them.
Nothing can be joined across the two files in SQL. The addresses of senders and the source of
undecided mail stand in both.
