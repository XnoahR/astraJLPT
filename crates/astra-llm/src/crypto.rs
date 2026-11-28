use std::path::Path;

use anyhow::{anyhow, Context};
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::{ChaCha20Poly1305, Key, Nonce};
use sha2::{Digest, Sha256};

/// Symmetric encryption for secrets stored in the database (ChaCha20-Poly1305).
#[derive(Clone)]
pub struct SecretBox {
    cipher: ChaCha20Poly1305,
}

impl SecretBox {
    /// Use `ASTRA_SECRET` when set; otherwise read or create `<data_dir>/secret.key`.
    pub fn load_or_create(passphrase: Option<&str>, data_dir: &Path) -> anyhow::Result<Self> {
        if let Some(p) = passphrase {
            return Ok(Self::from_passphrase(p));
        }
        let path = data_dir.join("secret.key");
        let encoded = match std::fs::read_to_string(&path) {
            Ok(s) => s.trim().to_owned(),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                let s = STANDARD.encode(rand::random::<[u8; 32]>());
                std::fs::write(&path, &s).with_context(|| format!("writing {}", path.display()))?;
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    // Best effort: filesystems such as NTFS mounts ignore Unix modes.
                    let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
                }
                tracing::info!("created {}; keep it with the database", path.display());
                s
            }
            Err(e) => return Err(e).with_context(|| format!("reading {}", path.display())),
        };
        let bytes = STANDARD.decode(&encoded).context("secret.key is not valid base64")?;
        let key: [u8; 32] = bytes.try_into().map_err(|_| anyhow!("secret.key must hold 32 bytes"))?;
        Ok(Self::from_key(key))
    }

    pub fn from_passphrase(passphrase: &str) -> Self {
        Self::from_key(Sha256::digest(passphrase.as_bytes()).into())
    }

    fn from_key(key: [u8; 32]) -> Self {
        Self { cipher: ChaCha20Poly1305::new(Key::from_slice(&key)) }
    }

    /// `base64(nonce || ciphertext)`
    pub fn encrypt(&self, plaintext: &str) -> String {
        let nonce: [u8; 12] = rand::random();
        let ciphertext = self
            .cipher
            .encrypt(Nonce::from_slice(&nonce), plaintext.as_bytes())
            .expect("ChaCha20-Poly1305 encryption cannot fail for in-memory input");
        let mut out = nonce.to_vec();
        out.extend_from_slice(&ciphertext);
        STANDARD.encode(out)
    }

    pub fn decrypt(&self, encoded: &str) -> anyhow::Result<String> {
        let raw = STANDARD.decode(encoded).context("stored secret is not valid base64")?;
        if raw.len() < 12 {
            return Err(anyhow!("stored secret is truncated"));
        }
        let (nonce, ciphertext) = raw.split_at(12);
        let plain = self
            .cipher
            .decrypt(Nonce::from_slice(nonce), ciphertext)
            .map_err(|_| anyhow!("cannot decrypt stored secret (was ASTRA_SECRET or secret.key changed?)"))?;
        String::from_utf8(plain).context("stored secret is not UTF-8")
    }
}

#[cfg(test)]
mod tests {
    use super::SecretBox;

    #[test]
    fn round_trip_and_wrong_key() {
        let a = SecretBox::from_passphrase("one");
        let sealed = a.encrypt("sk-test-123");
        assert_ne!(sealed, a.encrypt("sk-test-123"), "random nonce");
        assert_eq!(a.decrypt(&sealed).unwrap(), "sk-test-123");
        assert!(SecretBox::from_passphrase("two").decrypt(&sealed).is_err());
    }
}
