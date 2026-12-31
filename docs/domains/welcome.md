# Welcome, setup and tour

What somebody sees who starts Letter for the first time, on Windows from the last page of the
[setup program](../install.md#windows). The code is in
`crates/letter-app/src/welcome/`, its state in `session/welcome.rs` and `session/tour.rs`.

## When it is shown

| At the start | On screen |
|---|---|
| No mailbox, nothing noted | The welcome with its intro |
| No mailbox, the intro was seen | Now, which offers to connect a mailbox or to look at the example |
| `welcome.step` is set | Now with "The setup is not finished". It goes on at that step |
| Mailboxes, nothing noted | Nothing of this. Once the first look is over, one line offers the tour |
| `accounts.toml` cannot be read | Never the welcome: the form, with a notice about the file |

The intro counts as seen when it ends or is skipped, not when it begins. Any key, any click and
a new size of the window end it with its last picture. It does not move with animations off,
without a graphics card, or when two pictures in a row take longer than 24 ms.

## The setup

Four steps with one question per page. The first has pages of its own:

1. **Mail.** Mailboxes of other mail programs, with their passwords where Letter can read them.
   While none is connected, the main button leads to the next one that needs its password,
   or to the page of Google for all mailboxes that sign in there.
   Otherwise the address or the service, then a guide: what to press at the service beside the
   form. When a server refuses the password, the guide gives way to what to check, and
   everything typed stays in its field.
2. **Old mail.** Count unread mail from today, from another day, or all of it. Left out for
   somebody who sets Letter up again and has fewer than 50 unread mails.
3. **Alerts.** A number only or names as well, the quiet hours, and an example.
4. **In the background.** Whether Letter goes on without its window.

A page is saved by its own "Next" through the same functions as the settings page, so a closed
window loses only the open page. Passwords are never part of what is noted.

Settings, About offers the tour, the setup and the intro again; Ctrl+K knows "tour" and "setup".

## The tour

Five stops on the invented mail of the demo, in a window and a process of its own, so nothing
real can be touched. Letter starts itself with `--demo --tour`, its language and its theme.

Nothing is dimmed or locked: a card stands beside a control, and the stop is over when the
user did the thing, by key or by mouse. `Session::follow_tour` watches for that. A control says
where it is while it is drawn (`welcome/tour/targets.rs`), and only while a tour runs. An open
dialog hides the card.

## The picture

`welcome/scene/` draws a heap of 76 letters, three of which rise and send a ribbon to a line of
the sheet. Where each letter lies at each moment is a table, worked out beforehand, so the
program computes no physics. Whether the pictures come in time is judged by `welcome/intro.rs`.
With `LETTER_LOG=letter_app=debug` the log says how long painting took.
