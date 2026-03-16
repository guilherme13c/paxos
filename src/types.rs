/// types.rs
///
/// Defines core semantic aliases for the Synod consensus protocol to ensure
/// domain clarity, type intent, and long-term maintainability.

/// Represents the unique logical identifier of a process in the distributed system.
/// This maps directly to the `dscale::ProcessId` and `Rank` integer types.
pub type ProcessId = usize;

/// Represents the monotonically increasing numerical ballot utilized
/// to establish temporal order and override competing proposals in the network.
pub type Ballot = i32;

/// Represents the actual proposed and decided value in the consensus algorithm.
/// Defined as u8 to efficiently represent the required binary set V = {0, 1}.
pub type Value = u8;
