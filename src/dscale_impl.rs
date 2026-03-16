use dscale::debug_process;
use dscale::global::{broadcast_within_pool, configuration, rank, schedule_timer_after, send_to};
use dscale::{Jiffies, MessagePtr, ProcessHandle, TimerId, now};
use rand::RngExt;

use crate::messages::SynodMessage;
use crate::ports::{NetworkInterface, OutputInterface, TimerInterface};
use crate::protocol::SynodProtocol;
use crate::state::SynodState;
use crate::types::{ProcessId, Value};

pub struct DScaleNetwork;

impl NetworkInterface for DScaleNetwork {
    fn broadcast(&mut self, msg: SynodMessage) {
        broadcast_within_pool("SynodCluster", msg)
    }

    fn send_to(&mut self, target: usize, msg: SynodMessage) {
        send_to(target as ProcessId, msg);
    }
}

pub struct DScaleTimer;

impl TimerInterface for DScaleTimer {
    fn schedule_retry(&mut self) {
        let mut rng = rand::rng();
        let jitter = rng.random_range(50..150);
        schedule_timer_after(Jiffies(jitter));
    }
}

pub struct DScaleOutput {
    pub id: ProcessId,
}

impl OutputInterface for DScaleOutput {
    fn on_decide(&mut self, value: Value) {
        // Log the exact global time to measure consensus latency
        let current_time = now();
        println!(
            "[LATENCY METRIC] Process {} decided on value: {} at {:?}",
            self.id, value, current_time
        );
        debug_process!("Process {} finalized decision on value: {}", self.id, value);
    }

    fn on_abort(&mut self) {}
}

pub struct DScaleProcess {
    protocol: SynodProtocol<DScaleNetwork, DScaleTimer, DScaleOutput>,
    initial_value: Value,
    is_crashed: bool,
    fault_probability: f64,
}

impl Default for DScaleProcess {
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

    fn on_message(&mut self, from: ProcessId, message: MessagePtr) {
        if self.is_crashed {
            return;
        }

        if self.fault_probability > 0.0 {
            let mut rng = rand::rng();
            if rng.random_bool(self.fault_probability) {
                self.is_crashed = true;
                debug_process!("Process {} CRASHED.", rank());
                return;
            }
        }

        if let Some(msg) = message.try_as::<SynodMessage>() {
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
                    self.protocol.handle_message(from as usize, (*msg).clone());
                }
            }
        }
    }

    fn on_timer(&mut self, _id: TimerId) {
        if self.is_crashed {
            return;
        }
        self.protocol.propose(self.initial_value);
    }
}
