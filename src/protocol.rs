/// protocol.rs
///
/// The deterministic state machine representing the Synod consensus algorithm.
/// Executes state transitions without any knowledge of the simulation framework.
use crate::messages::SynodMessage;
use crate::ports::{NetworkInterface, OutputInterface, TimerInterface};
use crate::state::SynodState;
use crate::types::{Ballot, ProcessId, Value};
use log::{debug, info};

/// Encapsulates the complete execution logic of the consensus algorithm.
pub struct SynodProtocol<N, T, O> {
    pub state: SynodState,
    network: N,
    timer: T,
    output: O,
    /// Indicates if the node is in a holding pattern (leader election pause)
    pub hold_active: bool,
}

impl<N: NetworkInterface, T: TimerInterface, O: OutputInterface> SynodProtocol<N, T, O> {
    /// Creates a new instance of the isolated protocol engine.
    pub fn new(state: SynodState, network: N, timer: T, output: O) -> Self {
        Self {
            state,
            network,
            timer,
            output,
            hold_active: false,
        }
    }

    /// Initiates a new proposal phase, attempting to push a value into the network.
    pub fn propose(&mut self, value: Value) {
        if self.state.decided || self.hold_active {
            return;
        }

        self.state.reset_for_proposal(value);
        info!(
            "[Process {}] Proposing value: {} with ballot: {}",
            self.state.id, value, self.state.ballot
        );

        let msg = SynodMessage::Read {
            ballot: self.state.ballot,
        };
        self.network.broadcast(msg);
    }

    /// Primary routing junction mapping incoming network messages to phase handlers.
    pub fn handle_message(&mut self, from: ProcessId, msg: SynodMessage) {
        if self.state.decided {
            if let SynodMessage::Decide { value } = msg {
                self.process_decide_reception(value);
            }
            return;
        }

        match msg {
            SynodMessage::Read { ballot } => {
                debug!(
                    "[Process {}] Received READ from {} (ballot: {})",
                    self.state.id, from, ballot
                );
                self.process_read(from, ballot)
            }
            SynodMessage::Abort { ballot } => {
                debug!(
                    "[Process {}] Received ABORT (ballot: {})",
                    self.state.id, ballot
                );
                self.process_abort(ballot)
            }
            SynodMessage::Gather {
                ballot,
                est_ballot,
                estimate,
            } => {
                debug!(
                    "[Process {}] Received GATHER from {} (ballot: {})",
                    self.state.id, from, ballot
                );
                self.process_gather(from, ballot, est_ballot, estimate)
            }
            SynodMessage::Impose { ballot, proposal } => {
                debug!(
                    "[Process {}] Received IMPOSE from {} (ballot: {}, proposal: {})",
                    self.state.id, from, ballot, proposal
                );
                self.process_impose(from, ballot, proposal)
            }
            SynodMessage::Ack { ballot } => {
                debug!(
                    "[Process {}] Received ACK (ballot: {})",
                    self.state.id, ballot
                );
                self.process_ack(ballot)
            }
            SynodMessage::Decide { value } => self.process_decide_reception(value),
            _ => {} // Control messages are handled by the environment wrapper
        }
    }

    /// Handles an incoming READ request, validating against local watermarks.
    fn process_read(&mut self, from: ProcessId, incoming_ballot: Ballot) {
        if self.state.read_ballot > incoming_ballot || self.state.impose_ballot > incoming_ballot {
            debug!(
                "[Process {}] Rejecting READ from {}. Local watermark higher than {}",
                self.state.id, from, incoming_ballot
            );
            let abort_msg = SynodMessage::Abort {
                ballot: incoming_ballot,
            };
            self.network.send_to(from, abort_msg);
        } else {
            self.state.read_ballot = incoming_ballot;
            let gather_msg = SynodMessage::Gather {
                ballot: incoming_ballot,
                est_ballot: self.state.impose_ballot,
                estimate: self.state.estimate,
            };
            self.network.send_to(from, gather_msg);
        }
    }

    /// Processes an ABORT response, triggering a retreat and eventual retry.
    fn process_abort(&mut self, incoming_ballot: Ballot) {
        if incoming_ballot == self.state.ballot {
            info!(
                "[Process {}] Proposal aborted for ballot {}. Scheduling retry.",
                self.state.id, incoming_ballot
            );
            self.output.on_abort();
            self.timer.schedule_retry();
        }
    }

