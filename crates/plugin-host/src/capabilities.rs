//! Explicit capability permission enforcement for sandboxed `.pgplug` plugins.

use parget_core::Capability;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// Set of capabilities explicitly approved by the user for a plugin.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CapabilityGrantSet {
    grants: HashSet<Capability>,
}

impl FromIterator<Capability> for CapabilityGrantSet {
    fn from_iter<T: IntoIterator<Item = Capability>>(caps: T) -> Self {
        Self {
            grants: caps.into_iter().collect(),
        }
    }
}

impl CapabilityGrantSet {
    /// Grants a single capability.
    pub fn grant(&mut self, cap: Capability) {
        self.grants.insert(cap);
    }

    /// Revokes a capability.
    pub fn revoke(&mut self, cap: &Capability) {
        self.grants.remove(cap);
    }

    /// Returns `true` if `ReadSensors` is granted.
    #[must_use]
    pub fn can_read_sensors(&self) -> bool {
        self.grants.contains(&Capability::ReadSensors)
    }

    /// Returns `true` if `AudioFft` is granted.
    #[must_use]
    pub fn can_read_audio_fft(&self) -> bool {
        self.grants.contains(&Capability::AudioFft)
    }

    /// Returns `true` if `MediaControl` is granted.
    #[must_use]
    pub fn can_control_media(&self) -> bool {
        self.grants.contains(&Capability::MediaControl)
    }

    /// Returns `true` if HTTP GET is permitted for `domain`.
    #[must_use]
    pub fn can_http_get(&self, domain: &str) -> bool {
        self.grants.iter().any(|c| match c {
            Capability::HttpGet(allowed) => domain_matches(allowed, domain),
            _ => false,
        })
    }

    /// Returns all granted capabilities.
    #[must_use]
    pub fn all(&self) -> Vec<Capability> {
        self.grants.iter().cloned().collect()
    }
}

/// Checks exact or subdomain match (e.g., `api.example.com` matches `example.com`).
#[must_use]
pub fn domain_matches(allowed: &str, requested: &str) -> bool {
    let a = allowed.trim().to_ascii_lowercase();
    let r = requested.trim().to_ascii_lowercase();
    if a.is_empty() || r.is_empty() {
        return false;
    }
    r == a || r.ends_with(&format!(".{a}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enforces_http_domain_scope() {
        let grants = CapabilityGrantSet::from_iter([
            Capability::ReadSensors,
            Capability::HttpGet("weather.example".to_string()),
        ]);
        assert!(grants.can_read_sensors());
        assert!(!grants.can_read_audio_fft());
        assert!(grants.can_http_get("weather.example"));
        assert!(grants.can_http_get("api.weather.example"));
        assert!(!grants.can_http_get("evil.example"));
    }
}
