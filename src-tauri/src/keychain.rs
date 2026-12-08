use crate::error::AppResult;

const SERVICE: &str = "com.councils.desktop";
const ACCOUNT: &str = "gemini_api_key";

fn entry() -> AppResult<keyring::Entry> {
    Ok(keyring::Entry::new(SERVICE, ACCOUNT)?)
}

pub fn get() -> Option<String> {
    entry().ok()?.get_password().ok().filter(|key| !key.trim().is_empty())
}

pub fn save(key: &str) -> AppResult<()> {
    entry()?.set_password(key)?;
    Ok(())
}

pub fn delete() -> AppResult<()> {
    match entry()?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(error) => Err(error.into()),
    }
}
