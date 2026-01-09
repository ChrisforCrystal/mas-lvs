use clap::Parser;
use log::{error, info};
use std::path::PathBuf;
use std::thread;
use std::time::Duration;

mod config;
mod core;
mod metrics;

use crate::config::LoadBalancerConfig;
use crate::core::lb::LoadBalancer;

#[derive(Parser)]
#[command(name = "maslvs")]
#[command(about = "High performance L4 Load Balancer MVP in Rust")]
struct Cli {
    #[arg(short, long, value_name = "FILE")]
    config: PathBuf,
}

fn main() {
    env_logger::init();
    let cli = Cli::parse();

    info!("Starting maslvs with config: {:?}", cli.config);

    let config = match LoadBalancerConfig::load(cli.config.to_str().unwrap()) {
        Ok(c) => c,
        Err(e) => {
            error!("Failed to load config: {}", e);
            std::process::exit(1);
        }
    };

    let lb = LoadBalancer::new(config);
    // Note: LB.run() blocks current thread loop.
    // We need to clone Arc references to LB metrics if we want to print them.
    // However, LB struct owns metrics.
    // We can spawn LB in different thread OR spawn stats thread here.
    // Since LB.run takes &self and loops, we typically call it last.
    // We can access lb.metrics via Arc?? LB itself is not Arc.
    // But LB has Arc<Metrics>.

    let metrics = lb.metrics.clone();

    // Spawn stats thread
    thread::spawn(move || loop {
        thread::sleep(Duration::from_secs(5));
        info!("--- Stats ---");
        info!("Packets Processed: {}", metrics.get_packets());
        info!("Active Sessions: {}", metrics.get_active_sessions());
    });

    lb.run();
}
