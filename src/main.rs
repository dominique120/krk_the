use std::env;
use std::error::Error;
use std::fs::File;
use std::io;
use std::process;

fn main() {
    if let Err(error) = run() {
        eprintln!("{error}");
        process::exit(1);
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    let mut arguments = env::args_os();
    let program = arguments.next().unwrap_or_else(|| "payment_engine".into());
    let path = match (arguments.next(), arguments.next()) {
        (Some(path), None) => path,
        _ => {
            return Err(format!("usage: {} <transactions.csv>", program.to_string_lossy()).into());
        }
    };

    let input = File::open(path)?;
    let stdout = io::stdout();
    krk_the::process(input, stdout.lock())?;
    Ok(())
}
