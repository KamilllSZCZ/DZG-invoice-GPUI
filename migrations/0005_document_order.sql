-- Older documents have no edit history. Break ties with the original row ID.
ALTER TABLE invoices ADD COLUMN revision INTEGER NOT NULL DEFAULT 0;
CREATE INDEX invoices_revision ON invoices(revision DESC, id DESC);
CREATE INDEX invoices_customer ON invoices(customer_id);
