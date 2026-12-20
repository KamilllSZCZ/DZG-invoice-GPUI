CREATE TABLE invoices (
 id INTEGER PRIMARY KEY AUTOINCREMENT,
 customer_id INTEGER REFERENCES customers(id) ON DELETE RESTRICT,
 customer TEXT NOT NULL,
 issue_date TEXT NOT NULL,
 currency TEXT NOT NULL,
 number TEXT UNIQUE,
 snapshot TEXT NOT NULL CHECK(json_valid(snapshot)),
 net_grosz INTEGER, vat_grosz INTEGER, gross_grosz INTEGER,
 CHECK ((number IS NULL AND net_grosz IS NULL AND vat_grosz IS NULL AND gross_grosz IS NULL)
 OR (number IS NOT NULL AND net_grosz IS NOT NULL AND vat_grosz IS NOT NULL AND gross_grosz IS NOT NULL
 AND net_grosz >= 0 AND vat_grosz >= 0 AND gross_grosz = net_grosz + vat_grosz))
) STRICT;
CREATE INDEX invoices_date ON invoices(issue_date DESC,id DESC);
CREATE TRIGGER invoice_no_update BEFORE UPDATE ON invoices WHEN OLD.number IS NOT NULL
BEGIN SELECT RAISE(ABORT, 'issued invoice is immutable'); END;
CREATE TRIGGER invoice_no_delete BEFORE DELETE ON invoices WHEN OLD.number IS NOT NULL
BEGIN SELECT RAISE(ABORT, 'issued invoice is immutable'); END;
