//! A random per-user key in the macOS Keychain protects the credential file (ADR 0102).
//! Keep each encrypted grant in the store's existing atomic write and revision protocol.
use super::Protect;
use ring::aead::{Aad, LessSafeKey, Nonce, UnboundKey, AES_256_GCM, NONCE_LEN};
use ring::rand::{SecureRandom, SystemRandom};
use security_framework::os::macos::keychain::SecKeychain;
use security_framework_sys::base::{errSecDuplicateItem, errSecItemNotFound};
use zeroize::Zeroizing;

const SERVICE: &str = "Ryuzi";
const ACCOUNT: &str = "credentials-v1";
const HEADER: &[u8] = b"ryuzi-keychain-v1\0";
const UNAVAILABLE: &str = "Could not access Ryuzi's key in the macOS Keychain. Unlock the keychain and allow access, then retry.";
const INVALID: &str = "Invalid protected credential or missing macOS Keychain key.";
const RANDOM: &str = "Could not generate random data for credential protection.";

#[derive(Clone, Default)]
pub struct Keychain {
    #[cfg(test)]
    file: Option<std::path::PathBuf>,
}

impl Keychain {
    fn keychain(&self) -> Result<SecKeychain, String> {
        #[cfg(test)]
        if let Some(path) = &self.file {
            return SecKeychain::open(path).map_err(|_| UNAVAILABLE.into());
        }
        #[cfg(feature = "testing")]
        if let Some(path) = std::env::var_os("RYUZI_TEST_KEYCHAIN") {
            return SecKeychain::open(path).map_err(|_| UNAVAILABLE.into());
        }
        SecKeychain::default().map_err(|_| UNAVAILABLE.into())
    }

    /// Never create a replacement while reading. If two profiles race to create the
    /// first key, the loser reads the winning key instead of overwriting it.
    fn key(&self, create: bool) -> Result<LessSafeKey, String> {
        let bind = |bytes: &[u8]| {
            UnboundKey::new(&AES_256_GCM, bytes)
                .map(LessSafeKey::new)
                .map_err(|_| INVALID.to_owned())
        };
        let store = self.keychain()?;
        let lookup = || store.find_generic_password(SERVICE, ACCOUNT);
        match lookup() {
            Ok((bytes, _)) => return bind(bytes.as_ref()),
            Err(e) if e.code() == errSecItemNotFound && create => {}
            Err(e) if e.code() == errSecItemNotFound => return Err(INVALID.into()),
            Err(_) => return Err(UNAVAILABLE.into()),
        }
        let mut bytes = Zeroizing::new([0u8; 32]);
        SystemRandom::new().fill(&mut *bytes).map_err(|_| RANDOM)?;
        match store.add_generic_password(SERVICE, ACCOUNT, &*bytes) {
            Ok(()) => bind(&*bytes),
            Err(e) if e.code() == errSecDuplicateItem => {
                let (existing, _) = lookup().map_err(|_| UNAVAILABLE)?;
                bind(existing.as_ref())
            }
            Err(_) => Err(UNAVAILABLE.into()),
        }
    }
}

impl Protect for Keychain {
    fn protect(&self, secret: &[u8], scope: &str) -> Result<Vec<u8>, String> {
        let key = self.key(true)?;
        let mut nonce = [0; NONCE_LEN];
        SystemRandom::new().fill(&mut nonce).map_err(|_| RANDOM)?;
        let mut sealed = secret.to_vec();
        key.seal_in_place_append_tag(
            Nonce::assume_unique_for_key(nonce),
            Aad::from(scope.as_bytes()),
            &mut sealed,
        )
        .map_err(|_| "Could not protect the credential.")?;
        Ok([HEADER, &nonce, &sealed].concat())
    }

