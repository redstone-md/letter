//! Plug-and-play modules.
//!
//! A module is a directory with a `module.toml` and a program that speaks the
//! Model Context Protocol over stdio. It is picked up while Letter runs, with
//! no rebuild. Built-in modules, such as AI, implement the same [`Module`]
//! trait. The crate also serves mail to outside AI clients over MCP.

mod application;
mod builtin;
mod domain;
mod external;
mod server;

pub use application::{host::ModuleHost, watcher::ModuleWatcher};
pub use builtin::ai::{AiModule, AiOptions};
pub use domain::{
    error::ModuleError,
    manifest::{ActionResult, ModuleAction, ModuleManifest, Permission, RuntimeSpec},
    module::{Module, ModuleInput},
};
pub use server::{MailMcpServer, ProgramAccess, ProgramRights};
