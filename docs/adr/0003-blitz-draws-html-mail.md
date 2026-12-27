# 0003. Blitz draws HTML mail

- Status: accepted
- Date: 2026-12-27

## Context
Most mail is HTML, and its text version loses tables, pictures and buttons.
The web view of the operating system would show it exactly, but it adds a
browser process per window, differs between systems, and cannot be placed
inside a GPUI layout on Linux.

## Decision
`letter-html` lays messages out with Blitz, which combines the CSS engine of
Firefox with its own layout, and paints them on the CPU into strips that GPUI
shows as pictures. An open message has a thread to itself, which later messages use again. Blitz has no scripts,
and Letter answers all its requests for files itself.

## Consequences
No browser process, and the same result on every system. Blitz is a beta, so
its versions are pinned exactly, and some rare layouts will differ from a
browser. A page that crashes or is nested too deeply falls back to text; for
this, release builds unwind on panic. The engine makes the program larger.
