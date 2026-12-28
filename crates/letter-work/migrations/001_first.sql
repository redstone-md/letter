-- Moments are milliseconds since 1970 in UTC, enumerations are words, and
-- structured values of the rules are JSON. A migration that has shipped is
-- never edited; a change is a new file.

-- `written_by` is read by programs that are older than the layout, so this
-- table may never change.
CREATE TABLE meta(name TEXT PRIMARY KEY, value TEXT NOT NULL) WITHOUT ROWID;

-- Numbers are never used twice, because alerts and decisions name a case after
-- it is gone.
CREATE TABLE cases(
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  party TEXT NOT NULL, who TEXT NOT NULL,
  title TEXT NOT NULL, is_renamed INTEGER NOT NULL DEFAULT 0,
  account TEXT NOT NULL,
  due TEXT, due_from INTEGER,                   -- due_from: the date of the message that said it
  has_countdown INTEGER NOT NULL,
  consequence TEXT, consequence_from INTEGER,
  answer_way TEXT NOT NULL,
  case_number TEXT COLLATE NOCASE,
  invitation TEXT,
  reasons TEXT NOT NULL,
  state TEXT NOT NULL, state_since INTEGER NOT NULL,
  opened_at INTEGER NOT NULL,
  closed_at INTEGER, closed_by TEXT,
  is_said_closed INTEGER NOT NULL DEFAULT 0);
CREATE INDEX cases_state ON cases(state, closed_at);
CREATE INDEX cases_number ON cases(case_number) WHERE case_number IS NOT NULL;
CREATE INDEX cases_invitation ON cases(invitation) WHERE invitation IS NOT NULL;

-- A message belongs to one case at most.
CREATE TABLE case_messages(
  message TEXT PRIMARY KEY,
  case_id INTEGER NOT NULL REFERENCES cases(id) ON DELETE CASCADE,
  at INTEGER NOT NULL, is_opener INTEGER NOT NULL) WITHOUT ROWID;
CREATE INDEX case_messages_case ON case_messages(case_id, at);

CREATE TABLE case_objects(
  id INTEGER PRIMARY KEY,
  case_id INTEGER NOT NULL REFERENCES cases(id) ON DELETE CASCADE,
  kind TEXT NOT NULL, value TEXT NOT NULL COLLATE NOCASE,
  UNIQUE(case_id, kind, value));

CREATE TABLE decisions(
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  at INTEGER NOT NULL, by TEXT NOT NULL, act TEXT NOT NULL,
  target TEXT NOT NULL, undone_at INTEGER);
CREATE INDEX decisions_target ON decisions(target, id);
CREATE TRIGGER decisions_stay BEFORE DELETE ON decisions
  BEGIN SELECT RAISE(ABORT, 'decisions are never deleted'); END;
CREATE TABLE decision_texts(
  text TEXT NOT NULL, decision INTEGER NOT NULL REFERENCES decisions(id),
  PRIMARY KEY(text, decision)) WITHOUT ROWID;

CREATE TABLE organisations(
  id TEXT PRIMARY KEY, name TEXT NOT NULL,
  is_important INTEGER NOT NULL DEFAULT 0, may_wake INTEGER NOT NULL DEFAULT 0,
  sends_infrastructure INTEGER NOT NULL DEFAULT 0,
  panel TEXT, answer_way TEXT NOT NULL) WITHOUT ROWID;
CREATE TABLE organisation_domains(
  domain TEXT PRIMARY KEY,
  organisation TEXT NOT NULL REFERENCES organisations(id) ON DELETE CASCADE) WITHOUT ROWID;
CREATE INDEX organisation_domains_of ON organisation_domains(organisation);

CREATE TABLE objects(
  id INTEGER PRIMARY KEY,
  kind TEXT NOT NULL, value TEXT NOT NULL COLLATE NOCASE, UNIQUE(kind, value));

-- Parties and addresses by number: "o:host.example" or "p:user@example.net".
CREATE TABLE names(id INTEGER PRIMARY KEY, name TEXT NOT NULL UNIQUE);

-- One line for each message that was read. `origin` is the party the rules
-- computed, `party` the one it belongs to after domains were joined. Mail of
-- the user has neither; it only stands in `written`.
CREATE TABLE observations(
  id INTEGER PRIMARY KEY,
  message TEXT NOT NULL UNIQUE,
  at INTEGER NOT NULL,
  origin INTEGER REFERENCES names(id),
  party INTEGER REFERENCES names(id),
  address INTEGER REFERENCES names(id),
  is_proven INTEGER NOT NULL,
  hop TEXT,                                     -- the /24 or /48 network
  is_infrastructure INTEGER NOT NULL,
  names_mine INTEGER NOT NULL);                 -- a server, address or domain of the user
CREATE INDEX observations_party ON observations(party, is_proven, at, hop);
CREATE INDEX observations_hop ON observations(party, hop, at);
CREATE INDEX observations_address ON observations(address, is_proven, at, hop);
CREATE INDEX observations_address_hop ON observations(address, hop, at);
CREATE INDEX observations_infrastructure ON observations(party, at, names_mine)
  WHERE is_infrastructure = 1;

-- Mails of a party (role 0) and an address (role 1), counted for spans of
-- 2^28 milliseconds, about three days. A sender with 100,000 mails is asked
-- about at every one of them, and only the last span is counted row by row.
-- Observations are never deleted.
CREATE TABLE mail_counts(
  role INTEGER NOT NULL, name INTEGER NOT NULL, span INTEGER NOT NULL,
  is_proven INTEGER NOT NULL, hop TEXT NOT NULL,          -- '' when unknown
  count INTEGER NOT NULL,
  PRIMARY KEY(role, name, span, is_proven, hop)) WITHOUT ROWID;
