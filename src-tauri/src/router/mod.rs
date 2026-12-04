pub mod cleanup;
pub mod hotspot_setup;
pub mod pin;
pub mod portal_upload;
pub mod push;
pub mod rest;

use serde_json::Value;

#[derive(Debug)]
pub enum RouterError {
    /// The router answered with an error status: nothing was applied by that call.
    Http { status: u16, message: String },
    /// Connection lost or timed out: the router may or may not have applied a write.
    Transport(String),
}

impl std::fmt::Display for RouterError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RouterError::Http { status, message } => {
                write!(f, "router replied {status}: {message}")
            }
            RouterError::Transport(message) => write!(f, "connection problem: {message}"),
        }
    }
}

/// Everything the app needs from a router. REST today; a binary-API adapter can implement it later.
pub trait RouterTransport {
    fn request(&self, method: &str, path: &str, body: Option<&Value>)
        -> Result<Value, RouterError>;
}
