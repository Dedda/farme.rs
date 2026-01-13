-- This file should undo anything in `up.sql`
ALTER TABLE users
    ALTER COLUMN farmowner
        DROP DEFAULT;
ALTER TABLE users
    ALTER COLUMN farmowner
        TYPE INTEGER
        USING (
        CASE
            WHEN farmowner = 'YES' THEN 1
            ELSE 0
            END
        );
ALTER TABLE users
    ALTER COLUMN farmowner
        SET DEFAULT 0;

DROP TYPE farm_admin_status;