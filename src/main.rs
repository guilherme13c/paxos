use dscale::global::{schedule_timer_after, send_to};
use dscale::{BandwidthDescription, Distributions, Jiffies, LatencyDescription, SimulationBuilder};
use dscale::{MessagePtr, ProcessHandle, TimerId};
use rand::seq::{IndexedRandom, SliceRandom};
use std::sync::OnceLock;

mod dscale_impl;
mod messages;
mod ports;
mod protocol;
mod state;
mod types;

use dscale_impl::DScaleProcess;
use messages::SynodMessage;

// --- Global Configuration Storage ---
#[derive(Debug)]
struct SimulationConfig {
    n: usize,
    f: usize,
    alpha: f64,
    t_le: usize,
}

static CONFIG: OnceLock<SimulationConfig> = OnceLock::new();
// ------------------------------------

/// External Controller Node to inject simulation events.
#[derive(Default)]
pub struct SimulationController {
    has_elected_leader: bool,
    fault_prone_nodes: Vec<usize>,
}

impl ProcessHandle for SimulationController {
    fn start(&mut self) {
        self.has_elected_leader = false;

        // Retrieve the parsed CLI arguments
        let config = CONFIG.get().expect("Configuration not initialized!");

        let mut rng = rand::rng();
        let mut all_nodes: Vec<usize> = (0..config.n).collect();
        all_nodes.shuffle(&mut rng);

        // Track fault-prone nodes to avoid picking them as leader later
        self.fault_prone_nodes = all_nodes[0..config.f].to_vec();

        // 1. Dispatch Crash Warnings to establish the fault-prone zone.
        for &target in &self.fault_prone_nodes {
            println!(
                "Targeting node {} with crash probability alpha={}",
                target, config.alpha
            );
            send_to(
                target,
                SynodMessage::CrashWarning {
                    probability: config.alpha,
                },
            );
        }

        // 2. Dispatch Launch signal to trigger concurrent proposals.
        println!("Dispatching global Launch signal.");
        for target in 0..config.n {
            send_to(target, SynodMessage::Launch);
        }

        // 3. Emulate Leader Election mechanism based on target timeout t_le.
        println!("Leader election scheduled at Jiffies({}).", config.t_le);
        schedule_timer_after(Jiffies(config.t_le));
    }

    fn on_message(&mut self, _from: usize, _message: MessagePtr) {}

    fn on_timer(&mut self, _id: TimerId) {
        if !self.has_elected_leader {
            self.has_elected_leader = true;
            let config = CONFIG.get().expect("Configuration not initialized!");
            let mut rng = rand::rng();

            // Filter out fault-prone nodes from the potential leader pool
            let healthy_nodes: Vec<usize> = (0..config.n)
                .filter(|id| !self.fault_prone_nodes.contains(id))
                .collect();

            // Safely elect a non-fault-prone leader
            if let Some(&leader) = healthy_nodes.choose(&mut rng) {
                println!(
                    "Leader election timeout reached! Node {} (healthy) elected leader.",
                    leader
                );

                for target in 0..config.n {
                    if target != leader {
                        send_to(target, SynodMessage::Hold);
                    }
                }
            }
        }

        schedule_timer_after(Jiffies(1000));
    }
}

fn main() {
    env_logger::init();

    // --- CLI Parsing ---
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 5 {
        eprintln!("Usage: {} <N> <f> <alpha> <t_le>", args[0]);
        eprintln!("Example: {} 30 14 0.1 500", args[0]);
        std::process::exit(1);
    }

    let parsed_config = SimulationConfig {
        n: args[1].parse().expect("Invalid value for N"),
        f: args[2].parse().expect("Invalid value for f"),
        alpha: args[3].parse().expect("Invalid value for alpha"),
        t_le: args[4].parse().expect("Invalid value for t_le"),
    };

    CONFIG
        .set(parsed_config)
        .expect("Failed to store global config");
    // -------------------

    let config = CONFIG.get().unwrap();
    let bandwidth_cap = BandwidthDescription::Bounded(1000);
    let latency_dist = Distributions::Uniform(Jiffies(5), Jiffies(15));

    let mut simulation = SimulationBuilder::default()
        .seed(42)
        .add_pool::<DScaleProcess>("SynodCluster", config.n)
        .add_pool::<SimulationController>("Controller", 1)
        .latency_topology(&[
            LatencyDescription::WithinPool("SynodCluster", latency_dist),
            LatencyDescription::BetweenPools("Controller", "SynodCluster", latency_dist),
        ])
        .nic_bandwidth(bandwidth_cap)
        .time_budget(Jiffies(5_000_000))
        .build();

    println!(
        "Commencing Synod consensus simulation with N={}, f={}, alpha={}, t_le={}",
        config.n, config.f, config.alpha, config.t_le
    );
    simulation.run();
    println!("Simulation timeline executed successfully to completion.");
}
