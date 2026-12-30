-- A copy of the servers that can be read again at any time. What exists
-- nowhere else is in work.db.

CREATE TABLE accounts (
    id      INTEGER PRIMARY KEY,
    address TEXT NOT NULL UNIQUE
);

CREATE TABLE folders (
    id           INTEGER PRIMARY KEY,
    account      INTEGER NOT NULL REFERENCES accounts (id),
    remote_name  TEXT NOT NULL,
    display_name TEXT NOT NULL,
    -- 0 inbox, 1 sent, 2 drafts, 3 archive, 4 spam, 5 trash, 6 other
    role         INTEGER NOT NULL,
    uid_validity INTEGER NOT NULL DEFAULT 0,
    -- What the server said last. modseq follows only after every change below
    -- it is stored.
    uid_next      INTEGER NOT NULL DEFAULT 0,
    modseq        INTEGER NOT NULL DEFAULT 0,
    remote_total  INTEGER NOT NULL DEFAULT 0,
    remote_unseen INTEGER NOT NULL DEFAULT 0,
    compared_at   INTEGER,
    -- Kept by the triggers. The last two count messages with a UID only.
    unread       INTEGER NOT NULL DEFAULT 0,
    synced       INTEGER NOT NULL DEFAULT 0,
    without_text INTEGER NOT NULL DEFAULT 0,
    UNIQUE (account, remote_name)
);

-- One row for each signature, so a changed name never rewrites older mail.
CREATE TABLE senders (
    id    INTEGER PRIMARY KEY,
    email TEXT NOT NULL,
    name  TEXT NOT NULL,
    UNIQUE (email, name)
);

-- last and unread are kept by the triggers; last is NULL while every message
-- of the chat is in spam, trash or drafts.
CREATE TABLE chats (
    id        INTEGER PRIMARY KEY,
    account   INTEGER NOT NULL REFERENCES accounts (id),
    key       TEXT NOT NULL,
    title     TEXT NOT NULL,
    titled_by INTEGER NOT NULL,
    last      INTEGER,
    unread    INTEGER NOT NULL DEFAULT 0,
    UNIQUE (account, key)
);

-- One row for each copy in a folder. Lists read nothing else, so it is narrow.
CREATE TABLE messages (
    -- Arrival in seconds << 20 | sequence: the order of ids is the order of lists.
    id          INTEGER PRIMARY KEY,
    account     INTEGER NOT NULL,
    folder      INTEGER NOT NULL REFERENCES folders (id) ON DELETE CASCADE,
    -- Of the folder, repeated for the partial indexes.
    role        INTEGER NOT NULL,
    uid         INTEGER,
    -- When the server lost a message that stays here, or when it was settled
    -- after that. NULL together with an empty uid means that the server's copy
    -- is still to be read. 0 for one that came back from its kept source: the
    -- server was not asked for it yet.
    lost_at     INTEGER,
    -- MessageKey without its account. Copies in other folders share it.
    stamp       TEXT NOT NULL,
    rfc_hash    INTEGER NOT NULL,
    thread      INTEGER NOT NULL,
    chat        INTEGER NOT NULL,
    sender      INTEGER NOT NULL,
    subject     TEXT NOT NULL,
    preview     TEXT NOT NULL,
    sent_at     INTEGER NOT NULL,
    arrived_at        INTEGER,
    arrival_source    INTEGER NOT NULL,
    arrival_uncertain INTEGER NOT NULL,
    seen        INTEGER NOT NULL,
    flagged     INTEGER NOT NULL,
    outgoing    INTEGER NOT NULL,
    has_files   INTEGER NOT NULL,
    -- 0 headers, 1 excerpt, 2 cut, 3 complete
    stage        INTEGER NOT NULL,
    -- A new message stands in Unclear (1) and waits (0) for its analysis.
    place        INTEGER NOT NULL DEFAULT 1,
    analysis     INTEGER NOT NULL DEFAULT 0,
    rule_version INTEGER NOT NULL DEFAULT 0,
    -- For searches: the type that the analysis found, NULL before it, and a bit
    -- for each mark (1 code, 2 amount, 4 sign-in).
    kind         INTEGER,
    marks        INTEGER NOT NULL DEFAULT 0,
    -- This copy stands for the message in places. Kept by the triggers.
    shown        INTEGER NOT NULL DEFAULT 0,
    -- It arrived while the folder was read, so it may raise an alert. That is
    -- done when announced is set as well, for all copies together.
    is_news      INTEGER NOT NULL DEFAULT 0,
    is_announced INTEGER NOT NULL DEFAULT 0,
    -- Stands for a message that the server lists and cannot deliver.
    is_stand_in  INTEGER NOT NULL DEFAULT 0,
    -- Its UID was withdrawn with the numbering of the folder. It goes, or
    -- stays without the server, as soon as somebody gets to it.
    is_renumbered INTEGER NOT NULL DEFAULT 0
);

-- The number of messages ever stored, for the lower bits of their ids.
CREATE TABLE sequence (last INTEGER NOT NULL);
INSERT INTO sequence VALUES (0);

