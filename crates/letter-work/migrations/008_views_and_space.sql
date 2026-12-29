-- Searches that the user kept; `query` as `SearchQuery::to_stored` writes it.
CREATE TABLE views(
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  position INTEGER NOT NULL,
  name TEXT NOT NULL,
  query TEXT NOT NULL);

-- How full a mailbox is; NULL where the server names no limit.
CREATE TABLE mailbox_space(
  account TEXT PRIMARY KEY, measured_at INTEGER NOT NULL,
  bytes INTEGER, byte_limit INTEGER,
  messages INTEGER, message_limit INTEGER) WITHOUT ROWID;
