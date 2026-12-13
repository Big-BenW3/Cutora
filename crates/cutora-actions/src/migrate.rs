//! Explicit keybinding migrations vN -> vN+1.

/// Current bindings schema.
pub const CURRENT_BINDINGS_VERSION: u32 = 1;

/// Migrate stored bindings JSON forward. Unknown versions pass through.
#[must_use]
pub fn migrate_bindings(mut v: serde_json::Value) -> serde_json::Value {
    let ver = v.get("version").and_then(|x| x.as_u64()).unwrap_or(0);
    if ver < 1 {
        if let Some(obj) = v.as_object_mut() {
            obj.insert("version".to_owned(), serde_json::json!(1));
        }
    }
    v
}
