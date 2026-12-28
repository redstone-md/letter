CREATE TABLE folders (
    id           INTEGER PRIMARY KEY,
    account      TEXT NOT NULL,
    remote_name  TEXT NOT NULL,
    display_name TEXT NOT NULL,
    role         TEXT NOT NULL,
    uid_validity INTEGER NOT NULL DEFAULT 0,
    -- What the server said last. modseq follows only after every change below
    -- it is stored.
    uid_next      INTEGER NOT NULL DEFAULT 0,
    modseq        INTEGER NOT NULL DEFAULT 0,
    remote_total  INTEGER NOT NULL DEFAULT 0,
    remote_unseen INTEGER NOT NULL DEFAULT 0,
    compared_at   INTEGER,
    UNIQUE (account, remote_name)
);

CREATE TABLE messages (
    id          INTEGER PRIMARY KEY,
    account     TEXT NOT NULL,
    folder      INTEGER NOT NULL REFERENCES folders (id) ON DELETE CASCADE,
    uid         INTEGER,
    -- The text form of MessageKey. Copies in other folders share it.
    stable_key  TEXT NOT NULL,
    gmail_id    INTEGER,
    rfc_id      TEXT NOT NULL,
    refs        TEXT NOT NULL,
    thread_key  TEXT NOT NULL,
    chat_key    TEXT NOT NULL,
    chat_title  TEXT NOT NULL,
    from_name   TEXT NOT NULL,
    from_email  TEXT NOT NULL,
    recipients  TEXT NOT NULL,
    subject     TEXT NOT NULL,
    preview     TEXT NOT NULL,
    body        TEXT NOT NULL,
    attachments TEXT NOT NULL,
    sent_at     INTEGER NOT NULL,
    seen        INTEGER NOT NULL,
    flagged     INTEGER NOT NULL,
    outgoing    INTEGER NOT NULL,
    arrived_at        INTEGER,
    arrival_source    INTEGER NOT NULL,
    arrival_uncertain INTEGER NOT NULL,
    -- 0 headers, 1 excerpt, 2 cut, 3 complete
    stage        INTEGER NOT NULL,
    -- A new message stands in Unclear (1) and waits (0) for its analysis.
    place        INTEGER NOT NULL DEFAULT 1,
    analysis     INTEGER NOT NULL DEFAULT 0,
    rule_version INTEGER NOT NULL DEFAULT 0,
    UNIQUE (folder, uid)
);

-- Kept apart from messages, so lists never read it. Compressed with zlib.
CREATE TABLE message_html (
    message INTEGER PRIMARY KEY REFERENCES messages (id) ON DELETE CASCADE,
    markup  BLOB NOT NULL
);

CREATE TABLE inline_images (
    message    INTEGER NOT NULL REFERENCES messages (id) ON DELETE CASCADE,
    content_id TEXT NOT NULL,
    data       BLOB NOT NULL,
    PRIMARY KEY (message, content_id)
) WITHOUT ROWID;

-- MessageContent as JSON, compressed with zlib. Only the analysis reads it.
CREATE TABLE message_content (
    message INTEGER PRIMARY KEY REFERENCES messages (id) ON DELETE CASCADE,
    content BLOB NOT NULL
);

-- What the analysis found, with the words it was read from.
CREATE TABLE facts (
    message  INTEGER NOT NULL REFERENCES messages (id) ON DELETE CASCADE,
    position INTEGER NOT NULL,
    kind     TEXT NOT NULL,
    value    TEXT NOT NULL,
    source   TEXT,
    PRIMARY KEY (message, position)
) WITHOUT ROWID;

-- Complete messages kept for their attachments, up to a total size.
CREATE TABLE sources (
    message INTEGER PRIMARY KEY REFERENCES messages (id) ON DELETE CASCADE,
    raw     BLOB NOT NULL,
    used_at INTEGER NOT NULL
);

CREATE INDEX messages_by_folder ON messages (folder, sent_at DESC);
CREATE INDEX messages_unread ON messages (folder) WHERE seen = 0;
CREATE INDEX messages_by_chat ON messages (account, chat_key, sent_at);
CREATE INDEX messages_by_thread ON messages (account, thread_key);
CREATE INDEX messages_by_key ON messages (stable_key);
CREATE INDEX messages_by_place ON messages (place, sent_at DESC) WHERE outgoing = 0;
CREATE INDEX messages_waiting ON messages (id) WHERE analysis = 0;
CREATE INDEX messages_by_rfc_id ON messages (account, rfc_id);

CREATE VIRTUAL TABLE messages_text USING fts5 (
    subject, from_name, from_email, recipients, body,
    content = 'messages', content_rowid = 'id',
    tokenize = 'unicode61 remove_diacritics 2'
);

CREATE TRIGGER messages_text_insert AFTER INSERT ON messages BEGIN
    INSERT INTO messages_text (rowid, subject, from_name, from_email, recipients, body)
    VALUES (new.id, new.subject, new.from_name, new.from_email, new.recipients, new.body);
END;

CREATE TRIGGER messages_text_delete AFTER DELETE ON messages BEGIN
    INSERT INTO messages_text (messages_text, rowid, subject, from_name, from_email, recipients, body)
    VALUES ('delete', old.id, old.subject, old.from_name, old.from_email, old.recipients, old.body);
END;

CREATE TRIGGER messages_text_update AFTER UPDATE OF body ON messages BEGIN
    INSERT INTO messages_text (messages_text, rowid, subject, from_name, from_email, recipients, body)
    VALUES ('delete', old.id, old.subject, old.from_name, old.from_email, old.recipients, old.body);
    INSERT INTO messages_text (rowid, subject, from_name, from_email, recipients, body)
    VALUES (new.id, new.subject, new.from_name, new.from_email, new.recipients, new.body);
END;
