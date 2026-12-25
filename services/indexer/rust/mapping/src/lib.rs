mod blocks;
pub mod mapper;
mod transactions;

#[cfg(test)]
mod tests;

pub use transactions::{SCRIPT_VERSION_STEALTH, normalize_script_type};

/// Qaspa: a node observation that cannot be stored exactly (missing required data or an integer outside its column).
/// The raw unit refuses it as a whole; nothing is defaulted, truncated or wrapped (F22, F27).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MappingError(pub String);

impl MappingError {
    fn missing(what: &str, block: impl std::fmt::Display) -> MappingError {
        MappingError(format!("{what} is missing (block {block})"))
    }
}

impl std::fmt::Display for MappingError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// Checked integer conversion into the column type (upstream cast `as`, which wraps).
fn checked<T: TryFrom<S>, S: Copy + std::fmt::Display>(value: S, column: &str) -> Result<T, MappingError> {
    T::try_from(value).map_err(|_| MappingError(format!("{column} {value} does not fit its column")))
}
