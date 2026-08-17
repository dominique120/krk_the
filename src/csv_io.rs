use std::io::{Read, Write};
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::core::{Core, DisputeAction, PaymentKind};
use crate::money::{format_four_decimals, parse_positive_amount};

#[derive(Debug, Deserialize)]
struct InputRow {
    #[serde(rename = "type")]
    #[serde(default)]
    transaction_type: String,
    client: u16,
    tx: u32,
    #[serde(default)]
    amount: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, strum::EnumString)]
#[strum(serialize_all = "lowercase")]
enum TxType {
    Deposit,
    Withdrawal,
    Dispute,
    Resolve,
    Chargeback,
}

#[derive(Serialize)]
struct OutputRow {
    client: u16,
    available: String,
    held: String,
    total: String,
    locked: bool,
}

/// Processes records as the CSV reader yields them instead of collecting the input in memory.
pub(crate) fn process<R: Read>(core: &mut Core, input: R) -> Result<(), csv::Error> {
    let mut reader = csv::ReaderBuilder::new()
        .trim(csv::Trim::All)
        .flexible(true)
        .from_reader(input);

    for row in reader.deserialize() {
        match row {
            Ok(row) => process_row(core, row),
            Err(error) if matches!(error.kind(), csv::ErrorKind::Io(_)) => return Err(error),
            Err(error) => eprintln!("warning: skipping invalid CSV row: {error}"),
        }
    }

    Ok(())
}

fn process_row(core: &mut Core, row: InputRow) {
    let Ok(operation) = TxType::from_str(&row.transaction_type) else {
        eprintln!(
            "warning: skipping transaction {}: unknown type `{}`",
            row.tx, row.transaction_type
        );
        return;
    };

    let payment_kind = match operation {
        TxType::Deposit => PaymentKind::Deposit,
        TxType::Withdrawal => PaymentKind::Withdrawal,
        TxType::Dispute => {
            core.apply_dispute_action(row.client, row.tx, DisputeAction::Dispute);
            return;
        }
        TxType::Resolve => {
            core.apply_dispute_action(row.client, row.tx, DisputeAction::Resolve);
            return;
        }
        TxType::Chargeback => {
            core.apply_dispute_action(row.client, row.tx, DisputeAction::Chargeback);
            return;
        }
    };

    let Some(amount) = row.amount.as_deref().and_then(parse_positive_amount) else {
        eprintln!(
            "warning: skipping transaction {}: invalid or missing amount",
            row.tx
        );
        return;
    };

    core.process_payment(row.tx, row.client, payment_kind, amount);
}

