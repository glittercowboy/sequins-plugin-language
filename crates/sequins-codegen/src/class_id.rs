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

/// Generate a deterministic 16-byte VST3 class ID from the plugin name.
///
/// The same name always produces the same ID. Different names produce different
/// IDs (with negligible collision probability for realistic plugin name spaces).
///
/// # Example
/// ```
/// let id = plugin_class_id("GainPlugin");
/// assert_eq!(id.len(), 16);
/// ```
pub fn plugin_class_id(_name: &str) -> [u8; 16] {
    todo!()
}

/// Format a 16-byte class ID as a Rust array literal for embedding in generated code.
///
/// Example output: `[0x01, 0xab, 0xcd, ...]`
#[allow(dead_code)]
pub fn class_id_literal(_id: &[u8; 16]) -> String {
    todo!()
}
