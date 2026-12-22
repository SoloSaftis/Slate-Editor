use std::{
    fs,
    io::{self, Write},
    path::Path,
};
use tempfile::NamedTempFile;

pub fn same_file(a: &Path, b: &Path) -> bool {
    a == b || matches!((a.canonicalize(),b.canonicalize()),(Ok(left),Ok(right)) if left==right)
}

// Opening a pipe can block the UI, and a device may never reach EOF.
pub fn read_file(path: &Path) -> io::Result<Vec<u8>> {
    if !fs::metadata(path)?.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Choose a regular file. Pipes and devices are not supported.",
        ));
    }
    fs::read(path)
}

pub fn save(path: &Path, bytes: &[u8], expected: Option<&[u8]>) -> io::Result<()> {
    let dest = if path.is_symlink() {
        path.canonicalize()?
    } else {
        path.to_owned()
    };
    let dir = dest
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut pending = NamedTempFile::new_in(dir)?;
    pending.write_all(bytes)?;
    if let Some(previous) = expected {
        let meta = fs::metadata(&dest)?;
        if meta.permissions().readonly() {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "File is read-only. Use Save As to create a copy.",
            ));
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            if meta.nlink() > 1 {
                return Err(io::Error::other(
                    "File has multiple hard links. Use Save As to preserve them.",
                ));
            }
        }
        pending.as_file().set_permissions(meta.permissions())?;
        pending.as_file().sync_all()?;
        if read_file(&dest)? != previous {
            return Err(io::Error::other(
                "File changed during save. Review it before saving again.",
            ));
        }
        pending.persist(dest)?;
    } else {
        pending.as_file().sync_all()?;
        pending.persist_noclobber(dest)?;
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn protects_newer_contents() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("note");
        save(&path, b"newer", None).unwrap();
        assert!(save(&path, b"lost", Some(b"older")).is_err());
        assert!(save(&path, b"lost", None).is_err());
        assert_eq!(fs::read(&path).unwrap(), b"newer");
        assert_eq!(fs::read_dir(root.path()).unwrap().count(), 1);
    }
    #[test]
    fn mixed_endings() {
        assert_eq!(
            crate::formats::restore(
                "one\ntwo\nthree\n",
                &crate::formats::normalize("a\r\nb\nc").1,
                None
            ),
            "one\r\ntwo\nthree\r\n"
        );
    }
    #[cfg(unix)]
    #[test]
    fn refuses_special_files_and_their_aliases() {
        use std::os::unix::{fs::symlink, net::UnixListener};
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("socket");
        let alias = root.path().join("alias");
        let _listener = UnixListener::bind(&path).unwrap();
        symlink(&path, &alias).unwrap();
        for p in [&path, &alias] {
            assert_eq!(
                read_file(p).unwrap_err().kind(),
                io::ErrorKind::InvalidInput
            );
        }
    }

    #[cfg(unix)]
    #[test]
    fn keeps_symlink_and_permissions() {
        use std::os::unix::fs::{PermissionsExt, symlink};
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("test");
        let link = root.path().join("link");
        fs::write(&path, "old").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o750)).unwrap();
        symlink("test", &link).unwrap();
        assert!(same_file(&path, &link));
        save(&link, b"updated", Some(b"old")).unwrap();
        assert!(link.is_symlink());
        assert_eq!(fs::read(&path).unwrap(), b"updated");
        assert_eq!(
            fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o750
        );
    }
}

#[cfg(test)]
#[test]
fn repeated_unicode_saves_and_link_protection() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("北 🏔.txt");
    let mut data = "🌱\r\n".repeat(250_000);
    save(&path, data.as_bytes(), None).unwrap();
    for i in 0..32 {
        let next = format!("{data}line {i}\n");
        save(&path, next.as_bytes(), Some(data.as_bytes())).unwrap();
        assert_eq!(fs::read(&path).unwrap(), next.as_bytes());
        data = next;
    }
    #[cfg(unix)]
    {
        fs::hard_link(&path, dir.path().join("alias")).unwrap();
        assert!(save(&path, b"changed", Some(data.as_bytes())).is_err());
        assert_eq!(fs::read(&path).unwrap(), data.as_bytes());
    }
}
