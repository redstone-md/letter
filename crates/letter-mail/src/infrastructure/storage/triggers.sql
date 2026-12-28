-- Totals, chats and the copy that stands for a message follow every change,
-- whoever makes it. In places, mail counts once: outgoing mail and copies in
-- drafts (2) and trash (5) are left out. Chats leave out spam (4) as well.

CREATE TRIGGER messages_inserted AFTER INSERT ON messages BEGIN
    UPDATE folders SET
        unread = unread + (new.seen = 0),
        synced = synced + (new.uid IS NOT NULL),
        without_text = without_text + (new.uid IS NOT NULL AND new.stage = 0)
    WHERE id = new.folder;
    UPDATE chats SET
        last = MAX(COALESCE(last, new.id), new.id),
        unread = unread + (new.seen = 0 AND new.outgoing = 0)
    WHERE id = new.chat AND new.role NOT IN (2, 4, 5);
    UPDATE messages SET shown = 1
    WHERE id = new.id AND new.outgoing = 0 AND new.role NOT IN (2, 5) AND NOT EXISTS (
        SELECT 1 FROM messages o
        WHERE o.account = new.account AND o.stamp = new.stamp AND o.shown = 1);
END;

-- The facts belong to the message, not to the copy that happened to hold them.
CREATE TRIGGER messages_facts_kept BEFORE DELETE ON messages BEGIN
    UPDATE OR IGNORE facts SET message = (
        SELECT MIN(o.id) FROM messages o
        WHERE o.account = old.account AND o.stamp = old.stamp AND o.id <> old.id)
    WHERE message = old.id AND EXISTS (
        SELECT 1 FROM messages o
        WHERE o.account = old.account AND o.stamp = old.stamp AND o.id <> old.id);
END;

CREATE TRIGGER messages_deleted AFTER DELETE ON messages BEGIN
    DELETE FROM search_headers WHERE rowid = old.id;
    DELETE FROM search_texts WHERE rowid = old.id;
    UPDATE folders SET
        unread = unread - (old.seen = 0),
        synced = synced - (old.uid IS NOT NULL),
        without_text = without_text - (old.uid IS NOT NULL AND old.stage = 0)
    WHERE id = old.folder;
    UPDATE chats SET
        last = (SELECT MAX(o.id) FROM messages o
                WHERE o.chat = old.chat AND o.role NOT IN (2, 4, 5)),
        unread = unread - (old.seen = 0 AND old.outgoing = 0)
    WHERE id = old.chat AND old.role NOT IN (2, 4, 5);
    UPDATE place_counts SET total = total - 1, unread = unread - (old.seen = 0)
    WHERE old.shown AND account = old.account AND place = old.place;
    UPDATE messages SET shown = 1
    WHERE old.shown AND id = (
        SELECT MIN(o.id) FROM messages o
        WHERE o.account = old.account AND o.stamp = old.stamp
          AND o.outgoing = 0 AND o.role NOT IN (2, 5));
END;

CREATE TRIGGER messages_folder_counted AFTER UPDATE OF folder, uid, stage, seen ON messages
-- Whoever withdraws all numbers of a folder counts it anew at once.
WHEN new.is_renumbered <= old.is_renumbered
    AND (old.folder <> new.folder OR old.uid IS NOT new.uid
        OR old.stage <> new.stage OR old.seen <> new.seen)
BEGIN
    UPDATE folders SET
        unread = unread - (old.seen = 0),
        synced = synced - (old.uid IS NOT NULL),
        without_text = without_text - (old.uid IS NOT NULL AND old.stage = 0)
    WHERE id = old.folder;
    UPDATE folders SET
        unread = unread + (new.seen = 0),
        synced = synced + (new.uid IS NOT NULL),
        without_text = without_text + (new.uid IS NOT NULL AND new.stage = 0)
    WHERE id = new.folder;
END;

CREATE TRIGGER messages_chat_followed AFTER UPDATE OF role, seen, outgoing ON messages
WHEN old.role <> new.role OR old.seen <> new.seen OR old.outgoing <> new.outgoing
BEGIN
    UPDATE chats SET
        last = CASE WHEN old.role = new.role THEN last ELSE (
            SELECT MAX(o.id) FROM messages o
            WHERE o.chat = new.chat AND o.role NOT IN (2, 4, 5)) END,
        unread = unread
            - (old.role NOT IN (2, 4, 5) AND old.seen = 0 AND old.outgoing = 0)
            + (new.role NOT IN (2, 4, 5) AND new.seen = 0 AND new.outgoing = 0)
    WHERE id = new.chat;
END;

-- Starts from nobody, then lets the oldest remaining copy stand for each of
-- the two messages.
CREATE TRIGGER messages_copy_chosen AFTER UPDATE OF role, stamp, outgoing ON messages
WHEN old.role <> new.role OR old.stamp <> new.stamp OR old.outgoing <> new.outgoing
BEGIN
    UPDATE messages SET shown = 0 WHERE id = new.id AND shown = 1;
    UPDATE messages SET shown = 1
    WHERE id IN (
        SELECT MIN(o.id) FROM messages o
        WHERE o.account = new.account AND o.stamp IN (old.stamp, new.stamp)
          AND o.outgoing = 0 AND o.role NOT IN (2, 5)
        GROUP BY o.stamp HAVING MAX(o.shown) = 0);
END;

CREATE TRIGGER messages_place_counted AFTER UPDATE OF shown, place, seen ON messages
WHEN (old.shown OR new.shown)
    AND (old.shown <> new.shown OR old.place <> new.place OR old.seen <> new.seen)
BEGIN
    UPDATE place_counts SET total = total - 1, unread = unread - (old.seen = 0)
    WHERE old.shown AND account = old.account AND place = old.place;
    INSERT INTO place_counts (account, place, total, unread)
    SELECT new.account, new.place, 1, new.seen = 0 WHERE new.shown
    ON CONFLICT DO UPDATE SET total = total + 1, unread = unread + excluded.unread;
END;
