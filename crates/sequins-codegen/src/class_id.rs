// class_id.rs — deterministic VST3 class ID generation from plugin name.
//
// VST3 requires a stable 16-byte class ID (like a UUID) for each plugin.
// It MUST NOT be random — it must be derived deterministically from the plugin
// name so that the same plugin always produces the same ID regardless of when
// it is built or on which machine.
//
// Implementation: two FNV-1a (FnvHasher) passes over the name string, filling
// 8 bytes each. FNV-1a produces the same hash values across all Rust toolchain
// versions and platforms, unlike std::DefaultHasher which is explicitly NOT
// guaranteed to be stable (its implementation may change between Rust releases).
//
// Phase 3 upgrade: switched from DefaultHasher to FnvHasher for toolchain stability.
// The hash values changed from Phase 2 — this is expected and intentional.
// Any existing deployed plugins will need to update their class IDs once
// (a one-time breaking change). After this, the IDs are permanently stable.

use fnv::FnvHasher;
use std::hash::{Hash, Hasher};

/// Generate a deterministic 16-byte VST3 class ID from the plugin name.
///
/// The same name always produces the same ID, on any machine, with any Rust
/// toolchain version. Different names produce different IDs with negligible
/// collision probability.
///
/// Uses two separate FnvHasher passes:
///   - Pass 1: fnv_hash(name) → first 8 bytes
///   - Pass 2: fnv_hash("{name}_2") → last 8 bytes (salt reduces correlation)
///
/// # Example
/// ```
/// # use sequins_codegen::class_id::plugin_class_id;
/// let id = plugin_class_id("GainPlugin");
/// assert_eq!(id.len(), 16);
/// let id2 = plugin_class_id("GainPlugin");
/// assert_eq!(id, id2); // deterministic
/// ```
pub fn plugin_class_id(name: &str) -> [u8; 16] {
    // First 8 bytes: FNV-1a hash of the name itself.
    let mut hasher1 = FnvHasher::default();
    name.hash(&mut hasher1);
    let h1 = hasher1.finish();

    // Last 8 bytes: FNV-1a hash of a salted variant to reduce correlation.
    let salted = format!("{}_2", name);
    let mut hasher2 = FnvHasher::default();
    salted.hash(&mut hasher2);
    let h2 = hasher2.finish();

    let mut id = [0u8; 16];
    id[..8].copy_from_slice(&h1.to_le_bytes());
    id[8..].copy_from_slice(&h2.to_le_bytes());
    id
}

/// Generate the CLAP plugin ID for a plugin.
///
/// Format: "com.sequins.{crate_name}" where crate_name is plugin_name.to_lowercase().
/// This ID is PERMANENT — changing it after shipping destroys DAW preset data.
/// Documented as permanent per FMT-03.
pub fn plugin_clap_id(plugin_name: &str) -> String {
    let crate_name = plugin_name.to_lowercase();
    format!("com.sequins.{}", crate_name)
}

/// Format a 16-byte class ID as a Rust array literal for embedding in generated code.
///
/// Example output: `[0x01, 0xab, 0xcd, 0x00, ...]`
pub fn class_id_literal(id: &[u8; 16]) -> String {
    let parts: Vec<String> = id.iter().map(|b| format!("0x{:02x}", b)).collect();
    format!("[{}]", parts.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_plugin_clap_id_format() {
        // CLAP ID is "com.sequins.{lowercase_name}" — deterministic and permanent.
        assert_eq!(plugin_clap_id("GainPlugin"), "com.sequins.gainplugin");
        assert_eq!(plugin_clap_id("OscAdsrTest"), "com.sequins.oscadsrtest");
        assert_eq!(plugin_clap_id("MyPlugin"), "com.sequins.myplugin");
    }

    #[test]
    fn test_plugin_clap_id_deterministic() {
        let id1 = plugin_clap_id("GainPlugin");
        let id2 = plugin_clap_id("GainPlugin");
        assert_eq!(id1, id2);
    }
}
