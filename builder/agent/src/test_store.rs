//! File-backed key storage only for fixture builds.
use voice_core::error::{Error, Result};
use voice_save::{keychain::TokenStore, secret::Secret};
fn invalid(message: &str) -> Error {
    Error::Invalid(message.into())
}

pub(crate) struct TestStore {
    pub path: std::path::PathBuf,
    pub unreadable: &'static str,
    pub not_kept: &'static str,
    pub not_forgotten: &'static str,
    pub max_bytes: u64,
}

impl TokenStore for TestStore {
    fn load(&self) -> Result<Option<Secret>> {
        use std::{fs::OpenOptions, io::Read, os::unix::fs::OpenOptionsExt};
        let file = match OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(&self.path)
        {
            Ok(file) => file,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(_) => return Err(invalid(self.unreadable)),
        };
        if !file
            .metadata()
            .map_err(|_| invalid(self.unreadable))?
            .is_file()
        {
            return Err(invalid(self.unreadable));
        }
        let mut value = String::new();
        let read = file.take(self.max_bytes + 1).read_to_string(&mut value);
        let key = Secret::new(value);
        read.map_err(|_| invalid(self.unreadable))?;
        Ok(Some(key))
    }

    fn save(&self, key: &Secret) -> Result<()> {
        use std::{
            fs::{self, OpenOptions},
            io::Write,
            os::unix::fs::{OpenOptionsExt, PermissionsExt},
        };
        let save = || -> std::io::Result<()> {
            let mut file = OpenOptions::new()
                .write(true)
                .create(true)
                .truncate(false)
                .mode(0o600)
                .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
                .open(&self.path)?;
            if !file.metadata()?.is_file() {
                return Err(std::io::Error::other("not a regular file"));
            }
            file.set_permissions(fs::Permissions::from_mode(0o600))?;
            file.set_len(0)?;
            file.write_all(key.expose().as_bytes())?;
            file.sync_all()
        };
        save().map_err(|_| invalid(self.not_kept))
    }

    fn forget(&self) -> Result<()> {
        match std::fs::remove_file(&self.path) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(_) => Err(invalid(self.not_forgotten)),
        }
    }
}
