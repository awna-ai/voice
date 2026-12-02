use crate::{secret::Secret, text};
use awna_keystore::{CredentialStore, Item};
use voice_core::error::{Error, Result};

pub trait TokenStore {
    fn load(&self) -> Result<Option<Secret>>;
    fn save(&self, token: &Secret) -> Result<()>;
    fn forget(&self) -> Result<()>;
}
pub const ACCOUNT: &str = "voice";
pub const MAX_TOKEN: usize = 1024;

pub fn storable(token: &Secret) -> bool {
    awna_keystore::storable(token, MAX_TOKEN)
}

fn label(service: &str) -> String {
    match service {
        "voice.github" => "Voice: GitHub sign-in".into(),
        "voice.claude-console" => "Voice: Claude Console key".into(),
        _ => format!("Voice: {service}"),
    }
}

pub struct Keychain {
    item: Item,
    store: Option<Box<dyn CredentialStore>>,
}
impl Keychain {
    pub fn github() -> Self {
        Self::with_service("voice.github").expect("the GitHub credential item is known valid")
    }
    pub fn with_service(service: &str) -> Result<Self> {
        Ok(Self {
            item: Item::new(service, ACCOUNT, &label(service)).map_err(mapped)?,
            store: None,
        })
    }
    pub fn over(service: &str, store: Box<dyn CredentialStore>) -> Result<Self> {
        let mut keychain = Self::with_service(service)?;
        keychain.store = Some(store);
        Ok(keychain)
    }
}
impl TokenStore for Keychain {
    fn load(&self) -> Result<Option<Secret>> {
        let token = match &self.store {
            Some(store) => store.find(&self.item),
            None => awna_keystore::system().map_err(mapped)?.find(&self.item),
        }
        .map_err(mapped)?;
        if token.as_ref().is_some_and(|token| !storable(token)) {
            return Err(mapped(awna_keystore::Error::NotStorable));
        }
        Ok(token)
    }
    fn save(&self, token: &Secret) -> Result<()> {
        if !storable(token) {
            return Err(mapped(awna_keystore::Error::NotStorable));
        }
        match &self.store {
            Some(store) => store.store(&self.item, token),
            None => awna_keystore::system()
                .map_err(mapped)?
                .store(&self.item, token),
        }
        .map_err(mapped)
    }
    fn forget(&self) -> Result<()> {
        match &self.store {
            Some(store) => store.delete(&self.item),
            None => awna_keystore::system().map_err(mapped)?.delete(&self.item),
        }
        .map_err(mapped)
    }
}

fn mapped(error: awna_keystore::Error) -> Error {
    Error::Invalid(
        match error {
            awna_keystore::Error::NoStore => text::NO_SAFE_STORE,
            _ => text::KEYCHAIN_FAILED,
        }
        .into(),
    )
}

pub struct MemoryStore(Keychain);
impl MemoryStore {
    pub fn new() -> Self {
        Self(
            Keychain::over("voice.github", Box::new(awna_keystore::MemoryStore::new()))
                .expect("the GitHub credential item is known valid"),
        )
    }
}
impl Default for MemoryStore {
    fn default() -> Self {
        Self::new()
    }
}
impl TokenStore for MemoryStore {
    fn load(&self) -> Result<Option<Secret>> {
        self.0.load()
    }
    fn save(&self, token: &Secret) -> Result<()> {
        self.0.save(token)
    }
    fn forget(&self) -> Result<()> {
        self.0.forget()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn github_item_has_exact_service_account_and_label() {
        let keychain = Keychain::github();
        assert_eq!(keychain.item.service(), "voice.github");
        assert_eq!(keychain.item.account(), "voice");
        assert_eq!(keychain.item.label(), "Voice: GitHub sign-in");
        assert!(keychain.store.is_none());
    }
}
