//! The pure parts of `fa-chat-scene` (built and tested on every OS): what the chat island's
//! origin serves ([`files`]) and what the scene reads from the page ([`checks`]).

pub mod checks;
pub mod files;

#[cfg(test)]
mod tests;
