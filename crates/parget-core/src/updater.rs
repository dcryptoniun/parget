//! Runtime auto-updater manifest verification (Ed25519 + SHA-256) and rollback tracker.
//!
//! Note: This verifies **runtime update manifests** inside Parget itself and does NOT
//! perform Windows CI code-signing automation.

use crate::error::{PargetError, Result};
use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::cmp::Ordering;
use std::fs;
use std::path::Path;

/// Release channel for the built-in updater.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum UpdateChannel {
    /// Stable releases.
    #[default]
    Stable,
    /// Nightly preview builds.
    Nightly,
}

/// Downloadable release artifact descriptor.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateArtifact {
    /// Target architecture (e.g., `x86_64-pc-windows-msvc`, `aarch64-pc-windows-msvc`).
    pub target: String,
    /// Archive or installer filename.
    pub filename: String,
    /// Download URL.
    pub url: String,
    /// Lowercase hex SHA-256 digest of the artifact bytes.
    pub sha256: String,
    /// Artifact size in bytes.
    pub size_bytes: u64,
}

/// Signed JSON update manifest (`update-manifest.json`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateManifest {
    /// Channel this manifest applies to.
    pub channel: UpdateChannel,
    /// Semantic version (e.g., `0.2.0`).
    pub version: String,
    /// Release notes / changelog excerpt.
    pub notes: String,
    /// ISO-8601 publication timestamp.
    pub published_at: String,
    /// Available artifacts.
    pub artifacts: Vec<UpdateArtifact>,
    /// Hex-encoded Ed25519 signature over [`UpdateManifest::canonical_payload`].
    #[serde(default)]
    pub signature_hex: String,
}

impl UpdateManifest {
    /// Canonical deterministic byte representation covered by the Ed25519 signature.
    pub fn canonical_payload(&self) -> Result<Vec<u8>> {
        let mut unsigned = self.clone();
        unsigned.signature_hex.clear();
        Ok(serde_json::to_vec(&unsigned)?)
    }
}

/// Signs an [`UpdateManifest`] with an Ed25519 signing key.
pub fn sign_manifest(manifest: &mut UpdateManifest, signing_key: &SigningKey) -> Result<()> {
    let payload = manifest.canonical_payload()?;
    let sig: Signature = signing_key.sign(&payload);
    manifest.signature_hex = hex::encode(sig.to_bytes());
    Ok(())
}

/// Verifies an [`UpdateManifest`]'s Ed25519 signature against a trusted public key (hex).
pub fn verify_manifest_signature(manifest: &UpdateManifest, public_key_hex: &str) -> Result<()> {
    let pk_bytes = hex::decode(public_key_hex.trim())
        .map_err(|e| PargetError::VerificationFailed(format!("invalid public key hex: {e}")))?;
    let pk_arr: [u8; 32] = pk_bytes
        .try_into()
        .map_err(|_| PargetError::VerificationFailed("public key must be 32 bytes".to_string()))?;
    let verifying_key = VerifyingKey::from_bytes(&pk_arr)
        .map_err(|e| PargetError::VerificationFailed(format!("invalid Ed25519 key: {e}")))?;

    let sig_bytes = hex::decode(manifest.signature_hex.trim())
        .map_err(|e| PargetError::VerificationFailed(format!("invalid signature hex: {e}")))?;
    let sig_arr: [u8; 64] = sig_bytes
        .try_into()
        .map_err(|_| PargetError::VerificationFailed("signature must be 64 bytes".to_string()))?;
    let signature = Signature::from_bytes(&sig_arr);

    let payload = manifest.canonical_payload()?;
    verifying_key
        .verify(&payload, &signature)
        .map_err(|e| PargetError::VerificationFailed(format!("signature mismatch: {e}")))
}

/// Verifies artifact bytes against an expected lowercase hex SHA-256 digest.
pub fn verify_artifact_sha256(bytes: &[u8], expected_hex: &str) -> Result<()> {
    let digest = hex::encode(Sha256::digest(bytes));
    if digest.eq_ignore_ascii_case(expected_hex.trim()) {
        Ok(())
    } else {
        Err(PargetError::VerificationFailed(format!(
            "SHA-256 mismatch: expected {}, got {digest}",
            expected_hex.trim()
        )))
    }
}

/// Compares two semantic version strings (`MAJOR.MINOR.PATCH[-pre]`).
pub fn compare_versions(a: &str, b: &str) -> Result<Ordering> {
    let pa = parse_semver(a)?;
    let pb = parse_semver(b)?;
    match pa.0.cmp(&pb.0) {
        Ordering::Equal => match (pa.1.as_deref(), pb.1.as_deref()) {
            (None, None) => Ok(Ordering::Equal),
            (None, Some(_)) => Ok(Ordering::Greater),
            (Some(_), None) => Ok(Ordering::Less),
            (Some(x), Some(y)) => Ok(x.cmp(y)),
        },
        ord => Ok(ord),
    }
}

