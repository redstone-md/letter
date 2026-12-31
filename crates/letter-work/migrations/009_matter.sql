-- What the reminders of a case are about. NULL: they do not say, or an earlier
-- program opened the case and its mail was not judged again yet.
ALTER TABLE cases ADD COLUMN matter TEXT;
CREATE INDEX cases_by_matter ON cases(matter) WHERE matter IS NOT NULL;
