# Payment-engine sample data

`sample_transactions.csv` is a deterministic sample dataset containing 1,241 data rows.
It includes all five supported operations and exercises:

- normal deposits and withdrawals;
- deposit and withdrawal dispute, resolve, re-dispute, and chargeback lifecycles;
- ignored attempts to dispute failed payments;
- duplicate transaction IDs;
- insufficient-funds withdrawals whose transaction IDs are still consumed;
- missing, textual, non-finite, negative, and zero amounts;
- unsupported and missing operation types;
- unknown transaction references and client/transaction mismatches;
- account creation by a valid payment following invalid rows for the same client;
- a blank line and unordered client and transaction IDs;
- repeated dispute/resolve operations; and
- deposits, withdrawals, and disputes after an account is locked.

Only successfully applied payments are disputeable. Failed payments remain in their normal state
when referenced by a dispute.

The invalid cases are structurally valid CSV. This is intentional: the program can process the
entire sample dataset and exercise business-rule error handling instead of stopping at the first CSV
deserialization failure.

Run it from the repository root with:

```console
cargo run -- examples/sample_transactions.csv > accounts.csv
```

Regenerate it deterministically with:

```console
cargo run --example generate_sample_data
```
