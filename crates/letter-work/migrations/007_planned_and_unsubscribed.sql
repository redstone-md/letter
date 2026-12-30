-- A letter that goes out at a chosen moment, and the zone it was chosen in. NULL
-- for all others, whose send_after is the end of the undo time or a new attempt.
ALTER TABLE outbox ADD COLUMN planned_at INTEGER;
ALTER TABLE outbox ADD COLUMN planned_zone TEXT;

-- Newsletters the user does not want any more, one row for each.
CREATE TABLE unsubscribed(
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  account TEXT NOT NULL,
  newsletter TEXT NOT NULL,                     -- list:... or from:..., lowercase
  sender TEXT NOT NULL,                         -- the address, lowercase
  message TEXT NOT NULL,                        -- the mail whose button was pressed
  marks TEXT NOT NULL,                          -- JSON, its headers for that
  state TEXT NOT NULL, send_after INTEGER NOT NULL,
  added_at INTEGER NOT NULL, ended_at INTEGER,
  attempts INTEGER NOT NULL DEFAULT 0, result TEXT,         -- JSON
  wrote_again_at INTEGER,
  UNIQUE(account, newsletter));
