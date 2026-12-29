//! What the crate `kinds` has of `fetches`, which itself is in `engine`

use std::path::Path;

/// What reads a file that just downloaded, on the thread that downloaded it: the decoded value goes into the process's own
/// caches, so the frame that takes the file does not decode it.
#[doc(hidden)]
pub type Prepare = Box<dyn FnOnce(&Path) + Send>;

/// Downloads an asset's file (its worker uri) to a path ([`Engine::set_asset_download`])
pub type Download = dyn Fn(&str, &Path) -> Result<(), String> + Send + Sync;
