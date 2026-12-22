//! compute: a deterministic engine for universes in which self-replicating programs can emerge.
//!
//! Laws are data ([`config::Config`]): space ([`space`]), matter (cells of bytes that are code and
//! data at once), instruction set ([`machine`]), time, energy and mutation. Every epoch, cells
//! that are neighbours in space collide: their bytes are concatenated into one tape, executed
//! in place, and split back. Nothing copies programs on their behalf, so any reproduction you
//! see is something the programs do to each other.

pub mod config;
pub mod detect;
pub mod ecology;
pub mod invade;
pub mod machine;
pub mod map;
pub mod method;
pub mod net;
pub mod metrics;
pub mod render;
pub mod rng;
pub mod space;
pub mod universe;

pub use config::Config;
pub use universe::Universe;
