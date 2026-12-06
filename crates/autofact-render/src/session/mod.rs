//! Internal Session implementation, split by responsibility.
use crate::*;

#[cfg(not(target_arch = "wasm32"))]
pub(crate) mod belt_actions;
mod configuration;
mod construction;
mod crafting;
mod drawing;
pub(crate) mod first_person;
mod gpu_packet;
mod inspector;
mod lifecycle;
mod machine_actions;
mod minimap;
mod navigation;
mod physics;
mod research;
mod scene3d;
mod solar;
mod update;
