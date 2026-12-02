use awna_keystore::{CredentialStore, Error, Item};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};
use voice_save::keychain::{Keychain, MemoryStore, TokenStore, storable};
use voice_save::{secret::Secret, text};

type Call = (&'static str, String, String, String);

#[derive(Clone, Default)]
struct RecordingStore {
    calls: Arc<Mutex<Vec<Call>>>,
    values: Arc<Mutex<HashMap<(String, String), String>>>,
    error: Option<Error>,
}
impl RecordingStore {
    fn record(&self, op: &'static str, item: &Item) -> Result<(), Error> {
        self.calls.lock().unwrap().push((
            op,
            item.service().into(),
            item.account().into(),
            item.label().into(),
        ));
        match &self.error {
            Some(error) => Err(error.clone()),
            None => Ok(()),
        }
    }
    fn put(&self, service: &str, value: String) {
        self.values
            .lock()
            .unwrap()
            .insert((service.into(), "voice".into()), value);
    }
    fn calls(&self) -> Vec<Call> {
        self.calls.lock().unwrap().clone()
    }
}
impl CredentialStore for RecordingStore {
    fn find(&self, item: &Item) -> Result<Option<awna_keystore::Secret>, Error> {
        self.record("find", item)?;
        Ok(self
            .values
            .lock()
            .unwrap()
            .get(&(item.service().into(), item.account().into()))
            .cloned()
            .map(awna_keystore::Secret::new))
    }
    fn exists(&self, item: &Item) -> Result<bool, Error> {
        self.record("exists", item)?;
        Ok(self
            .values
            .lock()
            .unwrap()
            .contains_key(&(item.service().into(), item.account().into())))
    }
    fn store(&self, item: &Item, value: &awna_keystore::Secret) -> Result<(), Error> {
        self.record("store", item)?;
        self.values.lock().unwrap().insert(
            (item.service().into(), item.account().into()),
            value.expose().into(),
        );
        Ok(())
    }
    fn delete(&self, item: &Item) -> Result<(), Error> {
        self.record("delete", item)?;
        self.values
            .lock()
            .unwrap()
            .remove(&(item.service().into(), item.account().into()));
        Ok(())
    }
}
fn call(op: &'static str, service: &str, label: &str) -> Call {
    (op, service.into(), "voice".into(), label.into())
}

#[test]
fn items_have_exact_service_account_and_label() {
    let _github = Keychain::github();
    for (service, label) in [
        ("voice.github", "Voice: GitHub sign-in"),
        ("voice.claude-console", "Voice: Claude Console key"),
        ("voice.test", "Voice: voice.test"),
    ] {
        assert!(Keychain::with_service(service).is_ok());
        let backing = RecordingStore::default();
        let store = Keychain::over(service, Box::new(backing.clone())).unwrap();
        assert!(store.load().unwrap().is_none());
        store.save(&Secret::new("invented-token".into())).unwrap();
        assert_eq!(store.load().unwrap().unwrap().expose(), "invented-token");
        store.forget().unwrap();
        assert_eq!(
            backing.calls(),
            [
                call("find", service, label),
                call("store", service, label),
                call("find", service, label),
                call("delete", service, label),
            ]
        );
    }
}

#[test]
fn service_and_label_boundaries() {
    for service in [
        "".into(),
        "Voice.github".into(),
        "voice github".into(),
        "s".repeat(64),
    ] {
        assert_eq!(
            Keychain::with_service(&service).err().unwrap().to_string(),
            text::KEYCHAIN_FAILED
        );
        let backing = RecordingStore::default();
        assert_eq!(
            Keychain::over(&service, Box::new(backing.clone()))
                .err()
                .unwrap()
                .to_string(),
            text::KEYCHAIN_FAILED
        );
        assert_eq!(backing.calls(), []);
    }
    let service = "s".repeat(57);
    assert!(Keychain::with_service(&service).is_ok());
    let backing = RecordingStore::default();
    let store = Keychain::over(&service, Box::new(backing.clone())).unwrap();
    store.forget().unwrap();
    assert_eq!(
        backing.calls(),
        [call("delete", &service, &format!("Voice: {service}"))]
    );
    assert_eq!(backing.calls()[0].3.len(), 64);
}

#[test]
fn save_validates_before_calling_store() {
    let backing = RecordingStore::default();
    let store = Keychain::over("voice.github", Box::new(backing.clone())).unwrap();
    for value in ["".into(), "invented token".into(), "a".repeat(1025)] {
        assert_eq!(
            store.save(&Secret::new(value)).unwrap_err().to_string(),
            text::KEYCHAIN_FAILED
        );
        assert_eq!(backing.calls(), []);
    }
    let value = "a".repeat(1024);
    store.save(&Secret::new(value.clone())).unwrap();
    assert_eq!(
        backing.calls(),
        [call("store", "voice.github", "Voice: GitHub sign-in")]
    );
    assert_eq!(
        backing
            .values
            .lock()
            .unwrap()
            .get(&("voice.github".into(), "voice".into())),
        Some(&value)
    );
}

#[test]
fn load_checks_values_put_there_by_another_program() {
    let backing = RecordingStore::default();
    let store = Keychain::over("voice.github", Box::new(backing.clone())).unwrap();
    assert!(store.load().unwrap().is_none());
    backing.put("voice.github", "invented-token".into());
    assert_eq!(store.load().unwrap().unwrap().expose(), "invented-token");
    for value in ["".into(), "a".repeat(1025), "invented token".into()] {
        backing.put("voice.github", value);
        assert_eq!(store.load().unwrap_err().to_string(), text::KEYCHAIN_FAILED);
    }
    assert_eq!(
        backing.calls(),
        vec![call("find", "voice.github", "Voice: GitHub sign-in"); 5]
    );
}

#[test]
fn forget_deletes_once_even_when_missing() {
    let backing = RecordingStore::default();
    let store = Keychain::over("voice.github", Box::new(backing.clone())).unwrap();
    store.forget().unwrap();
    assert_eq!(
        backing.calls(),
        [call("delete", "voice.github", "Voice: GitHub sign-in")]
    );
}

#[test]
fn errors_are_mapped_without_exposing_values() {
    for (error, message) in [
        (Error::NoStore, text::NO_SAFE_STORE),
        (
            Error::ReadBack {
                item: "invented-token".into(),
            },
            text::KEYCHAIN_FAILED,
        ),
        (
            Error::Unreadable {
                item: "invented-token".into(),
            },
            text::KEYCHAIN_FAILED,
        ),
        (
            Error::Failed {
                item: "invented-token".into(),
                op: "store",
                why: "invented-token".into(),
            },
            text::KEYCHAIN_FAILED,
        ),
        (Error::InvalidItem, text::KEYCHAIN_FAILED),
        (Error::NotStorable, text::KEYCHAIN_FAILED),
    ] {
        let backing = RecordingStore {
            error: Some(error),
            ..Default::default()
        };
        let store = Keychain::over("voice.github", Box::new(backing.clone())).unwrap();
        for error in [
            store.load().unwrap_err(),
            store
                .save(&Secret::new("invented-token".into()))
                .unwrap_err(),
            store.forget().unwrap_err(),
        ] {
            assert_eq!(error.to_string(), message);
            assert_eq!(format!("{error:?}"), format!("Invalid({message:?})"));
            assert!(!error.to_string().contains("invented-token"));
            assert!(!format!("{error:?}").contains("invented-token"));
        }
        assert_eq!(
            backing.calls(),
            [
                call("find", "voice.github", "Voice: GitHub sign-in"),
                call("store", "voice.github", "Voice: GitHub sign-in"),
                call("delete", "voice.github", "Voice: GitHub sign-in"),
            ]
        );
    }
}

#[test]
fn memory_round_trip_replace_and_forget() {
    let store = MemoryStore::new();
    assert!(store.load().unwrap().is_none());
    store.save(&Secret::new("invented-first".into())).unwrap();
    let first = store.load().unwrap().unwrap();
    store.save(&Secret::new("invented-second".into())).unwrap();
    assert_eq!(first.expose(), "invented-first");
    assert_eq!(store.load().unwrap().unwrap().expose(), "invented-second");
    store.forget().unwrap();
    assert!(store.load().unwrap().is_none());
    store.forget().unwrap();
    assert_eq!(
        store
            .save(&Secret::new("invented token".into()))
            .unwrap_err()
            .to_string(),
        text::KEYCHAIN_FAILED
    );
    assert!(store.load().unwrap().is_none());
    assert!(MemoryStore::default().load().unwrap().is_none());
}

#[test]
fn storable_accepts_alphabet_and_length_boundaries() {
    for value in ["a".into(), "AZaz09._~:+/=-".into(), "a".repeat(1024)] {
        assert!(storable(&Secret::new(value)));
    }
}

#[test]
fn storable_refuses_unsafe_values() {
    for value in [
        "".into(),
        "a".repeat(1025),
        "a b".into(),
        "a\"b".into(),
        "a\\b".into(),
        "a\nb".into(),
        "a\rb".into(),
        "a\0b".into(),
        "é".into(),
    ] {
        assert!(!storable(&Secret::new(value)));
    }
}

#[test]
#[cfg(target_os = "macos")]
#[ignore = "writes to this computer's live password store; run by hand"]
fn live_keychain_round_trip() {
    let store = Keychain::with_service("voice.test-live").unwrap();
    store
        .save(&Secret::new("invented-live-test".into()))
        .unwrap();
    let loaded = store.load();
    store.forget().unwrap();
    assert_eq!(loaded.unwrap().unwrap().expose(), "invented-live-test");
    assert!(store.load().unwrap().is_none());
}
