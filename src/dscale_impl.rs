use dscale::debug_process;
use dscale::global::{broadcast_within_pool, configuration, rank, schedule_timer_after, send_to};
/// dscale_impl.rs
///
/// Bridges the pure Synod state machine with the `dscale` event-driven simulator.
/// Integrates probabilistic fault injection and leader election overrides.
use dscale::{Jiffies, MessagePtr, ProcessHandle, TimerId, now};

use crate::messages::SynodMessage;
use crate::ports::{NetworkInterface, OutputInterface, TimerInterface};
use crate::protocol::SynodProtocol;
use crate::state::SynodState;
use crate::types::{ProcessId, Value};

use rand::RngExt;

/// A DScale-compliant adapter implementing the NetworkInterface abstraction.
pub struct DScaleNetwork;

impl NetworkInterface for DScaleNetwork {
    fn broadcast(&mut self, msg: SynodMessage) {
        broadcast_within_pool("SynodCluster", msg)
    }

    fn send_to(&mut self, target: usize, msg: SynodMessage) {
        send_to(target as ProcessId, msg);
    }
}

/// A DScale-compliant adapter implementing the TimerInterface abstraction.
pub struct DScaleTimer;

impl TimerInterface for DScaleTimer {
    fn schedule_retry(&mut self) {
        // Introduces randomized backoff jitter to prevent synchronized collisions.
        let mut rng = rand::rng();
        let jitter = rng.random_range(50..150);
        schedule_timer_after(Jiffies(jitter));
    }
}

/// A DScale-compliant adapter for system logging.
pub struct DScaleOutput {
    pub id: ProcessId,
}

impl OutputInterface for DScaleOutput {
    fn on_decide(&mut self, value: Value) {
        debug_process!("Process {} finalized decision on value: {}", self.id, value);
    }

    fn on_abort(&mut self) {}
}

/// The root simulation struct registered natively with the `dscale` framework.
pub struct DScaleProcess {
    protocol: SynodProtocol<DScaleNetwork, DScaleTimer, DScaleOutput>,
    initial_value: Value,
    is_crashed: bool,
    fault_probability: f64,
}

impl Default for DScaleProcess {
    /// Constructs the initial process state using global framework configurations.
    fn default() -> Self {
        Self {
            protocol: SynodProtocol::new(
                SynodState::new(0, 1),
                DScaleNetwork,
                DScaleTimer,
                DScaleOutput { id: 0 },
            ),
            initial_value: 0,
            is_crashed: false,
            fault_probability: 0.0,
        }
    }
}

impl ProcessHandle for DScaleProcess {
    /// Initial lifecycle hook triggered upon simulation commencement.
    fn start(&mut self) {
        let id = rank() as usize;
        let n = configuration::process_number() - 1;

        let state = SynodState::new(id, n);
        let network = DScaleNetwork;
        let timer = DScaleTimer;
        let output = DScaleOutput { id };

        let mut rng = rand::rng();
        self.initial_value = rng.random_range(0..=1);

        self.protocol = SynodProtocol::new(state, network, timer, output);

        debug_process!(
            "Process {} initialized with value {}.",
            id,
            self.initial_value
        );
    }

    /// Primary event hook triggered when a simulated network packet arrives.
    fn on_message(&mut self, from: ProcessId, message: MessagePtr) {
        // If the process has crashed, it enters a silent mode, ignoring all events.
        if self.is_crashed {
            return;
        }

        // Determine if a probabilistic crash should occur upon event processing.
        if self.fault_probability > 0.0 {
            let mut rng = rand::rng();
            if rng.random_bool(self.fault_probability) {
                self.is_crashed = true;
                debug_process!("Process {} CRASHED.", rank());
                return;
            }
        }

        // Securely downcast the raw MessagePtr to the strongly-typed domain payload.
        if let Some(msg) = message.try_as::<SynodMessage>() {
            // Dereference the pointer for the match statement
            match &*msg {
                SynodMessage::Launch => {
                    self.protocol.propose(self.initial_value);
                }
                SynodMessage::CrashWarning { probability } => {
                    self.fault_probability = *probability;
                }
                SynodMessage::Hold => {
                    self.protocol.hold_active = true;
                }
                _ => {
                    // Dereference and clone the inner message to pass ownership
                    self.protocol.handle_message(from as usize, (*msg).clone());
                }
            }
        }
    }

    /// Event hook triggered upon hardware timer expiration.
    fn on_timer(&mut self, _id: TimerId) {
        if self.is_crashed {
            return;
        }
        // Triggers a new proposition attempt to fulfill liveness.
        self.protocol.propose(self.initial_value);
    }
}
