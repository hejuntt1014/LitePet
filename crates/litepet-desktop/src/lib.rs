//! Retained GPU resources and immediate-mode geometry. No UI runtime or shell dependencies.
mod geometry;
mod gpu;
pub mod widgets;
pub use geometry::{Color, Face, Frame, Paint, Rect};
pub use gpu::{Device, Output};
