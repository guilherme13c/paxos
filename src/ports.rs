use crate::messages::SynodMessage;
/// ports.rs
///
/// Defines the contractual abstraction interfaces for network I/O,
/// time management, and logging, enforcing the Dependency Inversion Principle.
use crate::types::{ProcessId, Value};

/// Trait abstracting all point-to-point and broadcast communication requirements.
pub trait NetworkInterface {
    /// Broadcasts a specified message to all participating processes in the cluster.
    fn broadcast(&mut self, msg: SynodMessage);

    /// Transmits a specified message to a explicitly targeted process identifier.
    fn send_to(&mut self, target: ProcessId, msg: SynodMessage);
}

/// Trait abstracting deterministic timer interrupts and control flow.
pub trait TimerInterface {
    /// Schedules an internal hardware interrupt to trigger a new proposal retry,
    /// enabling the obstruction-free continuous operation loop.
    fn schedule_retry(&mut self);
}

/// Trait allowing the core protocol to emit operational logs or final decisions
/// without depending on concrete I/O libraries.
pub trait OutputInterface {
    /// Invoked immediately when the consensus algorithm successfully finalizes a value.
    fn on_decide(&mut self, value: Value);

    /// Invoked when a process explicitly aborts a specific proposal phase attempt.
    fn on_abort(&mut self);
}
