//! File operations that must never lose a file by accident: saving through a temporary file, and moving, copying and
//! renaming without silently replacing something that already exists.

use std::path::{Path, PathBuf};

/// Whether something (a file, a folder or a link) is already at `p`.
pub fn occupied(p: &Path) -> bool {
    p.symlink_metadata().is_ok()
}

/// Whether both paths lead to the same file (links and `..` resolved; false if either does not exist).
pub fn same_file(a: &Path, b: &Path) -> bool {
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(x), Ok(y)) => x == y,
        _ => false,
    }
}

/// A path to compare destinations by, also when the file does not exist yet: the folder is resolved, the name is
/// kept (lower-cased where file names do not distinguish case).
pub fn identity(p: &Path) -> PathBuf {
    // a link in the file name leads to the file that is really written (saving follows it)
    let p = &match p.symlink_metadata() {
        Ok(m) if m.file_type().is_symlink() => {
            std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf())
        }
        _ => p.to_path_buf(),
    };
    let abs = std::path::absolute(p).unwrap_or_else(|_| p.to_path_buf());
    let name = abs
        .file_name()
        .map(|n| n.to_os_string())
        .unwrap_or_default();
    let dir = abs
        .parent()
        .map(|d| std::fs::canonicalize(d).unwrap_or_else(|_| d.to_path_buf()))
        .unwrap_or_default();
    let name = if cfg!(any(windows, target_os = "macos")) {
        name.to_string_lossy().to_lowercase().into()
    } else {
        name
    };
    dir.join(name)
}

fn exists_msg(p: &Path) -> String {
    format!("A file with this name already exists:\n{}", p.display())
}

/// Puts the finished temporary file `tmp` at `dest`. With `replace` an existing file is replaced (in one step);
/// without it an existing file is an error and nothing is touched. `tmp` is gone afterwards in every case.
pub fn publish(tmp: &Path, dest: &Path, replace: bool) -> Result<(), String> {
    let result = if replace {
        std::fs::rename(tmp, dest).map_err(|e| e.to_string())
    } else {
        // a hard link is created only if the name is free, which makes this safe against a file that appears meanwhile
        match std::fs::hard_link(tmp, dest) {
            Ok(()) => std::fs::remove_file(tmp).map_err(|e| e.to_string()),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Err(exists_msg(dest)),
            Err(_) if occupied(dest) => Err(exists_msg(dest)),
            // no hard links on this file system: copy into a destination that is created exclusively (never replacing)
            Err(_) => copy_new(tmp, dest)
                .and_then(|_| std::fs::remove_file(tmp).map_err(|e| e.to_string())),
        }
    };
    if result.is_err() {
        let _ = std::fs::remove_file(tmp);
    }
    result
}

/// Creates a new, empty staging file next to `dest` (same folder, so that publishing is a rename). The name is short and
/// made unique, and the file is created exclusively: an existing file or link of that name is never touched. When
/// `private` it is readable by its owner only until the permissions of the file it replaces are copied to it.
fn create_staging(dest: &Path, private: bool) -> Result<(std::fs::File, PathBuf), String> {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_nanos())
        .unwrap_or(0);
    for _ in 0..1000 {
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let tmp = dest.with_file_name(format!(".boni-{}-{n}-{nanos:x}.part", std::process::id()));
        let mut oo = std::fs::OpenOptions::new();
        oo.write(true).create_new(true);
        #[cfg(unix)]
        if private {
            use std::os::unix::fs::OpenOptionsExt;
            oo.mode(0o600);
        }
        let _ = private;
        match oo.open(&tmp) {
            Ok(f) => return Ok((f, tmp)),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.to_string()),
        }
    }
    Err("no free name for a temporary file".into())
}

