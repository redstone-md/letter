-- What version 12 adds. A store of version 11 gets it beside its mail.

-- The text of attached documents. It is read later than the message, by a
-- process of its own, so it is no part of the contents.
CREATE TABLE documents (
    message  INTEGER NOT NULL REFERENCES messages (id) ON DELETE CASCADE,
    -- In the attachments of the message.
    position INTEGER NOT NULL,
    name     TEXT NOT NULL,
    -- 0 waits, 1 read, 2 partly, 3 without text, 4 protected, 5 broken,
    -- 6 stopped, 7 too large
    state    INTEGER NOT NULL DEFAULT 0,
    -- Compressed with zlib; NULL when there is none.
    text     BLOB,
    PRIMARY KEY (message, position)
) WITHOUT ROWID;
CREATE INDEX documents_waiting ON documents (message) WHERE state = 0;

-- The meetings that messages are about, to find every version of one.
CREATE TABLE meetings (
    message    INTEGER NOT NULL REFERENCES messages (id) ON DELETE CASCADE,
    -- In the notes of the message.
    position   INTEGER NOT NULL,
    uid        TEXT NOT NULL,
    -- One date of a series; NULL for all of it.
    occurrence TEXT,
    sequence   INTEGER NOT NULL,
    -- When this version was written; NULL when it does not say.
    stamp      INTEGER,
    -- 0 request, 1 reply, 2 cancel
    method     INTEGER NOT NULL,
    -- Lowercase.
    organiser  TEXT NOT NULL,
    sender     TEXT NOT NULL,
    PRIMARY KEY (message, position)
) WITHOUT ROWID;
CREATE INDEX meetings_by_uid ON meetings (uid);

-- Mail that was here before these tables. It is looked through when there is
-- time.
CREATE TABLE unlisted (
    message INTEGER PRIMARY KEY REFERENCES messages (id) ON DELETE CASCADE
);
INSERT INTO unlisted SELECT id FROM messages WHERE stage > 0;
