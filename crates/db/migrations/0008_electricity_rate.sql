-- The default electricity rate (whole pesos per kWh) a new bill starts from, set by the admin. One row (id 1),
-- seeded with the rate the admin app had built in.
CREATE TABLE billing_setting (
    id               INTEGER PRIMARY KEY CHECK (id = 1),
    electricity_rate INTEGER NOT NULL CHECK (electricity_rate >= 0),
    updated_at       TEXT    NOT NULL DEFAULT CURRENT_TIMESTAMP
);
INSERT INTO billing_setting (id, electricity_rate) VALUES (1, 17);

-- The rate a bill was billed at (whole pesos per kWh; `electric_charges` = consumption × rate). NULL = not known:
-- older bills get it only where their charges divide exactly by their reading's consumption.
ALTER TABLE bill ADD COLUMN electricity_rate INTEGER;
UPDATE bill
SET electricity_rate = (
    SELECT bill.electric_charges / r.consumption
    FROM electricity_reading r
    WHERE r.id = bill.reading_id
      AND r.consumption > 0
      AND bill.electric_charges > 0
      AND bill.electric_charges % r.consumption = 0
);
