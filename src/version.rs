/// Semantic crate version from `Cargo.toml` (e.g. `0.2.0`).
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Short git commit hash captured at compile time by `build.rs`.
pub const GIT_HASH: &str = env!("SYSSCOPE_GIT_HASH");

/// Cargo build profile (`release` or `debug`).
pub const BUILD_PROFILE: &str = env!("SYSSCOPE_BUILD_PROFILE");

/// Compact UI version badge (e.g. `v0.2.0`).
pub fn badge() -> String {
    format!("v{VERSION}")
}

/// Detailed version string including commit hash and build profile.
pub fn detailed() -> String {
    format!("v{VERSION} ({GIT_HASH} · {BUILD_PROFILE})")
}
