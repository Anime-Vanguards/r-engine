//! What the crate `base` has of `launch`, which itself is in `motion`

use std::path::PathBuf;

/// An absolute path as Node's path.resolve gives it (hosts pass resolved paths).
pub fn absolute(path: &str) -> String {
    let path = PathBuf::from(path);
    std::path::absolute(&path).unwrap_or(path).to_string_lossy().into_owned()
}
