use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::error::{AppError, AppResult};

// Not the old "gemini.key": a Google key must never be sent to DeepSeek.
const FILE_NAME: &str = "deepseek.key";

pub fn key_path(data_dir: &Path) -> PathBuf {
    data_dir.join(FILE_NAME)
}

pub fn get(data_dir: &Path) -> Option<String> {
    let value = fs::read_to_string(key_path(data_dir)).ok()?;
    let trimmed = value.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

pub fn save(data_dir: &Path, key: &str) -> AppResult<()> {
    fs::create_dir_all(data_dir)?;
    let path = key_path(data_dir);

    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options
        .open(&path)
        .map_err(|error| AppError::Message(format!("Could not write the key file: {error}")))?;
    file.write_all(key.trim().as_bytes())
        .map_err(|error| AppError::Message(format!("Could not write the key file: {error}")))?;
    file.sync_all().ok();

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600))
            .map_err(|error| AppError::Message(format!("Could not protect the key file: {error}")))?;
    }

    Ok(())
}

pub fn delete(data_dir: &Path) -> AppResult<()> {
    match fs::remove_file(key_path(data_dir)) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(AppError::Message(format!(
            "Could not remove the key file: {error}"
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stores_reads_and_removes_a_private_key_file() {
        let dir = std::env::temp_dir().join(format!("councils-secret-{}", uuid::Uuid::new_v4()));
        assert!(get(&dir).is_none());
        save(&dir, " test-key \n").expect("save");
        assert_eq!(get(&dir).as_deref(), Some("test-key"));

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(key_path(&dir)).expect("metadata").permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
        }

        delete(&dir).expect("delete");
        assert!(get(&dir).is_none());
        let _ = fs::remove_dir_all(dir);
    }
}
