//! Native xHCI prototype for the explicitly selected QEMU controller.
pub mod hid;
mod ring;
mod xhci;
pub use xhci::Controller;
