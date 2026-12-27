//! Graphs of random states on the graphics card.
//!
//! A card and its driver can fail, and a driver that fails takes its process along. So everything that touches them happens in a helper,
//! a process of its own that gets a map and questions about it over a pipe: see [`card`] for this side of the pipe and [`worker`] for the
//! other one. Without a card, or once it has failed, there is no helper, and the planner does with the cores what it always did.

mod card;
mod cuda;
mod wire;
mod worker;

pub use card::{Helper, Loan, borrow, helper, look};
pub use wire::{Ask, Face, Four, Got, Map, Part};
pub use worker::{MOST, work};
