use std::{error::Error, fmt, process::ExitStatus};

#[derive(Debug)]
pub(super) struct CheckError {
    label: String,
    status: ExitStatus,
}

impl CheckError {
    pub(super) fn check(label: &str, status: ExitStatus) -> Result<(), Self> {
        if status.success() {
            Ok(())
        } else {
            Err(Self {
                label: label.to_owned(),
                status,
            })
        }
    }
}

impl fmt::Display for CheckError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{} failed with {}", self.label, self.status)
    }
}

impl Error for CheckError {}
