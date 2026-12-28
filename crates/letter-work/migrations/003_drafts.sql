-- Messages that are being written. They are nowhere else.
CREATE TABLE drafts(
    id INTEGER PRIMARY KEY,
    changed INTEGER NOT NULL,
    content TEXT NOT NULL
);
