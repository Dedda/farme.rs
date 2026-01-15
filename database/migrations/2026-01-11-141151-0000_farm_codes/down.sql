-- This file should undo anything in `up.sql`
ALTER TABLE farms DROP COLUMN code;
DROP TABLE farm_codes;