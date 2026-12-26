use anyhow::{Context, Result};
use keyring::Entry;

const SERVICE_NAME: &str = "com.aipulse.desktop";
const LLM_API_KEY_ACCOUNT: &str = "llm_api_key";

pub fn save_llm_api_key(api_key: &str) -> Result<()> {
    let trimmed = api_key.trim();
    let entry = Entry::new(SERVICE_NAME, LLM_API_KEY_ACCOUNT)
        .context("Failed to initialize Windows Credential Manager entry")?;
    if trimmed.is_empty() {
        let _ = entry.delete_credential();
        return Ok(());
    }
    entry
        .set_password(trimmed)
        .context("Failed to save API key to Windows Credential Manager")?;
    Ok(())
}

pub fn load_llm_api_key() -> Result<Option<String>> {
    let entry = Entry::new(SERVICE_NAME, LLM_API_KEY_ACCOUNT)
        .context("Failed to initialize Windows Credential Manager entry")?;
    match entry.get_password() {
        Ok(secret) => {
            let trimmed = secret.trim().to_string();
            if trimmed.is_empty() {
                Ok(None)
            } else {
                Ok(Some(trimmed))
            }
        }
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(e) => Err(anyhow::anyhow!(
            "Failed to read API key from Windows Credential Manager: {}",
            e
        )),
    }
}

pub fn delete_llm_api_key() -> Result<()> {
    let entry = Entry::new(SERVICE_NAME, LLM_API_KEY_ACCOUNT)
        .context("Failed to initialize Windows Credential Manager entry")?;
    match entry.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(anyhow::anyhow!("Failed to delete API key: {}", e)),
    }
}

pub fn mask_api_key(key: &str) -> String {
    let chars: Vec<char> = key.chars().collect();
    if chars.len() <= 8 {
        return "****".to_string();
    }
    let prefix: String = chars.iter().take(4).collect();
    let suffix: String = chars.iter().rev().take(4).collect::<Vec<_>>().into_iter().rev().collect();
    format!("{}****{}", prefix, suffix)
}
