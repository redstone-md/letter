-- What version 14 adds. Earlier ones read some mail with a wrong character set.

-- Mail that was here before. Its letters are looked at when there is time.
CREATE TABLE unproven_letters (
    message INTEGER PRIMARY KEY REFERENCES messages (id) ON DELETE CASCADE,
    -- Looked at, and wrong. What lists show is a guess until it is read again.
    is_wrong INTEGER NOT NULL DEFAULT 0
);
INSERT INTO unproven_letters (message) SELECT id FROM messages;