CREATE UNIQUE INDEX messages_uid ON messages (folder, uid) WHERE uid IS NOT NULL;
CREATE INDEX messages_by_folder ON messages (folder, id);
CREATE INDEX messages_by_place ON messages (account, place, id) WHERE shown = 1;
CREATE INDEX messages_by_stamp ON messages (account, stamp);
CREATE INDEX messages_by_thread ON messages (thread);
CREATE INDEX messages_own_by_thread ON messages (thread, id, role) WHERE outgoing = 1;
CREATE INDEX messages_by_chat ON messages (chat, id) WHERE role NOT IN (2, 4, 5);
CREATE INDEX messages_waiting ON messages (id) WHERE analysis = 0;
CREATE INDEX messages_without_kind ON messages (account) WHERE analysis = 2 AND kind IS NULL;
CREATE INDEX messages_unannounced ON messages (id)
    WHERE is_news = 1 AND is_announced = 0;
CREATE INDEX messages_stand_ins ON messages (folder) WHERE is_stand_in = 1;
CREATE INDEX messages_renumbered ON messages (folder) WHERE is_renumbered = 1;
CREATE INDEX messages_without_uid ON messages (folder, rfc_hash) WHERE uid IS NULL;
CREATE INDEX messages_cut ON messages (account) WHERE stage IN (1, 2);
-- Every column that can limit a search or a list. It is a tenth of the table, so
-- all of it can be read between two keys.
CREATE INDEX messages_searched ON messages (id, account, shown, folder, role, place, kind, marks,
    seen, flagged, outgoing, thread, has_files, sender);
CREATE INDEX messages_without_text ON messages (folder, id)
    WHERE stage = 0 AND uid IS NOT NULL;
CREATE INDEX chats_by_date ON chats (account, last) WHERE last IS NOT NULL;

-- Every id a message ever named, so parents that arrive late still join.
CREATE TABLE thread_refs (
    account  INTEGER NOT NULL,
    rfc_hash INTEGER NOT NULL,
    thread   INTEGER NOT NULL,
    PRIMARY KEY (account, rfc_hash)
) WITHOUT ROWID;

-- What a message says; read when it is opened or analysed. Blobs are
-- compressed with zlib.
CREATE TABLE contents (
    message  INTEGER PRIMARY KEY REFERENCES messages (id) ON DELETE CASCADE,
    rfc_id   TEXT NOT NULL,
    -- MessageContent as JSON without the texts of the next two columns.
    envelope BLOB NOT NULL,
    plain    BLOB,
    html     BLOB,
    -- The text of the reader: 0 in body, 1 the same as plain, 2 as html.
    body_in  INTEGER NOT NULL,
    body     BLOB,
    -- What the check on this computer found out, as JSON. NULL when it never
    -- looked at this message.
    signatures TEXT
);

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

-- What the analysis found. The range names the words it was read from. A long
-- value is compressed: it is then a blob. Such rows are too wide for a table
-- WITHOUT ROWID, whose pages they would split.
CREATE TABLE facts (
    message     INTEGER NOT NULL REFERENCES messages (id) ON DELETE CASCADE,
    position    INTEGER NOT NULL,
    kind        TEXT NOT NULL,
    value       NOT NULL,
    -- 0 subject, 1 plain, 2 html
    part        INTEGER,
    range_start INTEGER,
    range_end   INTEGER,
    UNIQUE (message, position)
);

-- Complete messages kept for their attachments, up to a total size.
CREATE TABLE sources (
    message INTEGER PRIMARY KEY REFERENCES messages (id) ON DELETE CASCADE,
    raw     BLOB NOT NULL,
    used_at INTEGER NOT NULL
);

CREATE TABLE place_counts (
    account INTEGER NOT NULL,
    place   INTEGER NOT NULL,
    total   INTEGER NOT NULL,
    unread  INTEGER NOT NULL,
    PRIMARY KEY (account, place)
) WITHOUT ROWID;

-- Two indexes, because a prefix index over all texts would triple the size.
-- Their rows are written by the search: the texts are no columns of a table.
-- marks holds words that no text says: the account, and whether there are
-- files, pictures or an invitation.
CREATE VIRTUAL TABLE search_headers USING fts5 (
    marks, subject, sender, recipients, files,
    content = '', contentless_delete = 1, prefix = '2 3',
    tokenize = 'unicode61 remove_diacritics 2'
);
CREATE VIRTUAL TABLE search_texts USING fts5 (
    marks, subject, sender, recipients, files, body,
    content = '', contentless_delete = 1,
    tokenize = 'unicode61 remove_diacritics 2'
);

-- Every word that ever stood in a message, to find similar ones. Words of
-- deleted mail stay until an account is removed, so whoever suggests one asks
-- the index whether it still stands somewhere.
CREATE TABLE vocabulary (word TEXT PRIMARY KEY) WITHOUT ROWID;
-- The words that stand in a message now. It is slow to begin at a certain one.
CREATE VIRTUAL TABLE present_words USING fts5vocab (search_texts, row);
