use crate::types::{Ballot, Value};
use dscale::Message;

#[derive(Clone)]
pub enum SynodMessage {
    Read {
        ballot: Ballot,
    },
    Abort {
        ballot: Ballot,
    },
    Gather {
        ballot: Ballot,
        est_ballot: Ballot,
        estimate: Option<Value>,
    },
    Impose {
        ballot: Ballot,
        proposal: Value,
    },
    Ack {
        ballot: Ballot,
    },
    Decide {
        value: Value,
    },
    Launch,
    CrashWarning {
        probability: f64,
    },
    Hold,
}

impl Message for SynodMessage {
    fn virtual_size(&self) -> usize {
        match self {
            SynodMessage::Launch => 16,
            SynodMessage::CrashWarning { .. } => 24,
            SynodMessage::Hold => 16,
            SynodMessage::Read { .. } => 32,
            SynodMessage::Abort { .. } => 32,
            SynodMessage::Gather { .. } => 64,
            SynodMessage::Impose { .. } => 64,
            SynodMessage::Ack { .. } => 32,
            SynodMessage::Decide { .. } => 32,
        }
    }
}
