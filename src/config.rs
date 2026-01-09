use crate::core::types::VirtualServer;
use config::{Config, ConfigError, File};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct LoadBalancerConfig {
    #[serde(default = "default_log_level")]
    pub log_level: String,
    pub services: Vec<VirtualServer>,
}

fn default_log_level() -> String {
    "info".to_string()
}

impl LoadBalancerConfig {
    pub fn load(path: &str) -> Result<Self, ConfigError> {
        let s = Config::builder()
            .add_source(File::with_name(path))
            .build()?;

        s.try_deserialize()
    }
}
