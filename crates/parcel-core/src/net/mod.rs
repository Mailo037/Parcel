//! Connections to the outside. Everything secret goes through [`tls`], there is no other way out.

pub mod graph;
pub mod imap;
pub mod smtp;
pub mod tls;
