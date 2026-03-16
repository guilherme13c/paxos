use dscale::global::{configuration, schedule_timer_after, send_to};
/// main.rs
use dscale::{BandwidthDescription, Distributions, Jiffies, LatencyDescription, SimulationBuilder};
use dscale::{MessagePtr, ProcessHandle, TimerId};
use rand::RngExt;
use rand::seq::SliceRandom;

mod dscale_impl;
mod messages;
mod ports;
mod protocol;
mod state;
mod types;

use dscale_impl::DScaleProcess;
use messages::SynodMessage;

/// External Controller Node to inject simulation events.
#[derive(Default)]
pub struct SimulationController {
    has_elected_leader: bool,
}

impl ProcessHandle for SimulationController {
    fn start(&mut self) {
        self.has_elected_leader = false;

        // The cluster size is the total processes minus this controller (1).
        let number_of_processes = configuration::process_number() - 1;

        // Calculate the maximum number of faults (f < N/2)
        let max_faults = (number_of_processes - 1) / 2;
        let t_le = 500;

        let mut rng = rand::rng();
        let mut all_nodes: Vec<usize> = (0..number_of_processes).collect();
        all_nodes.shuffle(&mut rng);

        // 1. Dispatch Crash Warnings to establish the fault-prone zone.
        for &target in &all_nodes[0..max_faults] {
            println!("Targeting node {} with crash probability alpha=0.1", target);
            send_to(target, SynodMessage::CrashWarning { probability: 0.1 });
        }

        // 2. Dispatch Launch signal to trigger concurrent proposals.
        println!("Dispatching global Launch signal.");
        for target in 0..number_of_processes {
            send_to(target, SynodMessage::Launch);
        }

        // 3. Emulate Leader Election mechanism based on target timeout t_le.
        println!("Leader election scheduled at Jiffies({}).", t_le);
        schedule_timer_after(Jiffies(t_le as usize));
    }

    fn on_message(&mut self, _from: usize, _message: MessagePtr) {
        // The controller observes but ignores standard protocol messages.
    }

    fn on_timer(&mut self, _id: TimerId) {
        if !self.has_elected_leader {
            self.has_elected_leader = true;

            let number_of_processes = configuration::process_number() - 1;
            let mut rng = rand::rng();

            let leader = rng.random_range(0..number_of_processes);
            println!(
                "Leader election timeout reached! Node {} elected leader.",
                leader
            );

            for target in 0..number_of_processes {
                if target != leader {
                    send_to(target, SynodMessage::Hold);
                }
            }
        }

        // Continually schedule a dummy heartbeat event every 1000 jiffies.
        // This prevents the event queue from ever emptying out completely,
        // allowing the simulator to peacefully reach its 5,000,000 time budget.
        schedule_timer_after(Jiffies(1000));
    }
}

fn main() {
    env_logger::init();

    let number_of_processes = 30;
    let bandwidth_cap = BandwidthDescription::Bounded(1000);
    let latency_dist = Distributions::Uniform(Jiffies(5), Jiffies(15));

    let mut simulation = SimulationBuilder::default()
        .seed(42)
        .add_pool::<DScaleProcess>("SynodCluster", number_of_processes)
        .add_pool::<SimulationController>("Controller", 1)
        .latency_topology(&[
            LatencyDescription::WithinPool("SynodCluster", latency_dist),
            LatencyDescription::BetweenPools("Controller", "SynodCluster", latency_dist),
        ])
        .nic_bandwidth(bandwidth_cap)
        .time_budget(Jiffies(5_000_000))
        .build();

    println!(
        "Commencing Synod consensus simulation with N={}",
        number_of_processes
    );

    // Executes the massive single-threaded simulation event loop.
    simulation.run();

    println!("Simulation timeline executed successfully to completion.");
}
