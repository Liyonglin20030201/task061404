pub mod agent;
pub mod store;

use anyhow::Result;
use std::path::Path;

use store::KeyStore;

pub async fn add_key(name: &str, file: Option<&Path>) -> Result<()> {
    let mut ks = KeyStore::open_or_create()?;

    let data = if let Some(path) = file {
        std::fs::read(path)?
    } else {
        let input = dialoguer::Password::new()
            .with_prompt("Enter secret value")
            .interact()?;
        input.into_bytes()
    };

    ks.add(name, &data)?;
    println!("Key '{}' added to keystore.", name);
    Ok(())
}

pub async fn remove_key(name: &str) -> Result<()> {
    let mut ks = KeyStore::open_or_create()?;
    ks.remove(name)?;
    println!("Key '{}' removed from keystore.", name);
    Ok(())
}

pub async fn list_keys() -> Result<()> {
    let ks = KeyStore::open_or_create()?;
    let names = ks.list();
    if names.is_empty() {
        println!("No keys stored.");
    } else {
        println!("Stored keys:");
        for name in names {
            println!("  - {}", name);
        }
    }
    Ok(())
}

pub async fn rekey() -> Result<()> {
    let mut ks = KeyStore::open_or_create()?;
    let new_password = dialoguer::Password::new()
        .with_prompt("Enter new master password")
        .with_confirmation("Confirm new master password", "Passwords don't match")
        .interact()?;
    ks.rekey(&new_password)?;
    println!("Keystore re-encrypted with new password.");
    Ok(())
}

pub fn get_key_data(name: &str) -> Result<Vec<u8>> {
    let ks = KeyStore::open_or_create()?;
    ks.get(name)
}