CREATE TRIGGER observations_count AFTER INSERT ON observations WHEN NEW.party IS NOT NULL
BEGIN
  INSERT INTO mail_counts VALUES
    (0, NEW.party, NEW.at >> 28, NEW.is_proven, COALESCE(NEW.hop, ''), 1),
    (1, NEW.address, NEW.at >> 28, NEW.is_proven, COALESCE(NEW.hop, ''), 1)
    ON CONFLICT DO UPDATE SET count = count + 1;
END;
CREATE TRIGGER observations_recount AFTER UPDATE OF at, party, address, is_proven, hop
  ON observations
  WHEN (OLD.at, OLD.party, OLD.address, OLD.is_proven, OLD.hop)
    IS NOT (NEW.at, NEW.party, NEW.address, NEW.is_proven, NEW.hop)
BEGIN
  UPDATE mail_counts SET count = count - 1
    WHERE (role, name, span, is_proven, hop) IN (VALUES
      (0, OLD.party, OLD.at >> 28, OLD.is_proven, COALESCE(OLD.hop, '')),
      (1, OLD.address, OLD.at >> 28, OLD.is_proven, COALESCE(OLD.hop, '')));
  INSERT INTO mail_counts
    SELECT * FROM (VALUES
      (0, NEW.party, NEW.at >> 28, NEW.is_proven, COALESCE(NEW.hop, ''), 1),
      (1, NEW.address, NEW.at >> 28, NEW.is_proven, COALESCE(NEW.hop, ''), 1))
    WHERE NEW.party IS NOT NULL
    ON CONFLICT DO UPDATE SET count = count + 1;
END;

CREATE TABLE texts(
  id INTEGER PRIMARY KEY, key TEXT NOT NULL UNIQUE,
  origin INTEGER NOT NULL REFERENCES names(id),
  party INTEGER NOT NULL REFERENCES names(id),
  print TEXT NOT NULL,
  sentences BLOB NOT NULL);                     -- 8 bytes each, little endian
CREATE INDEX texts_party ON texts(party);
CREATE TABLE observed_texts(
  text INTEGER NOT NULL REFERENCES texts(id), at INTEGER NOT NULL,
  observation INTEGER NOT NULL REFERENCES observations(id),
  is_complete INTEGER NOT NULL,
  PRIMARY KEY(text, at, observation)) WITHOUT ROWID;
CREATE INDEX observed_texts_of ON observed_texts(observation);

-- To whom the user wrote: the address and every domain above it.
CREATE TABLE written(
  recipient INTEGER NOT NULL REFERENCES names(id), at INTEGER NOT NULL,
  observation INTEGER NOT NULL REFERENCES observations(id),
  PRIMARY KEY(recipient, at, observation)) WITHOUT ROWID;
CREATE INDEX written_of ON written(observation);

CREATE TABLE read_back(account TEXT PRIMARY KEY, date INTEGER NOT NULL) WITHOUT ROWID;

CREATE TABLE returns(
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  item TEXT NOT NULL,                           -- "case:<id>" or "mail:<key>"
  due INTEGER NOT NULL, time_zone TEXT NOT NULL,
  until_answer INTEGER NOT NULL, note TEXT NOT NULL,
  put_away_at INTEGER NOT NULL, returned_at INTEGER);
CREATE UNIQUE INDEX returns_waiting ON returns(item) WHERE returned_at IS NULL;

CREATE TABLE alerts(
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  mark TEXT NOT NULL UNIQUE,
  sort TEXT NOT NULL, cause TEXT NOT NULL, message TEXT NOT NULL,
  case_id INTEGER, party TEXT NOT NULL, text TEXT, is_unconfirmed INTEGER NOT NULL,
  is_from_stranger INTEGER NOT NULL,
  state TEXT NOT NULL, requested_at INTEGER NOT NULL,
  posted_at INTEGER, repeated_at INTEGER);
CREATE INDEX alerts_state ON alerts(state, requested_at);
CREATE INDEX alerts_case ON alerts(case_id) WHERE case_id IS NOT NULL;
CREATE TABLE alert_messages(
  alert INTEGER NOT NULL REFERENCES alerts(id) ON DELETE CASCADE, message TEXT NOT NULL,
  PRIMARY KEY(alert, message)) WITHOUT ROWID;

-- The source comes last, so that the other columns are read without it.
CREATE TABLE kept(
  id INTEGER PRIMARY KEY, message TEXT NOT NULL UNIQUE,
  size INTEGER NOT NULL, is_complete INTEGER NOT NULL,
  server_deletes_at INTEGER, release_at INTEGER,
  source BLOB NOT NULL);                        -- zlib
CREATE INDEX kept_release ON kept(release_at) WHERE release_at IS NOT NULL;
CREATE INDEX kept_vanishing ON kept(server_deletes_at) WHERE server_deletes_at IS NOT NULL;

CREATE TABLE health(
  account TEXT NOT NULL, folder TEXT NOT NULL, role TEXT NOT NULL,
  last_ok INTEGER, failing_since INTEGER,
  failure TEXT, failure_detail TEXT, next_try INTEGER,
  PRIMARY KEY(account, folder)) WITHOUT ROWID;
CREATE TABLE traffic(
  account TEXT NOT NULL, day TEXT NOT NULL, bytes INTEGER NOT NULL,
  PRIMARY KEY(account, day)) WITHOUT ROWID;
CREATE TABLE run_log(id INTEGER PRIMARY KEY, started INTEGER NOT NULL, last_alive INTEGER NOT NULL);
