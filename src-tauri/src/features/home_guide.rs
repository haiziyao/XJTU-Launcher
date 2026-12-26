//! Two independent, profile-local hints. No account or layout data is stored here.
use std::{fs, io, path::Path};

const INTRO: &str = "home-whiteboard-intro-v1.seen";
const RETURN: &str = "home-whiteboard-return-v1.seen";

#[derive(serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Mode {
    Classic,
    Spatial,
}

// Must run before accounts_path creates state/ on every startup, even without
// a signed-in account. Older versions did not record a last-run version.
pub(crate) fn initialize(home: &Path) -> io::Result<()> {
    for previous in ["state", "config.json", "storage.json", "cache"] {
        if home.join(previous).try_exists()? {
            return Ok(());
        }
    }
    // A clean install skips the upgrade announcement, including after a restart.
    claim(home, INTRO)?;
    Ok(())
}

pub(crate) fn take(home: &Path, mode: Mode) -> io::Result<bool> {
    // Opening an already selected board also retires the invitation to try it.
    let intro = claim(home, INTRO)?;
    match mode {
        Mode::Classic => Ok(intro),
        Mode::Spatial => claim(home, RETURN),
    }
}

fn claim(home: &Path, marker: &str) -> io::Result<bool> {
    let dir = home.join("state");
    fs::create_dir_all(&dir)?;
    match fs::File::create_new(dir.join(marker)) {
        Ok(_) => Ok(true),
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => Ok(false),
        Err(error) => Err(error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Mode::*;

    #[test]
    fn fresh_install_only_teaches_how_to_return() -> io::Result<()> {
        let home = tempfile::tempdir()?;
        initialize(home.path())?;
        assert!(!take(home.path(), Classic)?);
        initialize(home.path())?;
        assert!(!take(home.path(), Classic)?);
        assert!(take(home.path(), Spatial)?);
        assert!(!take(home.path(), Spatial)?);
        Ok(())
    }

    #[test]
    fn upgrades_see_each_hint_once_across_restarts() -> io::Result<()> {
        let home = tempfile::tempdir()?;
        fs::create_dir(home.path().join("state"))?;
        initialize(home.path())?;
        assert!(take(home.path(), Classic)?);
        initialize(home.path())?;
        assert!(!take(home.path(), Classic)?);
        assert!(take(home.path(), Spatial)?);
        initialize(home.path())?;
        assert!(!take(home.path(), Spatial)?);
        assert!(!take(home.path(), Classic)?);
        Ok(())
    }

    #[test]
    fn existing_board_choice_skips_the_invitation_on_return() -> io::Result<()> {
        let home = tempfile::tempdir()?;
        fs::write(home.path().join("config.json"), b"{}")?;
        initialize(home.path())?;
        assert!(take(home.path(), Spatial)?);
        assert!(!take(home.path(), Classic)?);
        Ok(())
    }

    #[test]
    fn invalid_state_path_reports_an_error_and_preserves_the_file() -> io::Result<()> {
        let home = tempfile::tempdir()?;
        let path = home.path().join("state");
        fs::write(&path, b"existing file")?;
        assert!(take(home.path(), Classic).is_err());
        assert_eq!(fs::read(path)?, b"existing file");
        Ok(())
    }
}
