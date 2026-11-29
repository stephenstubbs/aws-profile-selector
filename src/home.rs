use std::env;
use std::ffi::OsString;
use std::path::{Component, PathBuf};

/// Resolves the native Unix home from `HOME`.
///
/// This avoids the MSRV-deprecated `std::env::home_dir` passwd fallback.
/// Missing, empty, relative and parent-traversing values fail closed so every
/// selector-owned path remains absolute and predictable.
pub fn home_dir() -> Option<PathBuf> {
    resolve_home(env::var_os("HOME"))
}

fn resolve_home(value: Option<OsString>) -> Option<PathBuf> {
    let value = value?;
    if value.is_empty() {
        return None;
    }
    let path = PathBuf::from(value);
    if !path.is_absolute() || path.components().any(|part| part == Component::ParentDir) {
        return None;
    }
    Some(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_absolute_native_home_values() {
        assert_eq!(
            resolve_home(Some(OsString::from("/home/example"))),
            Some(PathBuf::from("/home/example"))
        );
        assert_eq!(
            resolve_home(Some(OsString::from("/"))),
            Some(PathBuf::from("/"))
        );
    }

    #[test]
    fn missing_empty_relative_and_parent_traversal_values_fail_closed() {
        for value in [
            None,
            Some(OsString::from("")),
            Some(OsString::from("relative/home")),
            Some(OsString::from("/home/example/../elsewhere")),
        ] {
            assert_eq!(resolve_home(value), None);
        }
    }
}
