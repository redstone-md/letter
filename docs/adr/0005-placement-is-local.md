# 0005. Placement is local

- Status: accepted
- Date: 2026-12-28

## Context
Needs me, Unclear and Later could be folders or labels on the server, so that a phone shows them
too. Then every wrong guess would move real mail in twelve mailboxes, other programs would see
folders appear, and servers differ in what they allow. Earlier versions moved suspected spam by
themselves, and that hid mail from every other device.

## Decision
A place is a mark in the local store. Letter moves, deletes or marks nothing on a server by its
own decision. Only what the user does travels there: reading a mail, a star, Archive, Delete,
Spam and Not spam. The rules may raise a mail or leave it unclear by themselves; a score, a
filter or a module can never lower one that a rule raised.

## Consequences
A wrong rule costs a line on a page, not a mail, and new rules can be tried on old mail. The
folders look the same in every other program. The price: the phone still shows the noise, a
second computer with Letter has its own cases, and a message that somebody deletes elsewhere has
to be kept as a copy while it is undecided.
