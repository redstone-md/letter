-- One act on any number of messages of the servers. The numbers stay when the
-- steps are dropped.
CREATE TABLE jobs(
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  at INTEGER NOT NULL, origin TEXT NOT NULL,
  change TEXT NOT NULL,                         -- JSON
  reason TEXT NOT NULL,
  undo_of INTEGER REFERENCES jobs(id) ON DELETE SET NULL,
  is_urgent INTEGER NOT NULL, hold_until INTEGER,
  state TEXT NOT NULL,
  is_paused INTEGER NOT NULL DEFAULT 0,         -- by the user
  total INTEGER NOT NULL, done INTEGER NOT NULL DEFAULT 0,
  refused INTEGER NOT NULL DEFAULT 0, elsewhere INTEGER NOT NULL DEFAULT 0,
  ambiguous INTEGER NOT NULL DEFAULT 0,
  is_told INTEGER NOT NULL DEFAULT 0);          -- the user knows of its refusals
CREATE INDEX jobs_at ON jobs(at);
CREATE INDEX jobs_unfinished ON jobs(id) WHERE state IN ('waiting', 'running');
CREATE INDEX jobs_paused ON jobs(id) WHERE is_paused = 1;
CREATE INDEX jobs_untold ON jobs(id)
  WHERE is_told = 0 AND state = 'done'
    AND (refused + ambiguous > 0 OR undo_of IS NOT NULL AND elsewhere > 0);
-- A job is undone once, unless that was cancelled.
CREATE UNIQUE INDEX jobs_undo ON jobs(undo_of)
  WHERE undo_of IS NOT NULL AND state <> 'cancelled';

-- One command: an account, a folder, at most 500 messages.
CREATE TABLE steps(
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  job INTEGER NOT NULL REFERENCES jobs(id) ON DELETE CASCADE,
  account TEXT NOT NULL,
  folder TEXT NOT NULL, uid_validity INTEGER NOT NULL,
  action TEXT NOT NULL,                         -- JSON
  state TEXT NOT NULL, attempts INTEGER NOT NULL DEFAULT 0,
  is_urgent INTEGER NOT NULL,                   -- of the job, for the index
  not_before INTEGER NOT NULL,                  -- 0: at once
  went_out INTEGER NOT NULL DEFAULT 0,          -- a command may have changed something
  target_next INTEGER,                          -- UIDNEXT of the target before that
  uid_validity_after INTEGER, error TEXT);
CREATE INDEX steps_job ON steps(job, id);
CREATE INDEX steps_next ON steps(account, is_urgent DESC, id) WHERE state = 'waiting';
CREATE INDEX steps_sent ON steps(id) WHERE state = 'sent';

-- The state before, which is what undo restores.
CREATE TABLE step_items(
  step INTEGER NOT NULL REFERENCES steps(id) ON DELETE CASCADE,
  position INTEGER NOT NULL,
  message TEXT NOT NULL, uid INTEGER,
  was_seen INTEGER NOT NULL, was_flagged INTEGER NOT NULL,
  labels_before TEXT NOT NULL,                  -- JSON
  uid_after INTEGER, outcome TEXT NOT NULL,
  size INTEGER, arrived_at INTEGER,             -- of a message without a Message-ID
  PRIMARY KEY(step, position)) WITHOUT ROWID;
CREATE INDEX step_items_message ON step_items(message);

-- Texts the user decided about. Act, moment and undo stand in the decision.
CREATE TABLE approvals(
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  decision INTEGER NOT NULL REFERENCES decisions(id),
  party TEXT NOT NULL,                          -- as approved, before domains were joined
  label TEXT NOT NULL, subject_mask TEXT NOT NULL,
  content TEXT NOT NULL,                        -- JSON
  trial_until INTEGER);
CREATE INDEX approvals_party ON approvals(party, subject_mask);
CREATE INDEX approvals_decision ON approvals(decision);

-- What notices report. Incidents are computed from it, so that the order in
-- which mail is read does not matter.
CREATE TABLE state_notices(
  message TEXT PRIMARY KEY,
  party TEXT NOT NULL, topic TEXT NOT NULL, object TEXT NOT NULL,
  state TEXT NOT NULL, at INTEGER NOT NULL,
  who TEXT NOT NULL, title TEXT NOT NULL) WITHOUT ROWID;
CREATE INDEX state_notices_stream ON state_notices(party, topic, object, at, state);
CREATE INDEX state_notices_at ON state_notices(party, at);

CREATE TABLE incident_limits(
  party TEXT NOT NULL, topic TEXT NOT NULL, object TEXT NOT NULL,
  minutes INTEGER NOT NULL,
  PRIMARY KEY(party, topic, object)) WITHOUT ROWID;

-- Incidents the user was told of, by the notice that began each.
CREATE TABLE incidents(
  started_by TEXT PRIMARY KEY,
  case_id INTEGER NOT NULL,
  why TEXT NOT NULL,                            -- JSON
  told_at INTEGER NOT NULL) WITHOUT ROWID;
CREATE INDEX incidents_case ON incidents(case_id);
