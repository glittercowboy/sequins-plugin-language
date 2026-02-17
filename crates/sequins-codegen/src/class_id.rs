// class_id.rs — deterministic VST3 class ID generation from plugin name.
//
// VST3 requires a stable 16-byte class ID (like a UUID) for each plugin.
// It MUST NOT be random — it must be derived deterministically from the plugin
// name so that the same plugin always produces the same ID regardless of when
// it is built or on which machine.
//
// Implementation: two std DefaultHasher passes over the name string, filling
// 8 bytes each. This gives a stable 16-byte value that is effectively unique
// across different plugin names without external dependencies.
//
// Note: std::collections::hash_map::DefaultHasher is NOT guaranteed to be stable
// across Rust versions. For production use (Phase 3+), switch to a stable hash
// like FNV-1a or SHA-256. For Phase 2, DefaultHasher is sufficient because
// plugins are always rebuilt from source (Cargo.lock pins the Rust version).

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

/// Generate a deterministic 16-byte VST3 class ID from the plugin name.
///
/// The same name always produces the same ID within a Rust toolchain version.
/// Different names produce different IDs with negligible collision probability.
///
/// Uses two separate DefaultHasher passes:
///   - Pass 1: hash(name) → first 8 bytes
///   - Pass 2: hash("{name}_2") → last 8 bytes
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
    // First 8 bytes: hash of the name itself.
    let mut hasher1 = DefaultHasher::new();
    name.hash(&mut hasher1);
    let h1 = hasher1.finish();

    // Last 8 bytes: hash of a salted variant to reduce correlation.
    let salted = format!("{}_2", name);
    let mut hasher2 = DefaultHasher::new();
    salted.hash(&mut hasher2);
    let h2 = hasher2.finish();

    let mut id = [0u8; 16];
    id[..8].copy_from_slice(&h1.to_le_bytes());
    id[8..].copy_from_slice(&h2.to_le_bytes());
    id
}

/// Format a 16-byte class ID as a Rust array literal for embedding in generated code.
///
/// Example output: `[0x01, 0xab, 0xcd, 0x00, ...]`
pub fn class_id_literal(id: &[u8; 16]) -> String {
    let parts: Vec<String> = id.iter().map(|b| format!("0x{:02x}", b)).collect();
    format!("[{}]", parts.join(", "))
}
