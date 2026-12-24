use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

/// Only a successful create gives this test ownership of the directory.
pub struct Temp(PathBuf);

impl Temp {
    pub fn new(name: &str) -> Self {
        Self::in_dir(&std::env::temp_dir(), name)
    }

    pub fn in_dir(parent: &Path, name: &str) -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        Self::create(parent, name, &NEXT)
    }

    #[doc(hidden)]
    pub fn create(parent: &Path, name: &str, next: &AtomicU32) -> Self {
        assert!(!name.contains(['/', '\\']));
        loop {
            let id = next.fetch_add(1, Ordering::Relaxed);
            // Fixed-width suffix so profile-view truncates displayed paths consistently.
            let path = parent.join(format!("r-engine-{name}-{:08x}{id:08x}", std::process::id()));
            match std::fs::create_dir(&path) {
                Ok(()) => return Self(path),
                Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
                Err(e) => panic!("create {}: {e}", path.display()),
            }
        }
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl std::ops::Deref for Temp {
    type Target = PathBuf;

    fn deref(&self) -> &PathBuf {
        &self.0
    }
}

impl AsRef<Path> for Temp {
    fn as_ref(&self) -> &Path {
        self.path()
    }
}

impl AsRef<std::ffi::OsStr> for Temp {
    fn as_ref(&self) -> &std::ffi::OsStr {
        self.0.as_os_str()
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
