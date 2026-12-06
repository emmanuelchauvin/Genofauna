//! Version du cœur.

/// Renvoie la version du crate `genofauna-core` (par exemple « 0.1.0 »).
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_version_correspond_au_cargo_toml() {
        assert_eq!(version(), env!("CARGO_PKG_VERSION"));
        assert!(!version().is_empty());
    }
}
