CREATE TABLE customers (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL CHECK(length(trim(name)) > 0),
    address TEXT NOT NULL,
    tax_id TEXT NOT NULL,
    email TEXT NOT NULL,
    phone TEXT NOT NULL
) STRICT;

CREATE TABLE catalog_items (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL CHECK(length(trim(name)) > 0),
    kind TEXT NOT NULL CHECK(kind IN ('product','service')),
    unit TEXT NOT NULL CHECK(length(trim(unit)) > 0),
    price_grosz INTEGER NOT NULL CHECK(price_grosz >= 0),
    tax_label TEXT NOT NULL CHECK(length(trim(tax_label)) > 0)
) STRICT;