fn parse_semver(input: &str) -> Result<((u64, u64, u64), Option<String>)> {
    let trimmed = input.trim().trim_start_matches('v');
    let (core, pre) = match trimmed.split_once('-') {
        Some((c, p)) => (c, Some(p.to_string())),
        None => (trimmed, None),
    };
    let mut parts = core.split('.');
    let major = parts
        .next()
        .ok_or_else(|| PargetError::InvalidVersion(input.to_string()))?
        .parse::<u64>()
        .map_err(|_| PargetError::InvalidVersion(input.to_string()))?;
    let minor = parts
        .next()
        .unwrap_or("0")
        .parse::<u64>()
        .map_err(|_| PargetError::InvalidVersion(input.to_string()))?;
    let patch = parts
        .next()
        .unwrap_or("0")
        .parse::<u64>()
        .map_err(|_| PargetError::InvalidVersion(input.to_string()))?;
    Ok(((major, minor, patch), pre))
}

/// Persisted rollback state tracking whether a newly updated build booted cleanly.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct RollbackTracker {
    /// Previously known-good version.
    pub previous_version: Option<String>,
    /// Newly applied candidate version awaiting health confirmation.
    pub pending_version: Option<String>,
    /// Number of consecutive startup attempts without calling `mark_healthy`.
    pub boot_attempts: u32,
    /// Maximum attempts allowed before automatic rollback triggers.
    pub max_attempts: u32,
}

impl RollbackTracker {
    /// Creates a new tracker with default max attempts (3).
    #[must_use]
    pub fn new(current_version: &str) -> Self {
        Self {
            previous_version: Some(current_version.to_string()),
            pending_version: None,
            boot_attempts: 0,
            max_attempts: 3,
        }
    }

    /// Records a staged update candidate.
    pub fn begin_update(&mut self, from_version: &str, to_version: &str) {
        self.previous_version = Some(from_version.to_string());
        self.pending_version = Some(to_version.to_string());
        self.boot_attempts = 0;
    }

    /// Increments boot attempts and returns `Some(previous_version)` if rollback is required.
    pub fn record_boot(&mut self) -> Option<String> {
        self.pending_version.as_ref()?;
        self.boot_attempts = self.boot_attempts.saturating_add(1);
        if self.boot_attempts >= self.max_attempts.max(1) {
            self.pending_version = None;
            self.boot_attempts = 0;
            return self.previous_version.clone();
        }
        None
    }

    /// Confirms the updated version started cleanly.
    pub fn mark_healthy(&mut self, running_version: &str) {
        self.previous_version = Some(running_version.to_string());
        self.pending_version = None;
        self.boot_attempts = 0;
    }

    /// Saves tracker state to JSON.
    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(path, serde_json::to_string_pretty(self)?)?;
        Ok(())
    }

    /// Loads tracker state from JSON.
    pub fn load(path: &Path) -> Result<Self> {
        if !path.exists() {
            return Ok(Self::default());
        }
        let raw = fs::read_to_string(path)?;
        Ok(serde_json::from_str(&raw)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::rngs::OsRng;

    #[test]
    fn ed25519_manifest_sign_verify_and_tamper_detection() {
        let signing_key = SigningKey::generate(&mut OsRng);
        let pub_hex = hex::encode(signing_key.verifying_key().to_bytes());

        let mut manifest = UpdateManifest {
            channel: UpdateChannel::Stable,
            version: "0.2.0".to_string(),
            notes: "Performance release".to_string(),
            published_at: "2026-12-25T00:00:00Z".to_string(),
            artifacts: vec![UpdateArtifact {
                target: "x86_64-pc-windows-msvc".to_string(),
                filename: "Parget-Portable.zip".to_string(),
                url: "https://example.invalid/Parget-Portable.zip".to_string(),
                sha256: hex::encode(Sha256::digest(b"hello")),
                size_bytes: 5,
            }],
            signature_hex: String::new(),
        };

        sign_manifest(&mut manifest, &signing_key).expect("sign");
        assert!(verify_manifest_signature(&manifest, &pub_hex).is_ok());
        assert!(verify_artifact_sha256(b"hello", &manifest.artifacts[0].sha256).is_ok());

        manifest.version = "9.9.9".to_string();
        assert!(verify_manifest_signature(&manifest, &pub_hex).is_err());
    }

    #[test]
    fn rollback_triggers_after_failed_boots() {
        let mut tracker = RollbackTracker::new("0.1.0");
        tracker.begin_update("0.1.0", "0.2.0");
        assert_eq!(tracker.record_boot(), None);
        assert_eq!(tracker.record_boot(), None);
        assert_eq!(tracker.record_boot(), Some("0.1.0".to_string()));
    }

    #[test]
    fn semver_ordering() {
        assert_eq!(
            compare_versions("0.2.0", "0.1.9").expect("cmp"),
            Ordering::Greater
        );
        assert_eq!(
            compare_versions("1.0.0-rc1", "1.0.0").expect("cmp"),
            Ordering::Less
        );
        assert_eq!(
            compare_versions("v1.2.3", "1.2.3").expect("cmp"),
            Ordering::Equal
        );
    }
}
