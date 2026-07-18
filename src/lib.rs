//! gen-multi-target-gcc library: engine, knowledge extraction, and
//! orchestration for generating the multi-target GCC patch series.

// TODO(foundations): drop once the remaining subcommands consume these APIs.
#![allow(dead_code)]

pub mod changelog;
pub mod classify;
pub mod config;
pub mod doctor;
pub mod engine;
pub mod error;
pub mod extract;
pub mod gates;
pub mod gitio;
pub mod knowledge;
pub mod lexer;
pub mod phases;
pub mod shexec;
pub mod state;
pub mod verify;
