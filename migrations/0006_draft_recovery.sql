-- One editor per profile. Incomplete drafts never reserve invoice numbers.
CREATE TABLE draft_recovery (
    slot INTEGER PRIMARY KEY CHECK (slot = 1),
    source_id INTEGER REFERENCES invoices(id) ON DELETE CASCADE,
    snapshot TEXT NOT NULL CHECK (json_valid(snapshot))
) STRICT;

-- Preserve continuity when returning to an earlier month or year.
CREATE TABLE period_counters (
    document_type TEXT NOT NULL,
    period_key TEXT NOT NULL,
    next_counter INTEGER NOT NULL CHECK (next_counter > 0),
    PRIMARY KEY (document_type, period_key)
) STRICT;

INSERT INTO period_counters (document_type,period_key,next_counter)
SELECT document_type,counter_period,next_counter FROM numbering_series
WHERE counter_period IS NOT NULL;