pub(crate) fn export<W: Write>(core: &Core, output: W) -> Result<(), csv::Error> {
    let mut writer = csv::WriterBuilder::new()
        .has_headers(false)
        .from_writer(output);
    writer.write_record(["client", "available", "held", "total", "locked"])?;

    let mut accounts: Vec<_> = core.accounts().collect();
    accounts.sort_unstable_by_key(|(client, _)| *client);

    for (&client, account) in accounts {
        writer.serialize(OutputRow {
            client,
            available: format_four_decimals(account.available()),
            held: format_four_decimals(account.held()),
            total: format_four_decimals(&account.total()),
            locked: account.is_locked(),
        })?;
    }

    writer.flush()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run_csv(input: &str) -> String {
        let mut core = Core::default();
        process(&mut core, input.as_bytes()).unwrap();

        let mut output = Vec::new();
        export(&core, &mut output).unwrap();
        String::from_utf8(output).unwrap()
    }

    #[test]
    fn processes_the_example() {
        let input = "type, client, tx, amount\n\
                     deposit, 1, 1, 1.0\n\
                     deposit, 2, 2, 2.0\n\
                     deposit, 1, 3, 2.0\n\
                     withdrawal, 1, 4, 1.5\n\
                     withdrawal, 2, 5, 3.0\n";

        assert_eq!(
            run_csv(input),
            "client,available,held,total,locked\n\
             1,1.5000,0.0000,1.5000,false\n\
             2,2.0000,0.0000,2.0000,false\n"
        );
    }

    #[test]
    fn invalid_operations_and_wrong_client_references_are_ignored() {
        let input = "type,client,tx,amount\n\
                     deposit,1,1,2.0\n\
                     deposit,1,1,20.0\n\
                     withdrawal,1,2,3.0\n\
                     deposit,1,3,NaN\n\
                     nonsense,1,4,10.0\n\
                     dispute,2,1,\n";

        assert_eq!(
            run_csv(input),
            "client,available,held,total,locked\n\
             1,2.0000,0.0000,2.0000,false\n"
        );
    }

    #[test]
    fn invalid_rows_do_not_register_clients_but_later_valid_payments_do() {
        let input = "type,client,tx,amount\n\
                     refund,5,40,10.0\n\
                     dispute,6,999999,\n\
                     deposit,5,41,2.0\n";

        assert_eq!(
            run_csv(input),
            "client,available,held,total,locked\n\
             5,2.0000,0.0000,2.0000,false\n"
        );
    }

    #[test]
    fn dispute_rows_are_routed_to_the_core() {
        let input = "type,client,tx,amount\n\
                     deposit,1,1,10.0\n\
                     dispute,1,1,\n";

        assert_eq!(
            run_csv(input),
            "client,available,held,total,locked\n\
             1,0.0000,10.0000,10.0000,false\n"
        );
    }

    #[test]
    fn trims_fields_and_allows_an_omitted_optional_amount() {
        let input = " type , client , tx , amount \r\n\
                     deposit , 7 , 1 , 5.0000 \r\n\
                     withdrawal , 7 , 2 , 2.5000 \r\n\
                     dispute , 7 , 2\r\n";

        assert_eq!(
            run_csv(input),
            "client,available,held,total,locked\n\
             7,0.0000,2.5000,2.5000,false\n"
        );
    }

    #[test]
    fn accepts_blank_lines_and_unordered_client_and_transaction_ids() {
        let input = "type,client,tx,amount\n\
                     \n\
                     deposit,3,9,5.0\n\
                     \n\
                     deposit,1,2,2.0\n\
                     withdrawal,3,7,1.0\n";

        assert_eq!(
            run_csv(input),
            "client,available,held,total,locked\n\
             1,2.0000,0.0000,2.0000,false\n\
             3,4.0000,0.0000,4.0000,false\n"
        );
    }

    #[test]
    fn skips_invalid_required_numeric_fields_and_continues() {
        let input = "type,client,tx,amount\n\
                     deposit,not-a-client,1,1.0\n\
                     deposit,65536,2,1.0\n\
                     deposit,1,not-a-tx,1.0\n\
                     deposit,1,,1.0\n\
                     deposit,9,3,2.5\n";

        assert_eq!(
            run_csv(input),
            "client,available,held,total,locked\n\
             9,2.5000,0.0000,2.5000,false\n"
        );
    }

    #[test]
    fn invalid_amounts_are_ignored_without_stopping_the_stream() {
        let input = "type,client,tx,amount\n\
                     deposit,8,1,\n\
                     deposit,8,2,not-a-number\n\
                     deposit,8,3,NaN\n\
                     deposit,8,4,inf\n\
                     deposit,8,5,-1.0\n\
                     deposit,8,6,0.0\n\
                     deposit,8,7,1.2500\n";

        assert_eq!(
            run_csv(input),
            "client,available,held,total,locked\n\
             8,1.2500,0.0000,1.2500,false\n"
        );
    }

    #[test]
    fn empty_input_exports_only_the_header() {
        assert_eq!(
            run_csv("type,client,tx,amount\n"),
            "client,available,held,total,locked\n"
        );
    }

    #[test]
    fn accepts_maximum_ids_and_rejects_excess_amount_precision() {
        let input = "type,client,tx,amount\n\
                     deposit,1,1,0.00001\n\
                     deposit,65535,4294967295,0.0001\n";

        assert_eq!(
            run_csv(input),
            "client,available,held,total,locked\n\
             65535,0.0001,0.0000,0.0001,false\n"
        );
    }
}
