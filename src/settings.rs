use std::env::{self, VarError};

// Return the effective name for diagnostics. An empty or non-Unicode value
// is still an explicit setting and must go through the usual validation.
pub(crate) fn read(
    name: &'static str,
    legacy: &'static str,
) -> (&'static str, Result<String, VarError>) {
    match env::var(name) {
        Err(VarError::NotPresent) => (legacy, env::var(legacy)),
        value => (name, value),
    }
}