    /// Processes a GATHER response. If a strict majority is met, transitions to IMPOSE.
    fn process_gather(
        &mut self,
        from: ProcessId,
        ballot: Ballot,
        est_ballot: Ballot,
        estimate: Option<Value>,
    ) {
        if ballot != self.state.ballot {
            return;
        }

        self.state.states[from] = Some((estimate, est_ballot));
        let gathered_count = self.state.count_gathered_states();

        if self.state.is_majority(gathered_count) {
            info!(
                "[Process {}] GATHER majority achieved! Transitioning to IMPOSE phase.",
                self.state.id
            );
            self.execute_impose_phase();
        }
    }

    /// Scans gathered states to select the highest estimate and broadcasts the IMPOSE message.
    fn execute_impose_phase(&mut self) {
        let gathered =
            std::mem::replace(&mut self.state.states, vec![None; self.state.total_nodes]);

        let mut highest_est_ballot = 0;
        let mut highest_estimate = None;

        for state_opt in gathered.into_iter().flatten() {
            let (est, est_b) = state_opt;
            if est_b > highest_est_ballot {
                highest_est_ballot = est_b;
                highest_estimate = est;
            }
        }

        if let Some(est) = highest_estimate {
            self.state.proposal = Some(est);
        }

        if let Some(prop) = self.state.proposal {
            log::info!(
                "[Process {}] Broadcasting IMPOSE for value: {} with ballot: {}",
                self.state.id,
                prop,
                self.state.ballot
            );
            let impose_msg = SynodMessage::Impose {
                ballot: self.state.ballot,
                proposal: prop,
            };
            self.network.broadcast(impose_msg);
        }
    }

    /// Handles an incoming IMPOSE request, updating local estimate state if valid.
    fn process_impose(&mut self, from: ProcessId, incoming_ballot: Ballot, proposal: Value) {
        if self.state.read_ballot > incoming_ballot || self.state.impose_ballot > incoming_ballot {
            debug!(
                "[Process {}] Rejecting IMPOSE from {}. Local watermark higher than {}",
                self.state.id, from, incoming_ballot
            );
            let abort_msg = SynodMessage::Abort {
                ballot: incoming_ballot,
            };
            self.network.send_to(from, abort_msg);
        } else {
            self.state.estimate = Some(proposal);
            self.state.impose_ballot = incoming_ballot;
            let ack_msg = SynodMessage::Ack {
                ballot: incoming_ballot,
            };
            self.network.send_to(from, ack_msg);
        }
    }

    /// Processes incoming ACK messages. Triggers final global DECIDE upon majority.
    fn process_ack(&mut self, ballot: Ballot) {
        if ballot != self.state.ballot {
            return;
        }

        self.state.ack_count += 1;
        if self.state.is_majority(self.state.ack_count) {
            if let Some(val) = self.state.proposal {
                info!(
                    "[Process {}] ACK majority achieved! Broadcasting DECIDE for value: {}",
                    self.state.id, val
                );
                self.network.broadcast(SynodMessage::Decide { value: val });
                self.process_decide_reception(val);
            }
        }
    }

