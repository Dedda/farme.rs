-- This file should undo anything in `up.sql`
ALTER TABLE users DROP COLUMN ext_id;
ALTER TABLE farms DROP COLUMN ext_id;
