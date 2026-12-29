-- What the first composer kept. `WorkStore::early_drafts` brings it into the table below.
ALTER TABLE drafts RENAME TO early_drafts;

CREATE TABLE drafts(
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  account TEXT NOT NULL,
  answers TEXT,                                 -- the message it answers or forwards
  changed_at INTEGER NOT NULL,                  -- grows with every change
  uploaded_at INTEGER,                          -- changed_at of the last upload to this account
  discarded_at INTEGER,                         -- kept for undo, and until its copies are removed
  sender TEXT,                                  -- addresses are JSON
  to_whom TEXT NOT NULL, cc TEXT NOT NULL, bcc TEXT NOT NULL,
  subject TEXT NOT NULL, body TEXT NOT NULL, html TEXT, signature TEXT,
  original_kind TEXT,                           -- quoted, forwarded, attached
  original_intro TEXT, original_text TEXT, original_html TEXT, original_name TEXT,
  in_reply_to TEXT, reference_ids TEXT NOT NULL);
CREATE INDEX drafts_changed ON drafts(changed_at) WHERE discarded_at IS NULL;
CREATE INDEX drafts_answers ON drafts(answers) WHERE answers IS NOT NULL;

-- Apart from the text, which is saved every few seconds.
CREATE TABLE draft_files(
  id INTEGER PRIMARY KEY,
  draft INTEGER NOT NULL REFERENCES drafts(id) ON DELETE CASCADE,
  position INTEGER NOT NULL, role TEXT NOT NULL, name TEXT NOT NULL,
  data BLOB NOT NULL,
  UNIQUE(draft, position));

-- Versions on the server. Without a number, the upload was not confirmed.
CREATE TABLE draft_copies(
  account TEXT NOT NULL,                        -- the draft may be in another one by now
  rfc_id TEXT NOT NULL,
  draft INTEGER NOT NULL REFERENCES drafts(id) ON DELETE CASCADE,
  folder TEXT NOT NULL, uid_validity INTEGER, uid INTEGER,
  changed_at INTEGER NOT NULL,
  digest TEXT NOT NULL,                         -- tells it from versions of other programs
  PRIMARY KEY(account, rfc_id)) WITHOUT ROWID;
CREATE INDEX draft_copies_of ON draft_copies(draft, changed_at);

-- The source comes last, so that the other columns are read without it.
CREATE TABLE outbox(
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  account TEXT NOT NULL,
  rfc_id TEXT NOT NULL UNIQUE,
  subject TEXT NOT NULL, sender TEXT NOT NULL,
  recipients TEXT NOT NULL, blind_copies TEXT NOT NULL,     -- JSON
  draft INTEGER REFERENCES drafts(id) ON DELETE SET NULL,
  follow_up TEXT,
  answers_case INTEGER,                         -- the case that its copy must not end
  state TEXT NOT NULL, send_after INTEGER NOT NULL,
  added_at INTEGER NOT NULL, ended_at INTEGER,
  attempts INTEGER NOT NULL DEFAULT 0, result TEXT,         -- JSON
  went_out INTEGER NOT NULL DEFAULT 0,          -- this attempt spoke to the server
  filing TEXT NOT NULL,
  raw BLOB);                                    -- NULL once sent and filed
-- A draft goes out once.
CREATE UNIQUE INDEX outbox_draft ON outbox(draft) WHERE draft IS NOT NULL;
CREATE INDEX outbox_state ON outbox(state, send_after);
CREATE INDEX outbox_case ON outbox(answers_case) WHERE answers_case IS NOT NULL;
CREATE INDEX outbox_unfiled ON outbox(id) WHERE state = 'sent' AND filing = 'waiting';

-- A merge only fills merged_into, so that undoing it finds everything in place.
-- It is found again by the two people it was asked for.
CREATE TABLE people(
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  name TEXT,                                    -- given by the user, else NULL; '': as in the mail
  merged_into INTEGER REFERENCES people(id),
  asked_into INTEGER, asked_other INTEGER);
CREATE INDEX people_merged ON people(merged_into) WHERE merged_into IS NOT NULL;
CREATE TABLE person_addresses(
  email TEXT PRIMARY KEY,                       -- lowercase
  person INTEGER NOT NULL REFERENCES people(id),
  name TEXT NOT NULL, name_from INTEGER,        -- name_from: the date of the mail that had it
  is_own_name INTEGER NOT NULL DEFAULT 0,       -- from mail of this address, not from the user's
  search TEXT NOT NULL,                         -- name and address as `people/search.rs` writes them
  heard_at INTEGER, forgotten_at INTEGER) WITHOUT ROWID;
CREATE INDEX person_addresses_of ON person_addresses(person);
CREATE TABLE address_uses(
  email TEXT NOT NULL REFERENCES person_addresses(email) ON DELETE CASCADE,
  account TEXT NOT NULL, written_at INTEGER NOT NULL,
  PRIMARY KEY(email, account)) WITHOUT ROWID;

-- What connected programs read, one line for a program and a day.
CREATE TABLE access_log(
  program TEXT NOT NULL, day TEXT NOT NULL,
  searches INTEGER NOT NULL, mails INTEGER NOT NULL,
  accounts TEXT NOT NULL,                       -- JSON
  PRIMARY KEY(day, program)) WITHOUT ROWID;