    /// Locks the decision locally, ceases active proposals, and broadcasts resolution.
    fn process_decide_reception(&mut self, value: Value) {
        if !self.state.decided {
            info!(
                "[Process {}] CONSENSUS REACHED: Decided on value {}",
                self.state.id, value
            );
            self.state.decided = true;
            self.output.on_decide(value);
            self.network.broadcast(SynodMessage::Decide { value });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    // --- Mock Interfaces for Testing ---

    #[derive(Default)]
    struct MockNetwork {
        broadcasts: Vec<SynodMessage>,
        sent_messages: Vec<(ProcessId, SynodMessage)>,
    }

    impl NetworkInterface for Rc<RefCell<MockNetwork>> {
        fn broadcast(&mut self, msg: SynodMessage) {
            self.borrow_mut().broadcasts.push(msg);
        }
        fn send_to(&mut self, target: ProcessId, msg: SynodMessage) {
            self.borrow_mut().sent_messages.push((target, msg));
        }
    }

    #[derive(Default)]
    struct MockTimer {
        retries_scheduled: usize,
    }

    impl TimerInterface for Rc<RefCell<MockTimer>> {
        fn schedule_retry(&mut self) {
            self.borrow_mut().retries_scheduled += 1;
        }
    }

    #[derive(Default)]
    struct MockOutput {
        decided_values: Vec<Value>,
        aborts: usize,
    }

    impl OutputInterface for Rc<RefCell<MockOutput>> {
        fn on_decide(&mut self, value: Value) {
            self.borrow_mut().decided_values.push(value);
        }
        fn on_abort(&mut self) {
            self.borrow_mut().aborts += 1;
        }
    }

    // --- Protocol Unit Tests ---

    fn setup_protocol() -> (
        SynodProtocol<Rc<RefCell<MockNetwork>>, Rc<RefCell<MockTimer>>, Rc<RefCell<MockOutput>>>,
        Rc<RefCell<MockNetwork>>,
        Rc<RefCell<MockTimer>>,
        Rc<RefCell<MockOutput>>,
    ) {
        let state = SynodState::new(0, 3); // N = 3
        let network = Rc::new(RefCell::new(MockNetwork::default()));
        let timer = Rc::new(RefCell::new(MockTimer::default()));
        let output = Rc::new(RefCell::new(MockOutput::default()));

        let protocol = SynodProtocol::new(
            state,
            Rc::clone(&network),
            Rc::clone(&timer),
            Rc::clone(&output),
        );

        (protocol, network, timer, output)
    }

    #[test]
    fn test_propose_triggers_read_broadcast() {
        let (mut protocol, network, _, _) = setup_protocol();

        protocol.propose(1);

        let broadcasts = &network.borrow().broadcasts;
        assert_eq!(broadcasts.len(), 1);

        if let SynodMessage::Read { ballot } = broadcasts[0] {
            assert_eq!(ballot, protocol.state.ballot);
        } else {
            panic!("Expected a READ message to be broadcast.");
        }
    }

    #[test]
    fn test_read_reception_updates_watermark_and_gathers() {
        let (mut protocol, network, _, _) = setup_protocol();
        let sender_id = 1;
        let incoming_ballot = 10; // Higher than initial

        protocol.handle_message(
            sender_id,
            SynodMessage::Read {
                ballot: incoming_ballot,
            },
        );

        // Watermark should be updated
        assert_eq!(protocol.state.read_ballot, incoming_ballot);

        // Node should respond with GATHER
        let sent = &network.borrow().sent_messages;
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0].0, sender_id);

        if let SynodMessage::Gather { ballot, .. } = sent[0].1 {
            assert_eq!(ballot, incoming_ballot);
        } else {
            panic!("Expected a GATHER message to be sent back.");
        }
    }

    #[test]
    fn test_read_reception_aborts_on_lower_ballot() {
        let (mut protocol, network, _, _) = setup_protocol();
        protocol.state.read_ballot = 20; // Set a high watermark

        let sender_id = 1;
        let incoming_ballot = 10; // Lower than watermark

        protocol.handle_message(
            sender_id,
            SynodMessage::Read {
                ballot: incoming_ballot,
            },
        );

        // Watermark remains unchanged
        assert_eq!(protocol.state.read_ballot, 20);

        // Node should reject via ABORT
        let sent = &network.borrow().sent_messages;
        assert_eq!(sent.len(), 1);

        if let SynodMessage::Abort { ballot } = sent[0].1 {
            assert_eq!(ballot, incoming_ballot);
        } else {
            panic!("Expected an ABORT message to be sent back.");
        }
    }

    #[test]
    fn test_gather_majority_triggers_impose() {
        let (mut protocol, network, _, _) = setup_protocol();
        protocol.propose(1); // ballot becomes 0
        let my_ballot = protocol.state.ballot;

        // Receive two GATHER messages (N=3, Majority is 2)
        protocol.handle_message(
            1,
            SynodMessage::Gather {
                ballot: my_ballot,
                est_ballot: 0,
                estimate: None,
            },
        );
        protocol.handle_message(
            2,
            SynodMessage::Gather {
                ballot: my_ballot,
                est_ballot: 0,
                estimate: None,
            },
        );

        // The second gather should trigger the IMPOSE broadcast
        let broadcasts = &network.borrow().broadcasts;
        assert_eq!(broadcasts.len(), 2); // 1 Read + 1 Impose

        if let SynodMessage::Impose { ballot, proposal } = broadcasts[1] {
            assert_eq!(ballot, my_ballot);
            assert_eq!(proposal, 1);
        } else {
            panic!("Expected an IMPOSE message to be broadcast upon majority.");
        }
    }
}
