use std::io::{Read, Write};

mod core;
mod csv_io;
mod money;

pub fn process<R: Read, W: Write>(input: R, output: W) -> Result<(), csv::Error> {
    let mut core = core::Core::default();
    csv_io::process(&mut core, input)?;
    csv_io::export(&core, output)
}
