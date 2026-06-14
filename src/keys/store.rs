use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes256Gcm, Nonce};
use anyhow::Result;
use argon2::Argon2;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use zeroize::Zeroize;

use crate::errors::DeployError;

const SALT_LEN: usize = 16;
const NONCE_LEN: usize = 12;
const KEY_LEN: usize = 32;

#[derive(Serialize, Deserialize, Default)]
struct KeyStoreData {
    keys: HashMap<String, Vec<u8>>,
}

pub struct KeyStore {
    path: PathBuf,
    password: String,
    data: KeyStoreData,
}

impl KeyStore {
    pub fn open_or_create() -> Result<Self> {
        let path = Self::store_path()?;

        let password = Self::get_password()?;

        if path.exists() {
            let encrypted = std::fs::read(&path)?;
            let data = Self::decrypt(&encrypted, &password)?;
            Ok(Self {
                path,
                password,
                data,
            })
        } else {
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let store = Self {
                path,
                password,
                data: KeyStoreData::default(),
            };
            store.save()?;
            Ok(store)
        }
    }

    fn store_path() -> Result<PathBuf> {
        let home = dirs::home_dir()
            .ok_or_else(|| anyhow::anyhow!("Cannot determine home directory"))?;
        Ok(home.join(".deployer").join("keystore.enc"))
    }

    fn get_password() -> Result<String> {
        if let Ok(pw) = std::env::var("DEPLOYER_KEYSTORE_PASSWORD") {
            return Ok(pw);
        }
        let pw = dialoguer::Password::new()
            .with_prompt("Keystore password")
            .interact()?;
        Ok(pw)
    }

    fn derive_key(password: &str, salt: &[u8]) -> Result<[u8; KEY_LEN]> {
        let mut key = [0u8; KEY_LEN];
        Argon2::default()
            .hash_password_into(password.as_bytes(), salt, &mut key)
            .map_err(|_| anyhow::anyhow!("Key derivation failed"))?;
        Ok(key)
    }

    fn encrypt(data: &KeyStoreData, password: &str) -> Result<Vec<u8>> {
        let mut salt = [0u8; SALT_LEN];
        rand::thread_rng().fill_bytes(&mut salt);

        let mut nonce_bytes = [0u8; NONCE_LEN];
        rand::thread_rng().fill_bytes(&mut nonce_bytes);

        let mut key = Self::derive_key(password, &salt)?;
        let cipher = Aes256Gcm::new_from_slice(&key)
            .map_err(|_| anyhow::anyhow!("Failed to create cipher"))?;
        key.zeroize();

        let nonce = Nonce::from_slice(&nonce_bytes);
        let plaintext = serde_json::to_vec(data)?;
        let ciphertext = cipher
            .encrypt(nonce, plaintext.as_ref())
            .map_err(|_| anyhow::anyhow!("Encryption failed"))?;

        let mut output = Vec::with_capacity(1 + SALT_LEN + NONCE_LEN + ciphertext.len());
        output.push(1); // version byte
        output.extend_from_slice(&salt);
        output.extend_from_slice(&nonce_bytes);
        output.extend_from_slice(&ciphertext);

        Ok(output)
    }

    fn decrypt(encrypted: &[u8], password: &str) -> Result<KeyStoreData> {
        if encrypted.len() < 1 + SALT_LEN + NONCE_LEN + 16 {
            return Err(DeployError::KeystoreDecryptFailed.into());
        }

        let _version = encrypted[0];
        let salt = &encrypted[1..1 + SALT_LEN];
        let nonce_bytes = &encrypted[1 + SALT_LEN..1 + SALT_LEN + NONCE_LEN];
        let ciphertext = &encrypted[1 + SALT_LEN + NONCE_LEN..];

        let mut key = Self::derive_key(password, salt)?;
        let cipher = Aes256Gcm::new_from_slice(&key)
            .map_err(|_| anyhow::anyhow!("Failed to create cipher"))?;
        key.zeroize();

        let nonce = Nonce::from_slice(nonce_bytes);
        let plaintext = cipher
            .decrypt(nonce, ciphertext)
            .map_err(|_| DeployError::KeystoreDecryptFailed)?;

        let data: KeyStoreData = serde_json::from_slice(&plaintext)?;
        Ok(data)
    }

    fn save(&self) -> Result<()> {
        let encrypted = Self::encrypt(&self.data, &self.password)?;
        std::fs::write(&self.path, encrypted)?;
        Ok(())
    }

    pub fn add(&mut self, name: &str, data: &[u8]) -> Result<()> {
        self.data.keys.insert(name.to_string(), data.to_vec());
        self.save()
    }

    pub fn remove(&mut self, name: &str) -> Result<()> {
        if self.data.keys.remove(name).is_none() {
            return Err(DeployError::KeyNotFound {
                name: name.to_string(),
            }
            .into());
        }
        self.save()
    }

    pub fn get(&self, name: &str) -> Result<Vec<u8>> {
        self.data
            .keys
            .get(name)
            .cloned()
            .ok_or_else(|| {
                DeployError::KeyNotFound {
                    name: name.to_string(),
                }
                .into()
            })
    }

    pub fn list(&self) -> Vec<&String> {
        self.data.keys.keys().collect()
    }

    pub fn rekey(&mut self, new_password: &str) -> Result<()> {
        self.password = new_password.to_string();
        self.save()
    }
}

impl Drop for KeyStore {
    fn drop(&mut self) {
        self.password.zeroize();
        for value in self.data.keys.values_mut() {
            value.zeroize();
        }
    }
}
