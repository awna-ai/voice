//! Descriptor-relative role files: only the member folder may be a link.
use std::{
    ffi::{CStr, CString},
    fs::{File, Metadata, OpenOptions, Permissions},
    io::{self, Read, Write},
    os::{
        fd::{AsRawFd, FromRawFd, OwnedFd},
        unix::fs::{OpenOptionsExt, PermissionsExt},
    },
    path::Path,
    sync::atomic::{AtomicU64, Ordering},
};

const DIRECTORY: i32 = libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC;
static NEXT: AtomicU64 = AtomicU64::new(0);

fn invalid() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidInput,
        "Role files must be plain files in a real folder.",
    )
}
fn name(value: &str) -> io::Result<CString> {
    CString::new(value).map_err(|_| invalid())
}
fn taste_name(id: &str) -> io::Result<CString> {
    if !voice_core::facets::valid_id(id) {
        return Err(invalid());
    }
    name(&format!("{id}.md"))
}
fn open_at(dir: &File, target: &CStr, flags: i32) -> io::Result<Option<File>> {
    // SAFETY: dir owns a live descriptor and target is a terminated C string.
    let fd = unsafe { libc::openat(dir.as_raw_fd(), target.as_ptr(), flags) };
    if fd < 0 {
        let error = io::Error::last_os_error();
        return if error.kind() == io::ErrorKind::NotFound {
            Ok(None)
        } else {
            Err(error)
        };
    }
    // SAFETY: openat returned a fresh descriptor; this is its only owner.
    Ok(Some(File::from(unsafe { OwnedFd::from_raw_fd(fd) })))
}
fn plain_file(dir: &File, target: &CStr) -> io::Result<Option<File>> {
    let file = open_at(
        dir,
        target,
        libc::O_RDONLY | libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_CLOEXEC,
    )?;
    if let Some(file) = &file
        && !file.metadata()?.is_file()
    {
        return Err(invalid());
    }
    Ok(file)
}

