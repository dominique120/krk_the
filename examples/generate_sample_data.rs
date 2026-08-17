use std::env;
use std::fs::{self, File};
use std::io::{self, BufWriter, Write};
use std::path::PathBuf;

const DEFAULT_OUTPUT: &str = "examples/sample_transactions.csv";

fn main() -> io::Result<()> {
    let output_path = env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(DEFAULT_OUTPUT));

    if let Some(parent) = output_path.parent() {
        fs::create_dir_all(parent)?;
    }

    let file = File::create(&output_path)?;
    let mut output = BufWriter::new(file);
    let mut rows = 0_u32;

    writeln!(output, "type,client,tx,amount")?;

    // A compact set of targeted edge cases. All records remain structurally valid CSV so the
    // engine can reach and exercise every case in a single run.
    write_rows(
        &mut output,
        [
            "deposit,1,1,100.0000",
            "withdrawal,1,2,20.0000",
            "dispute,1,2,",
            "resolve,1,2,",
            "dispute,1,2,",
            "chargeback,1,2,",
            "deposit,1,3,5.0000",    // ignored: account is locked
            "withdrawal,1,4,1.0000", // ignored: account is locked
            "deposit,2,10,20.0000",
            "withdrawal,2,11,5.0000",
            "dispute,2,11,",
            "dispute,2,11,", // ignored: already disputed
            "resolve,2,11,",
            "resolve,2,11,",    // ignored: no active dispute
            "chargeback,2,11,", // ignored: no active dispute
            "dispute,2,11,",
            "chargeback,2,11,",
            "withdrawal,3,20,10.0000", // ignored: insufficient funds; tx 20 is consumed
            "deposit,3,20,7.0000",     // ignored: duplicate tx 20
            "withdrawal,3,21,8.0000",  // ignored: insufficient funds
            "dispute,3,21,",           // ignored: failed withdrawal was not applied
            "deposit,4,30,",           // ignored: missing amount
            "deposit,4,31,not-a-number", // ignored: malformed amount
            "deposit,4,32,NaN",        // ignored: non-finite amount
            "deposit,4,33,inf",        // ignored: non-finite amount
            "deposit,4,34,-1.0000",    // ignored: negative amount
            "deposit,4,35,0.0000",     // ignored: zero amount
            "deposit,4,36,0.0001",
            "deposit,4,36,99.0000", // ignored: duplicate tx id
            "withdrawal,4,37,0.0001",
            "deposit,6,50,12.3456",
            "withdrawal,6,51,2.3456",
            "dispute,6,50,",
            "resolve,6,50,",
            "dispute,6,50,",
            "chargeback,6,50,",
            "refund,5,40,10.0000", // ignored: unsupported operation
            ",5,41,10.0000",       // ignored: missing operation
            "dispute,5,999999,",   // ignored: unknown tx id
            "dispute,5,11,",       // ignored: tx belongs to client 2
            "deposit,5,42,1.0000", // valid row creates the account after invalid rows
        ],
        &mut rows,
    )?;

    // Deliberately include a blank line; it is not a transaction and is not included in `rows`.
    writeln!(output)?;

    // 120 batches x 10 rows = 1,200 additional records. Each batch has a distinct client
    // and exercises the complete dispute lifecycle followed by operations on a locked account.
    for batch in 0_u32..120 {
        let client = 100 + batch;
        let tx = 10_000 + batch * 10;
        let primary_fraction = batch % 17;
        let secondary_fraction = batch % 13;

        write_rows(
            &mut output,
            [
                format!("deposit,{client},{tx},10.{primary_fraction:04}"),
                format!("deposit,{client},{},5.{secondary_fraction:04}", tx + 1),
                format!("withdrawal,{client},{},1.2500", tx + 2),
                format!("dispute,{client},{},", tx + 2),
                format!("resolve,{client},{},", tx + 2),
                format!("dispute,{client},{},", tx + 2),
                format!("chargeback,{client},{},", tx + 2),
                format!("deposit,{client},{},50.0000", tx + 3),
                format!("withdrawal,{client},{},1.0000", tx + 4),
                format!("dispute,{client},{tx},"),
            ],
            &mut rows,
        )?;
    }

    output.flush()?;
    eprintln!("wrote {rows} data rows to {}", output_path.display());
    Ok(())
}

fn write_rows<I, S>(output: &mut impl Write, values: I, rows: &mut u32) -> io::Result<()>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    for value in values {
        writeln!(output, "{}", value.as_ref())?;
        *rows += 1;
    }
    Ok(())
}
