# Export, import and copies

`letter-work::Transfer` writes everything the user would miss into one file and adds
such a file to another computer. Settings also name a folder that gets this file once a
day. All of it is in `crates/letter-work/src/transfer`.

## The file

A zip archive with the ending `.letter`, read from front to back:

| Entry | Contents |
|---|---|
| `manifest.json` | Kind, format, layout of `work.sqlite3`, version of Letter, time, and each other entry with its size |
| `settings.toml` | Preferences |
| `accounts.toml` | Accounts, servers and signatures |
| `replies.toml` | Saved replies; missing when there are none |
| `spam.toml` | What the spam filter learned; missing when it learned nothing |
| `themes/<id>.toml` | The user's themes |
| `work.sqlite3` | Cases, decisions, approvals, drafts, sent mail, address book, history, saved searches, newsletters that were left |

No password, sign-in token or API key is in it: they stay in the key store of the system.
It is not encrypted, and it holds letters. It gets its name only once it is complete, on
the disk, and was read back as an import would read it. On Linux and macOS only its owner
can read it.

The format grows when an older Letter could not read the file or would lose something. A
Letter that is too old for the format or the layout changes nothing and names the version it
needs. Files of every earlier layout can be imported.

## Reading a file

Nothing here changes before the whole file was read and checked:

- Only the names in the table are accepted, and each entry has exactly the size that the
  manifest names. Sizes, the number of entries and the growth while unpacking are limited.
- The database is opened for reading, without its triggers and views. Its rows are copied
  one by one, with their types checked, into a database that Letter made itself. Then every
  value is read once with the type that the program uses for it.
- An account has to be one that could be typed in. A sign-in on the page of Microsoft or
  Google is only kept for servers of that service.

`Import::preview` adds everything and takes it back, so its numbers are those of
`Import::apply`.

## Adding

An import only adds. The same file adds nothing a second time.

- **Cases** are the same when they have a message in common. The later change of the state
  counts, but a case with newer mail here stays open. All numbers are given anew, and
  whatever names a case or a decision follows.
- **Decisions** keep their moment. An older one that was replaced here meanwhile stands in
  the journal as taken back at that later moment.
- **Queued mail** arrives as drafts, so two computers never send the same letter. The preview
  says which of them may be out already. Files that a draft of the first composer only named
  by a path are listed as lost. A letter for later loses its time; the preview names it.
- **Newsletters** that were left stay left. A wish that was not carried out yet goes on only
  after another word of the user, for the other computer still carries it out. A letter to a
  list that was not out is therefore no draft.
- **Saved searches** stand behind those that are here. One with the same name and limits is
  not added again.
- **Saved replies** come without their files, whose names are listed as lost: a path from
  elsewhere is never opened. Under a name that is taken, the reply here stays.
- **Marks and moves** that were on their way are cancelled. The computer that wrote the file
  still carries them out.
- **Alerts** that were not shown over there are not shown here.
- **Sent mail** stands in the journal and is over. It is not filed into Sent again. The copy
  of a draft on a server belongs to the other computer, so nothing here removes it.
- **Accounts** that are here keep servers and sign-in. New ones need a sign-in and come as
  they stand in the file.
- **Settings** are taken over if the user wants that. The folder for
  copies and the [address for updates](updates.md) with its consent belong to one computer.
- **Trust** changes only with a consent of its own, and `ImportPreview::access` names each
  piece of it: programs and modules that read mail, senders whose pictures are shown, another
  registration for signing in, own addresses, forwarders and a signature for an account that
  is here, and what was said about an organisation (importance, quiet hours, page for answers,
  joined domains). Without it, all of this stays as it is here.
- **Health, traffic, fill levels and reminders already told** belong to one computer and stay there.

The preview counts every row that would come, those without a number of their own in `rest`.

Everything is written inside one transaction of `work.db`. If a step fails, files that were
written beside it are taken back. After a power cut the same file completes what is missing.

## In the window

"Your data" in the settings has all of it; `session/data/` runs the work off the interface
thread and `settings/data/` shows it.

- **Export** asks for a place. Without a file dialog the file goes to Downloads.
- **Import** reads the file, shows a sheet with everything that would change, and changes
  nothing before the button is pressed. The tick for access is never set beforehand; the one
  for the settings only when no account is here. The form for the first mailbox offers it too.
- **Before the accounts are written**, passwords that this computer still has under their names
  are removed: the file names the servers, so an old password must not go there.
- **Going back** first counts what is newer than the copy. It is refused while a letter is open or
  waits to go out. Mailboxes stop meanwhile and all mail is learned anew afterwards.
  Marks and moves that had not reached a server by then are lost.

## The daily copy into a folder

`Transfer::copy_to_folder` writes `letter-<computer>-<day>.letter` into `data.copy-folder`
once a day and keeps the last seven of this computer. `<computer>` is made up once and says
nothing about it, so several computers may share a folder and none removes the copies of
another. A missing folder is never created. `FolderState` holds the last copy and since when
it fails; after three days `is_overdue` says that the user should hear of it. When the disk
is so full that a failure cannot be noted, the date of the last copy counts.

A copy is called `.letter-<computer>-….part` until it is complete. What an interrupted one
left is removed an hour later at the earliest, before the next copy.

The copies in `copies` beside the data are made in any case, see
[two databases](../adr/0004-two-databases.md).

## Going back to a copy

`WorkStore::all_copies` lists them, `done_since` counts what is newer than one of them, and
`go_back` puts its content in the place of everything in `work.sqlite3`:

- The copy is checked in full and brought to the current layout beside the data first. A
  damaged one, or one of a newer Letter, changes nothing.
- Nobody goes back while letters wait to go out: a copy cannot tell whether a server has them.
- The state before is kept as `work-before-going-back-<moment>.sqlite3`, the last three of
  them, so going back can be taken back in the same way.
- SQLite replaces the content in one step. Other programs with the file open go on with the
  new content, and a power cut leaves either the old one or the new one.

The sources of mail that Letter keeps for a case are not taken from the older copy: those of
the state before stay, because a server may no longer have that mail.

Nothing goes to a server by that. Mail stays, and Letter reads it again to add what the copy
does not know. Accounts and settings are not in this file.
