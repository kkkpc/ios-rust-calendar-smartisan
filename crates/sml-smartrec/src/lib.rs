#![deny(unsafe_op_in_unsafe_fn)]

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Draft {
    pub title: String,
    pub start_ms: Option<i64>,
    pub end_ms: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmartrecError {
    NotYetImplemented,
}

/// Reports whether the parsing API is available in this build.
pub const fn availability() -> Result<(), SmartrecError> {
    if cfg!(feature = "smartrec") {
        Ok(())
    } else {
        Err(SmartrecError::NotYetImplemented)
    }
}

/// Minimal recognition carries the trimmed input into the title field.
#[cfg(feature = "smartrec")]
pub fn parse(input: &str) -> Draft {
    Draft { title: input.trim().to_owned(), ..Draft::default() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(not(feature = "smartrec"))]
    fn disabled_by_default() {
        assert_eq!(availability(), Err(SmartrecError::NotYetImplemented));
    }

    #[test]
    #[cfg(feature = "smartrec")]
    fn enabled_carries_trimmed_title() {
        assert_eq!(availability(), Ok(()));
        assert_eq!(parse("  团队会议  "), Draft { title: "团队会议".into(), ..Draft::default() });
    }
}
