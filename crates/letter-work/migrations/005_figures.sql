-- The numbers of a proven mail: 4 bytes for the words beside one, 8 for its
-- value, little endian. They show later which number is unlike the usual ones.
ALTER TABLE observations ADD COLUMN figures BLOB;
CREATE INDEX observations_figures ON observations(party, at) WHERE figures IS NOT NULL;