pub(crate) struct Files {
    directory: File,
    #[cfg(test)]
    fail_map_rename: bool,
    #[cfg(test)]
    fail_taste_temporary: bool,
    #[cfg(test)]
    fail_taste_rename: bool,
}
impl Files {
    pub(crate) fn open(dir: &Path) -> io::Result<Self> {
        Ok(Self {
            #[cfg(test)]
            fail_map_rename: false,
            #[cfg(test)]
            fail_taste_temporary: false,
            #[cfg(test)]
            fail_taste_rename: false,
            directory: OpenOptions::new()
                .read(true)
                .custom_flags(DIRECTORY)
                .open(dir)?,
        })
    }
    fn tastes(&self, create: bool) -> io::Result<Option<File>> {
        Ok(self.tastes_tracked(create)?.map(|(dir, _)| dir))
    }
    fn tastes_tracked(&self, create: bool) -> io::Result<Option<(File, bool)>> {
        if let Some(dir) = open_at(&self.directory, c"facets", DIRECTORY)? {
            return Ok(Some((dir, false)));
        }
        if !create {
            return Ok(None);
        }
        // SAFETY: the member descriptor is live and the literal is a terminated name.
        let created =
            unsafe { libc::mkdirat(self.directory.as_raw_fd(), c"facets".as_ptr(), 0o700) } == 0;
        if !created {
            let error = io::Error::last_os_error();
            if error.kind() != io::ErrorKind::AlreadyExists {
                return Err(error);
            }
        }
        open_at(&self.directory, c"facets", DIRECTORY)?
            .ok_or_else(invalid)
            .map(|dir| Some((dir, created)))
    }
    pub(crate) fn read_map(&self) -> io::Result<Option<Vec<u8>>> {
        let Some(mut file) = plain_file(&self.directory, c"facets.json")? else {
            return Ok(None);
        };
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes)?;
        Ok(Some(bytes))
    }
    pub(crate) fn read_decisions(&self) -> io::Result<String> {
        let mut file = plain_file(&self.directory, c"decisions.md")?.ok_or_else(invalid)?;
        let mut text = String::new();
        file.read_to_string(&mut text)?;
        Ok(text)
    }
    pub(crate) fn validate_tastes(&self, ids: &[String]) -> io::Result<()> {
        let names = ids
            .iter()
            .map(|id| taste_name(id))
            .collect::<io::Result<Vec<_>>>()?;
        if let Some(dir) = self.tastes(false)? {
            for target in names {
                plain_file(&dir, &target)?;
            }
        }
        Ok(())
    }
    pub(crate) fn taste(&self, id: &str) -> io::Result<Option<(Vec<u8>, Metadata)>> {
        let target = taste_name(id)?;
        let Some(dir) = self.tastes(false)? else {
            return Ok(None);
        };
        let Some(file) = plain_file(&dir, &target)? else {
            return Ok(None);
        };
        let metadata = file.metadata()?;
        if metadata.len() > 65536 {
            return Err(invalid());
        }
        let mut bytes = Vec::new();
        file.take(65537).read_to_end(&mut bytes)?;
        if bytes.len() > 65536 {
            return Err(invalid());
        }
        Ok(Some((bytes, metadata)))
    }
    pub(crate) fn taste_metadata(&self, id: &str) -> io::Result<Option<Metadata>> {
        let target = taste_name(id)?;
        let Some(dir) = self.tastes(false)? else {
            return Ok(None);
        };
        // Only a refused entry counts as taken; a failure opening facets must propagate.
        plain_file(&dir, &target)
            .map_err(|error| {
                if error.kind() == io::ErrorKind::InvalidInput
                    || error.raw_os_error() == Some(libc::ELOOP)
                {
                    io::Error::new(io::ErrorKind::AlreadyExists, error)
                } else {
                    error
                }
            })?
            .map(|file| file.metadata())
            .transpose()
    }
    pub(crate) fn write(&self, map: &[u8], taste: Option<(&str, &str)>) -> io::Result<()> {
        plain_file(&self.directory, c"facets.json")?;
        let names = taste
            .map(|(id, _)| id.to_owned())
            .into_iter()
            .collect::<Vec<_>>();
        self.validate_tastes(&names)?;
        let mut map_file = Temporary::new(&self.directory, map)?;
        let Some((id, text)) = taste else {
            return map_file.rename(c"facets.json");
        };
        if text.len() > 65536 || text.contains('\0') {
            return Err(invalid());
        }
        let target = taste_name(id)?;
        let (dir, created) = self.tastes_tracked(true)?.ok_or_else(invalid)?;
        let written = (|| {
            let backup = match plain_file(&dir, &target)? {
                Some(mut file) => {
                    let mut bytes = Vec::new();
                    file.read_to_end(&mut bytes)?;
                    Some(Temporary::new(&dir, &bytes)?)
                }
                None => None,
            };
            #[cfg(test)]
            if self.fail_taste_temporary {
                return Err(io::Error::other("test taste temporary failure"));
            }
            let mut taste_file = Temporary::new(&dir, text.as_bytes())?;
            #[cfg(test)]
            if self.fail_taste_rename {
                return Err(io::Error::other("test taste rename failure"));
            }
            taste_file.rename(&target)?;
            #[cfg(test)]
            let renamed = if self.fail_map_rename {
                Err(io::Error::other("test map rename failure"))
            } else {
                map_file.rename(c"facets.json")
            };
            #[cfg(not(test))]
            let renamed = map_file.rename(c"facets.json");
            if let Err(error) = renamed {
                if let Some(mut backup) = backup {
                    backup.rename(&target)?;
                } else {
                    // SAFETY: dir owns a live descriptor and target is a validated single filename.
                    if unsafe { libc::unlinkat(dir.as_raw_fd(), target.as_ptr(), 0) } < 0 {
                        return Err(io::Error::last_os_error());
                    }
                }
                return Err(error);
            }
            Ok(())
        })();
        if written.is_err() && created {
            // SAFETY: the descriptor is live; AT_REMOVEDIR removes only an empty folder.
            if unsafe {
                libc::unlinkat(
                    self.directory.as_raw_fd(),
                    c"facets".as_ptr(),
                    libc::AT_REMOVEDIR,
                )
            } < 0
            {
                return Err(io::Error::last_os_error());
            }
        }
        written
    }
}

