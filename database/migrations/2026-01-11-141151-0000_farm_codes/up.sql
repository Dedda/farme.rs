CREATE TABLE farm_codes (
    id VARCHAR(4) NOT NULL PRIMARY KEY,
    farm_id INTEGER UNIQUE,
    FOREIGN KEY (farm_id) REFERENCES farms(id) ON DELETE SET NULL 
);

WITH
    letters AS
        (SELECT chr(i) AS letter FROM generate_series(65,90) i)
INSERT INTO farm_codes (id)
    SELECT (l1.letter || l2.letter || l3.letter || l4.letter) AS id
    FROM       letters l1
    CROSS JOIN letters l2
    CROSS JOIN letters l3
    CROSS JOIN letters l4;

CREATE INDEX farm_ids_idx
    ON farm_codes(farm_id);

ALTER TABLE farms ADD COLUMN code VARCHAR(4) UNIQUE;
ALTER TABLE farms ADD FOREIGN KEY (code) REFERENCES farm_codes(id);

DO
$$
DECLARE
    current_code VARCHAR(4);
    current_id INTEGER;
BEGIN
    FOR current_id IN SELECT id FROM farms LOOP
        SELECT id INTO current_code FROM farm_codes WHERE farm_id IS NULL LIMIT 1;
        UPDATE farm_codes SET farm_id = current_id WHERE id = current_code;
        UPDATE farms SET code = current_code WHERE id = current_id;
    END LOOP;
END;
$$;

ALTER TABLE farms ALTER COLUMN code SET NOT NULL;
