-- What version 14 adds. Earlier ones read some mail with a wrong character set.

-- Mail that was here before. Its letters are looked at when there is time.
CREATE TABLE unproven_letters (
    message INTEGER PRIMARY KEY REFERENCES messages (id) ON DELETE CASCADE
);
INSERT INTO unproven_letters SELECT id FROM messages;
