use fs2::FileExt;
use std::fs::{File, OpenOptions};
use std::path::Path;

pub fn try_acquire(path: &Path) -> Option<File> {
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let file = OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(false)
        .open(path)
        .ok()?;
    if file.try_lock_exclusive().is_ok() {
        Some(file)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn second_instance_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("lock");
        let first = try_acquire(&p).expect("first");
        assert!(try_acquire(&p).is_none());
        drop(first);
        assert!(try_acquire(&p).is_some());
    }
}
