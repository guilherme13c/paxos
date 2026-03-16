use crate::types::{Ballot, Value};
/// messages.rs
///
/// Defines the complete set of network payloads exchanged during the execution
/// of the Synod protocol and the simulation control mechanisms.
/// Adheres to the Single Responsibility Principle by isolating structural data
/// from execution logic.
use dscale::Message;

/// Enum encapsulating all possible network payloads for the simulation.
#[derive(Clone)]
pub enum SynodMessage {
    // --- Core Protocol Messages ---
    /// Issued by a proposer to query the highest ballot/estimate of peers.
    Read { ballot: Ballot },

    /// Issued by a peer to reject a ballot that is lower than its watermark.
    Abort { ballot: Ballot },

    /// Issued by a peer to accept a READ request, returning localized state.
    Gather {
        ballot: Ballot,
        est_ballot: Ballot,
        estimate: Option<Value>,
    },

    /// Issued by a proposer to attempt locking a majority on a specific value.
    Impose { ballot: Ballot, proposal: Value },

    /// Issued by a peer to acknowledge and adopt an IMPOSE request.
    Ack { ballot: Ballot },

    /// Issued by a proposer to globally commit a value upon majority ACK.
    Decide { value: Value },

    // --- Project Simulation Control Messages  ---
    /// Triggers the process to begin proposing a random binary value.
    Launch,

    /// Commands the process to enter a fault-prone mode with failure probability.
    CrashWarning { probability: f64 },

    /// Commands the process to cease proposing, simulating a leader election.
    Hold,
}

impl Message for SynodMessage {
    /// Determines the simulated byte footprint of the message.
    /// Used by the `dscale` engine to apply configured bandwidth constraints.
    fn virtual_size(&self) -> usize {
        // A nominal byte-size mapping representing realistic serialization overhead.
        match self {
            SynodMessage::Launch => 16,
            SynodMessage::CrashWarning { .. } => 24,
            SynodMessage::Hold => 16,
            SynodMessage::Read { .. } => 32,
            SynodMessage::Abort { .. } => 32,
            SynodMessage::Gather { .. } => 64, // Larger due to carrying state payloads
            SynodMessage::Impose { .. } => 64,
            SynodMessage::Ack { .. } => 32,
            SynodMessage::Decide { .. } => 32,
        }
    }
}
