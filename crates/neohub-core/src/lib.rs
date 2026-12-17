//! Core types, configuration and errors shared by every NeoHub module.

pub mod config;

pub use config::{Config, ConfigError, NeoIdConfig, Secret};
