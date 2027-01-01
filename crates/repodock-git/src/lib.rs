pub mod cli;
pub mod conflict_parser;
pub mod diff_parser;
pub mod engine;
pub mod fingerprint;
pub mod locks;
pub mod patch_builder;
pub mod status_parser;

pub use engine::HybridGitEngine;
pub use locks::PerRepoLockRegistry;