struct Temporary<'a> {
    directory: &'a File,
    name: CString,
    pending: bool,
}
impl<'a> Temporary<'a> {
    fn new(directory: &'a File, bytes: &[u8]) -> io::Result<Self> {
        let (temporary, mut file) = loop {
            let target = name(&format!(
                ".roles-{}-{}.tmp",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ))?;
            // SAFETY: directory and target remain live. O_EXCL creates a new private file.
            let fd = unsafe {
                libc::openat(
                    directory.as_raw_fd(),
                    target.as_ptr(),
                    libc::O_WRONLY
                        | libc::O_CREAT
                        | libc::O_EXCL
                        | libc::O_NOFOLLOW
                        | libc::O_CLOEXEC,
                    0o600,
                )
            };
            if fd >= 0 {
                // SAFETY: openat returned a fresh descriptor; File takes ownership exactly once.
                break (
                    Self {
                        directory,
                        name: target,
                        pending: true,
                    },
                    File::from(unsafe { OwnedFd::from_raw_fd(fd) }),
                );
            }
            let error = io::Error::last_os_error();
            if error.kind() != io::ErrorKind::AlreadyExists {
                return Err(error);
            }
        };
        file.set_permissions(Permissions::from_mode(0o600))?;
        file.write_all(bytes)?;
        file.sync_all()?;
        Ok(temporary)
    }
    fn rename(&mut self, target: &CStr) -> io::Result<()> {
        // SAFETY: both names are valid and relative to the same live directory descriptor.
        if unsafe {
            libc::renameat(
                self.directory.as_raw_fd(),
                self.name.as_ptr(),
                self.directory.as_raw_fd(),
                target.as_ptr(),
            )
        } < 0
        {
            return Err(io::Error::last_os_error());
        }
        self.pending = false;
        Ok(())
    }
}
impl Drop for Temporary<'_> {
    fn drop(&mut self) {
        if self.pending {
            // SAFETY: the borrowed directory and filename outlive this guard.
            unsafe { libc::unlinkat(self.directory.as_raw_fd(), self.name.as_ptr(), 0) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        os::unix::fs::{PermissionsExt, symlink},
        path::PathBuf,
    };
    struct Scratch(PathBuf);
    impl Scratch {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!(
                "voice-api-roles-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&path).unwrap();
            let path = path.canonicalize().unwrap();
            Self(path)
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).unwrap();
        }
    }

    #[test]
    fn failed_writes_restore_taste_and_removes_only_new_empty_folder() {
        for failure in ["temporary", "taste", "map"] {
            for (folder_exists, taste_exists) in [(true, true), (true, false), (false, false)] {
                let scratch = Scratch::new();
                fs::write(scratch.0.join("facets.json"), b"old map").unwrap();
                if folder_exists {
                    fs::create_dir(scratch.0.join("facets")).unwrap();
                }
                if taste_exists {
                    fs::write(scratch.0.join("facets/planner.md"), b"old taste").unwrap();
                }
                let mut files = Files::open(&scratch.0).unwrap();
                files.fail_map_rename = failure == "map";
                files.fail_taste_temporary = failure == "temporary";
                files.fail_taste_rename = failure == "taste";
                assert!(
                    files
                        .write(b"new map", Some(("planner", "new taste")))
                        .is_err()
                );
                assert_eq!(fs::read(scratch.0.join("facets.json")).unwrap(), b"old map");
                if taste_exists {
                    assert_eq!(
                        fs::read(scratch.0.join("facets/planner.md")).unwrap(),
                        b"old taste"
                    );
                } else {
                    assert!(!scratch.0.join("facets/planner.md").exists());
                }
                assert_eq!(scratch.0.join("facets").exists(), folder_exists);
                if folder_exists {
                    assert_eq!(
                        fs::read_dir(scratch.0.join("facets")).unwrap().count(),
                        usize::from(taste_exists)
                    );
                }
                assert_eq!(
                    fs::read_dir(&scratch.0).unwrap().count(),
                    1 + usize::from(folder_exists)
                );
            }
        }
    }

    #[test]
    fn writes_private_files_and_reads_taste_with_metadata() {
        let scratch = Scratch::new();
        let files = Files::open(&scratch.0).unwrap();
        assert_eq!(files.read_map().unwrap(), None);
        files
            .write(b"{}\n", Some(("planner", "Choose the small scope.\n")))
            .unwrap();
        assert_eq!(files.read_map().unwrap(), Some(b"{}\n".to_vec()));
        let (bytes, metadata) = files.taste("planner").unwrap().unwrap();
        assert_eq!(bytes, b"Choose the small scope.\n");
        assert_eq!(metadata.len(), 24);
        for path in ["facets.json", "facets/planner.md"] {
            assert_eq!(
                fs::metadata(scratch.0.join(path))
                    .unwrap()
                    .permissions()
                    .mode()
                    & 0o777,
                0o600
            );
        }
        assert_eq!(
            fs::metadata(scratch.0.join("facets"))
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o700
        );
    }

    #[test]
    fn refuses_links_and_nonregular_destinations_without_writing() {
        for kind in ["facets.json", "facets", "facets/planner.md"] {
            let scratch = Scratch::new();
            let outside = scratch.0.join("outside");
            fs::create_dir(&outside).unwrap();
            fs::write(outside.join("keep"), b"unchanged").unwrap();
            if kind.contains('/') {
                fs::create_dir(scratch.0.join("facets")).unwrap();
            }
            let target = if kind == "facets" {
                outside.clone()
            } else {
                outside.join("keep")
            };
            symlink(target, scratch.0.join(kind)).unwrap();
            let files = Files::open(&scratch.0).unwrap();
            assert!(
                files
                    .write(b"new map", Some(("planner", "new taste")))
                    .is_err(),
                "{kind}"
            );
            assert_eq!(fs::read(outside.join("keep")).unwrap(), b"unchanged");
            if kind == "facets.json" {
                assert!(files.read_map().is_err());
            } else {
                assert!(files.validate_tastes(&["planner".into()]).is_err());
            }
        }
        let scratch = Scratch::new();
        fs::create_dir(scratch.0.join("facets.json")).unwrap();
        let files = Files::open(&scratch.0).unwrap();
        assert!(files.read_map().is_err());
        assert!(files.write(b"new", None).is_err());
    }

    #[test]
    fn taste_is_bounded_and_ids_cannot_escape() {
        let scratch = Scratch::new();
        let files = Files::open(&scratch.0).unwrap();
        files
            .write(b"{}", Some(("planner", &"x".repeat(65536))))
            .unwrap();
        assert_eq!(files.taste("planner").unwrap().unwrap().0.len(), 65536);
        fs::write(scratch.0.join("facets/planner.md"), vec![b'x'; 65537]).unwrap();
        assert!(files.taste("planner").is_err());
        for id in ["../outside", "", "Upper", "1bad", "a/b", "a\0b"] {
            assert!(files.taste(id).is_err(), "{id:?}");
            assert!(files.write(b"new", Some((id, "text"))).is_err(), "{id:?}");
        }
    }

    #[test]
    fn a_valid_save_can_replace_an_oversized_old_taste() {
        let scratch = Scratch::new();
        fs::create_dir(scratch.0.join("facets")).unwrap();
        fs::write(scratch.0.join("facets/planner.md"), vec![b'x'; 65537]).unwrap();
        let files = Files::open(&scratch.0).unwrap();
        files
            .write(b"new map", Some(("planner", "Small scope.")))
            .unwrap();
        assert_eq!(files.taste("planner").unwrap().unwrap().0, b"Small scope.");
        assert_eq!(files.read_map().unwrap().unwrap(), b"new map");
    }

    #[test]
    fn descriptor_keeps_the_resolved_member_when_its_path_is_replaced() {
        let scratch = Scratch::new();
        let original = scratch.0.join("member");
        let moved = scratch.0.join("moved");
        let replacement = scratch.0.join("replacement");
        fs::create_dir(&original).unwrap();
        fs::create_dir(&replacement).unwrap();
        let files = Files::open(&original).unwrap();
        fs::rename(&original, &moved).unwrap();
        symlink(&replacement, &original).unwrap();
        files.write(b"resolved", None).unwrap();
        assert_eq!(fs::read(moved.join("facets.json")).unwrap(), b"resolved");
        assert!(!replacement.join("facets.json").exists());
        assert!(Files::open(&original).is_err());
    }

    #[test]
    fn refuses_fifo_without_waiting_for_a_writer() {
        use std::os::unix::ffi::OsStrExt;
        let scratch = Scratch::new();
        let target = CString::new(scratch.0.join("facets.json").as_os_str().as_bytes()).unwrap();
        // SAFETY: target is a valid terminated path inside the test scratch directory.
        assert_eq!(unsafe { libc::mkfifo(target.as_ptr(), 0o600) }, 0);
        let files = Files::open(&scratch.0).unwrap();
        assert!(files.read_map().is_err());
        assert!(files.write(b"new", None).is_err());
    }
}
