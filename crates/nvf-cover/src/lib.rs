//! Cover that breaks: holes, openings, craters and the parts that fall, for NVForever's own
//! build of the mod NV Destruction (docs/spec-notes/nv-destruction.md,
//! docs/design/breakable-cover.md). Plain geometry and rules, with no game, no renderer and
//! no outside packages.
//!
//! - [`geom`]: cutting triangle meshes (drawn and collision alike).
//! - [`settings`]: the mod's settings file.
//! - [`tables`]: how hard rounds and blasts hit: the mod's tables, and an estimate.
//! - [`kinds`]: what breaks, and as what.
//! - [`cover`]: one object, what is left of it and what a hit does.

pub mod cover;
pub mod geom;
pub mod kinds;
pub mod settings;
pub mod tables;
