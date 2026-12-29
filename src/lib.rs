pub mod config;
pub mod inventory;
pub mod logger;
#[cfg(windows)]
pub mod windows;
pub type Result<T> = std::io::Result<T>;
pub use std::io::Error;
pub fn invalid(msg: &str) -> Error {
    Error::other(msg.to_owned())
}
pub mod bin_scope;
pub mod engine;
