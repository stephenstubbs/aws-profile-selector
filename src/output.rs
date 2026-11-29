use std::io::{self, Write};

use anyhow::Result;

/// Writes one line, treating a closed consumer pipe as successful completion.
pub fn line(text: impl AsRef<str>) -> Result<()> {
    write(format_args!("{}\n", text.as_ref()))
}

pub fn write(arguments: std::fmt::Arguments<'_>) -> Result<()> {
    let mut stdout = io::stdout().lock();
    match stdout.write_fmt(arguments).and_then(|()| stdout.flush()) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::BrokenPipe => Ok(()),
        Err(error) => Err(error.into()),
    }
}
