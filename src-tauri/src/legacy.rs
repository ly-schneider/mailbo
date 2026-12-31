//! The app was called Stoke until December 2026. On the first start as Mailbo its files move
//! to the new names. Passwords follow in `mailbo_sync::Keychain`.

use std::io;
use std::path::{Path, PathBuf};

use crate::paths::Paths;

const IDENTIFIER: &str = "app.stokemail.desktop";
const DB: &str = "stoke.db";

/// The old folders beside the current ones, which are named after the bundle identifier.
pub struct StokeDirs {
    data: PathBuf,
    cache: PathBuf,
}

impl StokeDirs {
    pub fn beside(paths: &Paths) -> StokeDirs {
        StokeDirs {
            data: paths.data_dir.with_file_name(IDENTIFIER),
            cache: paths.cache_dir.with_file_name(IDENTIFIER),
        }
    }

    /// Renames instead of copying: a second database could send a queued mail twice. The
    /// database file goes last, so an interrupted move continues at the next start.
    pub fn move_to(&self, paths: &Paths) -> io::Result<bool> {
        let (old_db, new_db) = (self.data.join(DB), paths.db());
        if new_db.exists() || !old_db.exists() {
            return Ok(false);
        }
        std::fs::create_dir_all(&paths.data_dir)?;
        std::fs::create_dir_all(&paths.cache_dir)?;
        rename_if_present(&self.data.join("drafts"), &paths.drafts())?;
        for (old, new) in [
            (self.cache.join("attachments"), paths.attachments()),
            (self.cache.join("logos"), paths.logos()),
            (self.cache.join("outbox"), paths.cache_dir.join("outbox")),
        ] {
            if let Err(e) = rename_if_present(&old, &new) {
                tracing::warn!(error = %e, "cache folder not moved");
            }
        }
        for suffix in ["-wal", "-shm", ""] {
            rename_if_present(&with_suffix(&old_db, suffix), &with_suffix(&new_db, suffix))?;
        }
        Ok(true)
    }

    /// Old and new roots of the absolute paths stored in the database.
    pub fn roots<'a>(&'a self, paths: &'a Paths) -> [(&'a Path, &'a Path); 2] {
        [
            (&self.data, &paths.data_dir),
            (&self.cache, &paths.cache_dir),
        ]
    }
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    PathBuf::from(name)
}

fn rename_if_present(from: &Path, to: &Path) -> io::Result<()> {
    match std::fs::rename(from, to) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use mailbo_core::Store;
    use mailbo_core::types::{Actor, ComposeMode};

    use super::*;
    use crate::testutil::account_input;

    fn setup() -> (tempfile::TempDir, Paths, StokeDirs) {
        let root = tempfile::tempdir().unwrap();
        let paths = Paths::new(
            root.path().join("data/app.mailbo.desktop"),
            root.path().join("cache/app.mailbo.desktop"),
        );
        let old = StokeDirs::beside(&paths);
        for dir in [old.data.join("drafts/1"), old.cache.join("attachments")] {
            std::fs::create_dir_all(dir).unwrap();
        }
        (root, paths, old)
    }

    #[test]
    fn moves_the_database_with_its_uncheckpointed_writes() {
        let (_root, paths, old) = setup();
        std::fs::write(old.data.join("drafts/1/a.pdf"), b"a").unwrap();
        std::fs::write(old.cache.join("attachments/b.pdf"), b"b").unwrap();
        // Still open during the move, as by a `stoke mcp` process, so the WAL is not empty.
        let open = Store::open(old.data.join(DB)).unwrap();
        open.account_add(&account_input("mara@example.org"))
            .unwrap();
        assert!(old.data.join("stoke.db-wal").metadata().unwrap().len() > 0);

        assert!(old.move_to(&paths).unwrap());
        let store = Store::open(paths.db()).unwrap();
        assert_eq!(store.accounts_list().unwrap().len(), 1);
        store
            .draft_create(ComposeMode::New, None, None, Actor::User)
            .unwrap();
        assert!(paths.drafts().join("1/a.pdf").is_file());
        assert!(paths.attachments().join("b.pdf").is_file());
        assert!(!old.data.join(DB).exists());
        assert!(!old.move_to(&paths).unwrap(), "only once");
    }

    #[test]
    fn continues_an_interrupted_move() {
        let (_root, paths, old) = setup();
        std::fs::write(old.data.join(DB), b"db").unwrap();
        std::fs::create_dir_all(&paths.data_dir).unwrap();
        std::fs::write(with_suffix(&paths.db(), "-wal"), b"wal").unwrap();
        assert!(old.move_to(&paths).unwrap());
        assert_eq!(std::fs::read(paths.db()).unwrap(), b"db");
        assert_eq!(
            std::fs::read(with_suffix(&paths.db(), "-wal")).unwrap(),
            b"wal"
        );
    }

    #[test]
    fn never_replaces_a_mailbo_database() {
        let (_root, paths, old) = setup();
        std::fs::write(old.data.join(DB), b"old").unwrap();
        std::fs::create_dir_all(&paths.data_dir).unwrap();
        std::fs::write(paths.db(), b"new").unwrap();
        assert!(!old.move_to(&paths).unwrap());
        assert_eq!(std::fs::read(paths.db()).unwrap(), b"new");
        assert!(old.data.join(DB).exists());
    }
}