    fn unprotect(&self, blob: &[u8], scope: &str) -> Result<Vec<u8>, String> {
        let body = blob.strip_prefix(HEADER).ok_or(INVALID)?;
        let (nonce, ciphertext) = body.split_at_checked(NONCE_LEN).ok_or(INVALID)?;
        let nonce = Nonce::try_assume_unique_for_key(nonce).map_err(|_| INVALID)?;
        let mut data = ciphertext.to_vec();
        let size = self
            .key(false)?
            .open_in_place(nonce, Aad::from(scope.as_bytes()), &mut data)
            .map_err(|_| INVALID)?
            .len();
        data.truncate(size);
        Ok(data)
    }
}

#[cfg(any(test, feature = "testing"))]
pub const TEST_KEYCHAIN: &str = "ryuzi-test.keychain-db";

/// A fresh keychain for an isolated synthetic profile. Never use the login keychain in tests.
#[cfg(any(test, feature = "testing"))]
pub struct TestKeychain(std::path::PathBuf);

#[cfg(any(test, feature = "testing"))]
impl TestKeychain {
    pub fn new(folder: &std::path::Path) -> Self {
        use security_framework::os::macos::keychain::CreateOptions;
        let file = folder.join(TEST_KEYCHAIN);
        let mut bytes = [0u8; 32];
        SystemRandom::new().fill(&mut bytes).unwrap();
        CreateOptions::new()
            .password(&super::to_hex(&bytes))
            .create(&file)
            .unwrap();
        Self(file)
    }

    #[cfg(test)]
    pub(super) fn protector(&self) -> Keychain {
        Keychain {
            file: Some(self.0.clone()),
        }
    }
}

#[cfg(any(test, feature = "testing"))]
impl Drop for TestKeychain {
    fn drop(&mut self) {
        // Remove the temporary keychain from the OS search list before deleting its directory.
        let result = std::process::Command::new("/usr/bin/security")
            .arg("delete-keychain")
            .arg(&self.0)
            .status();
        if !matches!(result, Ok(status) if status.success()) {
            let message = format!("Failed to delete the temporary Ryuzi keychain: {result:?}");
            if std::thread::panicking() {
                eprintln!("{message}");
            } else {
                panic!("{message}");
            }
        }
    }
}

#[test]
fn keychain_refuses_another_account_method_or_user_without_creating_a_key() {
    use crate::adapters::output::profile::tests::Scratch;
    let a = Scratch::new("first-keychain");
    let b = Scratch::new("second-keychain");
    let first = TestKeychain::new(&a.0);
    let other = TestKeychain::new(&b.0);
    let owner = first.protector();
    let scope = "ryuzi credential: openai:abc:plan";
    let secret = b"synthetic-subscription-token";
    let saved = owner.protect(secret, scope).unwrap();
    assert_ne!(owner.protect(secret, scope).unwrap(), saved);
    assert_eq!(owner.unprotect(&saved, scope).unwrap(), secret);
    for wrong in [
        "ryuzi credential: openai:abc",
        "ryuzi credential: openai:xyz:plan",
    ] {
        assert!(owner.unprotect(&saved, wrong).is_err());
    }
    let second = other.protector();
    assert!(second.unprotect(&saved, scope).is_err());
    assert!(
        matches!(second.keychain().unwrap().find_generic_password(SERVICE, ACCOUNT),
        Err(error) if error.code() == errSecItemNotFound)
    );
    second.protect(secret, scope).unwrap();
    assert!(second.unprotect(&saved, scope).is_err());
}

#[test]
fn an_invalid_keychain_item_is_never_replaced() {
    use crate::adapters::output::profile::tests::Scratch;
    let dir = Scratch::new("unusable-keychain");
    let test = TestKeychain::new(&dir.0);
    let protector = test.protector();
    let store = protector.keychain().unwrap();
    store
        .add_generic_password(SERVICE, ACCOUNT, b"invalid")
        .unwrap();
    assert!(protector.protect(b"synthetic", "scope").is_err());
    let (unchanged, _) = store.find_generic_password(SERVICE, ACCOUNT).unwrap();
    assert_eq!(unchanged.as_ref(), b"invalid");
}
