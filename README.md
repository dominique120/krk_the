# Streaming Payment Engine

A small Rust command-line application that reads transactions from CSV, updates client account
balances, and writes the final account state as CSV. Input is processed one record at a time, so
the complete source file is never loaded into memory.

## Running the application

```console
cargo run -- transactions.csv > accounts.csv
```

The input file must be the first and only argument. Diagnostics are written to stderr, leaving
stdout as valid CSV that can be redirected safely.

Input columns:

```csv
type,client,tx,amount
deposit,1,1,10.0000
withdrawal,1,2,2.5000
dispute,1,2,
```

Output columns:

```csv
client,available,held,total,locked
1,5.0000,2.5000,7.5000,false
```

## Processing model

```mermaid
flowchart LR
    A[CSV file] -->|one record at a time| B[csv_io parser]
    B --> C{Valid row?}
    C -->|no| D[Warning to stderr]
    C -->|yes| E[core transaction engine]
    E --> F[(Client accounts)]
    E --> G[(Transaction ledger)]
    F --> H[csv_io exporter]
    H --> I[CSV on stdout]
```

The account table holds current balances. The transaction ledger retains transaction IDs,
amounts, whether a payment was applied, and dispute state. Retaining this small amount of state
allows later dispute records to refer to earlier payments while the input itself remains
streaming.

The source is split by responsibility:

- [`lib.rs`](src/lib.rs) exposes one streaming `process` entry point and keeps the implementation
  modules private.
- [`main.rs`](src/main.rs) owns the application boundary: arguments, files, stdout, and fatal
  error reporting.
- [`csv_io.rs`](src/csv_io.rs) streams input rows, validates their CSV representation, maps them
  to core operations, and exports sorted accounts.
- [`core.rs`](src/core.rs) owns account and transaction data structures plus all payment and
  dispute rules; it has no CSV or command-line concerns.
- [`money.rs`](src/money.rs) configures the exact four-decimal `rusty-money` asset and owns amount
  parsing and formatting.

## Exact money representation

Amounts use [`rusty_money::FastMoney`](https://docs.rs/rusty-money/latest/rusty_money/), backed by
signed `i64` minor units rather than binary floating point. The engine defines one neutral asset
currency with four decimal places because the input format identifies accounts but does not name a
currency. Input strings are parsed through `rusty_money::Money` and converted with the crate's
strict, precision-preserving `FastMoney::from_money` conversion.

Input accepts up to four decimal places and output always uses four. Addition, subtraction, and
comparisons use the crate's checked minor-unit operations. An operation that would exceed the `i64`
minor-unit range is ignored instead of wrapping or corrupting the account.

## Transaction rules

- A **deposit** increases available funds. A successfully applied deposit is eligible for dispute.
- A **withdrawal** decreases available funds when the balance is sufficient. A successfully
  applied withdrawal is eligible for dispute.
- A **dispute** moves the referenced payment amount from available to held funds. Available
  funds may become negative.
- A **resolve** moves the held amount back to available and makes the payment disputeable again.
- A **chargeback** removes the held amount, marks the dispute final, and locks the account.
- A locked account ignores later balance-changing operations.

> **Dispute-policy assumption**
>
> Accounts are modeled as commercial accounts, such as business or B2B accounts. Both deposits and
> withdrawals can therefore be disputed:
>
> - A deposit may represent a card payment that the cardholder later reports as fraudulent.
> - A commercial account owner may dispute a withdrawal made in error.
>
> If the accounts represented individuals instead, only withdrawals—such as ATM withdrawals or
> purchases—would be eligible for dispute.

The payment dispute lifecycle is:

```mermaid
stateDiagram-v2
    [*] --> Normal: successful payment
    Normal --> Disputed: dispute
    Disputed --> Normal: resolve
    Disputed --> ChargedBack: chargeback
    ChargedBack --> [*]: account locked
```

Unknown references, client mismatches, duplicate dispute actions, resolving a transaction that is
not disputed, and chargebacks without an active dispute are ignored. Transaction IDs are global;
the first occurrence consumes the ID, including failed payments and payments received after an
account is locked. Unapplied payments cannot be disputed.

## Errors and assumptions

- Client IDs are `u16` and transaction IDs are `u32`.
- Payment amounts must be positive decimal values with no more than four fractional digits.
- Fields and headers may contain surrounding whitespace.
- Malformed typed rows, unknown operations, and invalid amounts are skipped with stderr warnings.
- Rows rejected during parsing or validation do not create accounts. The first valid payment for a
  client creates its account.
- I/O failures and an incorrect number of CLI arguments terminate the process with a non-zero exit
  status.

## Resource usage

CSV decoding is buffered and streaming. Memory grows with the number of clients and retained
transaction records, not with the raw CSV size. Output sorting is bounded by the `u16` client ID
space.

## Tests and sample data

Run all domain, CSV, money, and CLI integration tests with:

```console
cargo test
```

Run static checks with:

```console
cargo clippy --all-targets --all-features -- -D warnings
```

The [`examples`](examples/README.md) directory contains a deterministic sample dataset with more
than 1,000 records. Regenerate it with:

```console
cargo run --example generate_sample_data
```