/// Writes through `write` into a new temporary file and publishes it at `dest` only if that succeeded and the data
/// reached the disk; a failed write leaves an existing `dest` exactly as it was. A link is followed, so that saving keeps
/// the link; an existing file keeps its permissions.
pub fn write_atomically(
    dest: &Path,
    replace: bool,
    write: impl FnOnce(&mut std::fs::File) -> Result<(), String>,
) -> Result<(), String> {
    let dest = match dest.symlink_metadata() {
        Ok(m) if m.file_type().is_symlink() => {
            std::fs::canonicalize(dest).unwrap_or_else(|_| dest.to_path_buf())
        }
        _ => dest.to_path_buf(),
    };
    if !replace && occupied(&dest) {
        return Err(exists_msg(&dest));
    }
    let existing = std::fs::metadata(&dest).ok();
    let (mut file, tmp) = create_staging(&dest, existing.is_some())?;
    let done = write(&mut file)
        .and_then(|_| {
            use std::io::Write;
            file.flush().map_err(|e| e.to_string())
        })
        .and_then(|_| file.sync_all().map_err(|e| e.to_string()))
        .and_then(|_| match &existing {
            Some(m) => std::fs::set_permissions(&tmp, m.permissions()).map_err(|e| e.to_string()),
            None => Ok(()),
        });
    drop(file);
    if let Err(e) = done {
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }
    publish(&tmp, &dest, replace)
}

/// Copies `src` to the not yet existing `dest`.
pub fn copy_new(src: &Path, dest: &Path) -> Result<(), String> {
    use std::io::Write;
    let mut from = std::fs::File::open(src).map_err(|e| e.to_string())?;
    let mode = from.metadata().map_err(|e| e.to_string())?.permissions();
    let mut oo = std::fs::OpenOptions::new();
    oo.write(true).create_new(true);
    // the copy is created with the source's permission bits (the umask can only take some away), so that a private file is
    // never readable by others, not even while it is being copied
    #[cfg(unix)]
    {
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
        oo.mode(mode.mode() & 0o777);
    }
    let mut to = oo.open(dest).map_err(|e| {
        if e.kind() == std::io::ErrorKind::AlreadyExists {
            exists_msg(dest)
        } else {
            e.to_string()
        }
    })?;
    let done = std::io::copy(&mut from, &mut to)
        .and_then(|_| to.flush())
        .and_then(|_| to.sync_all())
        .and_then(|_| std::fs::set_permissions(dest, mode));
    if let Err(e) = done {
        drop(to);
        let _ = std::fs::remove_file(dest);
        return Err(e.to_string());
    }
    Ok(())
}

/// The sub-folders of `dir` (sorted) that the walk has not been in yet. Links to folders are followed, but every folder
/// is entered only once (by its resolved path), so aliases and link cycles end the walk instead of repeating it.
pub fn new_subdirs(dir: &Path, visited: &mut std::collections::HashSet<PathBuf>) -> Vec<PathBuf> {
    visited.insert(std::fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf()));
    let Ok(rd) = std::fs::read_dir(dir) else {
        return vec![];
    };
    let mut subs: Vec<PathBuf> = rd
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    subs.sort();
    subs.retain(|p| visited.insert(std::fs::canonicalize(p).unwrap_or_else(|_| p.clone())));
    subs
}

/// Moves `src` to the not yet existing `dest` (also across file systems; the source is removed only after the
/// destination is complete).
pub fn move_new(src: &Path, dest: &Path) -> Result<(), String> {
    match std::fs::hard_link(src, dest) {
        Ok(()) => return std::fs::remove_file(src).map_err(|e| e.to_string()),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => return Err(exists_msg(dest)),
        Err(_) => {}
    }
    copy_new(src, dest)?;
    std::fs::remove_file(src).map_err(|e| e.to_string())
}

/// File > Move / Copy: puts the file into `dir` under its own name. `Ok(None)`: it is already there, nothing to do.
pub fn transfer(src: &Path, dir: &Path, moving: bool) -> Result<Option<PathBuf>, String> {
    let name = src.file_name().ok_or("no file name")?;
    let dest = dir.join(name);
    if same_file(src, &dest) {
        return Ok(None);
    }
    if occupied(&dest) {
        return Err(exists_msg(&dest));
    }
    if moving {
        move_new(src, &dest)?
    } else {
        copy_new(src, &dest)?
    }
    Ok(Some(dest))
}

