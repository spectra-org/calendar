//! Where an account's app password comes from: `password_file`, else
//! `password_command`, else the keyring (Secret Service, attributes
//! `service = "spectra"`, `account = <name>`). Never logged, never sent.
//! The machinery is shared with music in `spectra-secret`.

use std::sync::Arc;

pub use spectra_secret::{FakeStore, Keyring, PasswordError, SERVICE, SecretError, SecretStore};

use crate::config::Account;

/// The keyring as the calendar labels its items ("Spectra calendar: <name>").
pub fn keyring() -> Keyring {
    Keyring::session("Spectra calendar")
}

/// Order: `password_file`, `password_command`, keyring.
pub async fn password(a: &Account, store: &Arc<dyn SecretStore>) -> Result<String, PasswordError> {
    spectra_secret::resolve(
        a.password_file.as_deref(),
        a.password_command.as_deref(),
        &a.name,
        store,
    )
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn account(extra: &str) -> Account {
        toml::from_str(&format!(
            "name = \"cloud\"\nurl = \"https://x.invalid\"\n{extra}"
        ))
        .unwrap()
    }

    fn store(with: Option<&str>) -> Arc<dyn SecretStore> {
        let s = FakeStore::default();
        if let Some(p) = with {
            s.items.lock().unwrap().insert("cloud".into(), p.into());
        }
        Arc::new(s)
    }

    #[spectra_rt::test]
    async fn file_wins_and_is_trimmed() {
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("pw");
        std::fs::write(&f, "  from-file\n").unwrap();
        let a = account(&format!(
            "password_file = {:?}\npassword_command = \"echo from-command\"",
            f.display().to_string()
        ));
        assert_eq!(password(&a, &store(Some("kr"))).await.unwrap(), "from-file");
        let missing = account("password_file = \"/nonexistent/spectra-test\"");
        assert_eq!(
            password(&missing, &store(Some("kr"))).await.unwrap_err(),
            PasswordError::File(std::io::ErrorKind::NotFound)
        );
    }

    #[spectra_rt::test]
    async fn command_before_keyring() {
        let a = account("password_command = \"printf 'from command\\\\n'\"");
        assert_eq!(
            password(&a, &store(Some("kr"))).await.unwrap(),
            "from command"
        );
        let failing = account("password_command = \"echo leaked >&2; exit 3\"");
        assert_eq!(
            password(&failing, &store(None)).await.unwrap_err(),
            PasswordError::Command("exit status 3".into())
        );
    }

    #[spectra_rt::test]
    async fn keyring_last() {
        let a = account("");
        assert_eq!(password(&a, &store(Some("kr"))).await.unwrap(), "kr");
        assert_eq!(
            password(&a, &store(None)).await.unwrap_err(),
            PasswordError::Missing
        );
        let locked: Arc<dyn SecretStore> = Arc::new(FakeStore {
            fail: Some(SecretError::Locked),
            ..Default::default()
        });
        let e = password(&a, &locked).await.unwrap_err();
        assert_eq!(e.kind(), "keyring_locked");
        assert_eq!(
            password(&a, &store(Some(""))).await.unwrap_err(),
            PasswordError::Empty
        );
    }

    #[test]
    fn errors_name_no_secret() {
        let e = PasswordError::Command("exit status 1".into()).to_string();
        assert_eq!(e, "password_command failed (exit status 1)");
    }
}