/// Why `name` cannot be a new file name (it must be a single name, not a path).
pub fn check_file_name(name: &str) -> Result<(), String> {
    if name.trim().is_empty() {
        return Err("The name is empty.".into());
    }
    if name == "." || name == ".." || name.contains(['/', '\\', '\0']) {
        return Err("The name must not contain a folder path.".into());
    }
    if cfg!(windows) && name.contains([':', '*', '?', '"', '<', '>', '|']) {
        return Err("The name contains characters that are not allowed.".into());
    }
    Ok(())
}

/// File > Rename: `Ok(None)` when the name stays the same.
pub fn rename(src: &Path, new_name: &str) -> Result<Option<PathBuf>, String> {
    check_file_name(new_name)?;
    let dest = src.with_file_name(new_name);
    if dest == src {
        return Ok(None);
    }
    if occupied(&dest) && !same_file(src, &dest) {
        return Err(exists_msg(&dest));
    }
    // (the same file under a name that differs only in case: a plain rename is what is wanted)
    std::fs::rename(src, &dest).map_err(|e| e.to_string())?;
    Ok(Some(dest))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("boni_fileops_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn a_failed_write_leaves_the_existing_file_alone() {
        let d = dir("atomic");
        let f = d.join("a.png");
        std::fs::write(&f, b"old").unwrap();
        let r = write_atomically(&f, true, |out| {
            use std::io::Write;
            out.write_all(b"half").unwrap();
            Err("disk full".into())
        });
        assert_eq!(r, Err("disk full".into()));
        assert_eq!(std::fs::read(&f).unwrap(), b"old");
        assert_eq!(
            std::fs::read_dir(&d).unwrap().count(),
            1,
            "no temporary file left"
        );
        write_atomically(&f, true, |out| {
            std::io::Write::write_all(out, b"new").map_err(|e| e.to_string())
        })
        .unwrap();
        assert_eq!(std::fs::read(&f).unwrap(), b"new");
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), 1);
        // without `replace` an existing file stays
        let r = write_atomically(&f, false, |out| {
            std::io::Write::write_all(out, b"x").map_err(|e| e.to_string())
        });
        assert!(r.is_err());
        assert_eq!(std::fs::read(&f).unwrap(), b"new");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    #[cfg(unix)]
    fn staging_never_touches_existing_files_and_keeps_permissions() {
        use std::os::unix::fs::PermissionsExt;
        let d = dir("staging");
        let f = d.join("private.png");
        std::fs::write(&f, b"old").unwrap();
        std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o600)).unwrap();
        // a file or link that happens to have a staging-like name is not used
        let victim = d.join("victim");
        std::fs::write(&victim, b"keep").unwrap();
        let (_, tmp1) = create_staging(&f, true).unwrap();
        let (_, tmp2) = create_staging(&f, true).unwrap();
        assert_ne!(tmp1, tmp2);
        std::os::unix::fs::symlink(&victim, d.join(".boni-link.part")).unwrap();
        let _ = std::fs::remove_file(&tmp1);
        let _ = std::fs::remove_file(&tmp2);
        write_atomically(&f, true, |out| {
            std::io::Write::write_all(out, b"new").map_err(|e| e.to_string())
        })
        .unwrap();
        assert_eq!(std::fs::read(&f).unwrap(), b"new");
        assert_eq!(
            std::fs::metadata(&f).unwrap().permissions().mode() & 0o777,
            0o600,
            "the private mode is kept"
        );
        assert_eq!(std::fs::read(&victim).unwrap(), b"keep");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    #[cfg(unix)]
    fn a_copy_is_never_more_open_than_its_source() {
        use std::os::unix::fs::PermissionsExt;
        let d = dir("copyperm");
        let (a, b) = (d.join("a"), d.join("b"));
        std::fs::create_dir_all(&a).unwrap();
        std::fs::create_dir_all(&b).unwrap();
        std::fs::write(a.join("p.png"), b"secret").unwrap();
        std::fs::set_permissions(a.join("p.png"), std::fs::Permissions::from_mode(0o600)).unwrap();
        transfer(&a.join("p.png"), &b, false).unwrap();
        assert_eq!(
            std::fs::metadata(b.join("p.png"))
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o600
        );
        std::fs::remove_file(b.join("p.png")).unwrap();
        // (the fallback of a move across file systems is the same function)
        copy_new(&a.join("p.png"), &b.join("q.png")).unwrap();
        assert_eq!(
            std::fs::metadata(b.join("q.png"))
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o600
        );
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn move_and_copy_refuse_to_replace_and_treat_the_same_folder_as_nothing_to_do() {
        let d = dir("transfer");
        let (a, b) = (d.join("a"), d.join("b"));
        std::fs::create_dir_all(&a).unwrap();
        std::fs::create_dir_all(&b).unwrap();
        std::fs::write(a.join("x.png"), b"A").unwrap();
        std::fs::write(b.join("x.png"), b"B").unwrap();
        for moving in [true, false] {
            assert!(transfer(&a.join("x.png"), &b, moving).is_err());
            assert_eq!(std::fs::read(a.join("x.png")).unwrap(), b"A");
            assert_eq!(std::fs::read(b.join("x.png")).unwrap(), b"B");
            assert_eq!(transfer(&a.join("x.png"), &a, moving), Ok(None));
            assert_eq!(std::fs::read(a.join("x.png")).unwrap(), b"A");
        }
        std::fs::remove_file(b.join("x.png")).unwrap();
        assert_eq!(
            transfer(&a.join("x.png"), &b, false).unwrap(),
            Some(b.join("x.png"))
        );
        assert!(a.join("x.png").exists() && b.join("x.png").exists());
        std::fs::remove_file(b.join("x.png")).unwrap();
        assert_eq!(
            transfer(&a.join("x.png"), &b, true).unwrap(),
            Some(b.join("x.png"))
        );
        assert!(!a.join("x.png").exists());
        assert_eq!(std::fs::read(b.join("x.png")).unwrap(), b"A");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn rename_takes_one_plain_name_and_never_replaces() {
        let d = dir("rename");
        let (x, y) = (d.join("x.png"), d.join("y.png"));
        std::fs::write(&x, b"X").unwrap();
        std::fs::write(&y, b"Y").unwrap();
        assert!(rename(&x, "y.png").is_err());
        assert_eq!(std::fs::read(&y).unwrap(), b"Y");
        assert_eq!(rename(&x, "x.png"), Ok(None));
        for bad in ["", "  ", ".", "..", "sub/z.png", "..\\z.png", "/etc/z"] {
            assert!(rename(&x, bad).is_err(), "{bad:?}");
        }
        assert_eq!(rename(&x, "z.png").unwrap(), Some(d.join("z.png")));
        assert!(!x.exists() && d.join("z.png").exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    #[cfg(unix)]
    fn folder_walks_end_on_aliases_and_cycles() {
        let d = dir("walk");
        std::fs::create_dir_all(d.join("a/b")).unwrap();
        std::os::unix::fs::symlink(&d, d.join("a/b/loop")).unwrap(); // a cycle back to the top
        std::os::unix::fs::symlink(d.join("a"), d.join("alias")).unwrap(); // a second name for a/
        let mut seen = std::collections::HashSet::new();
        let mut stack = vec![d.clone()];
        let mut entered = 0;
        while let Some(x) = stack.pop() {
            entered += 1;
            assert!(entered < 20, "the walk does not end");
            stack.extend(new_subdirs(&x, &mut seen));
        }
        assert_eq!(entered, 3, "top, a (once, not again as alias) and a/b");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    #[cfg(unix)]
    fn identity_follows_a_link_in_the_file_name() {
        let d = dir("identity_link");
        std::fs::write(d.join("real.jpg"), b"x").unwrap();
        std::os::unix::fs::symlink(d.join("real.jpg"), d.join("link.jpg")).unwrap();
        assert_eq!(identity(&d.join("link.jpg")), identity(&d.join("real.jpg")));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn identity_equates_spellings_of_one_destination() {
        let d = dir("identity");
        std::fs::create_dir_all(d.join("sub")).unwrap();
        let a = identity(&d.join("sub").join("..").join("f.png"));
        let b = identity(&d.join("f.png"));
        assert_eq!(a, b);
        let _ = std::fs::remove_dir_all(&d);
    }
}
