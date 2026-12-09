/// Static hardware information about the system CPU, collected once at startup.
#[derive(Debug, Clone, Default)]
pub struct CpuStaticInfo {
    pub model_name: String,
    pub vendor: String,
    pub architecture: String,
    pub physical_cores: usize,
    pub logical_cores: usize,
    pub cache_size: Option<String>,
    pub min_freq_mhz: Option<f64>,
    pub max_freq_mhz: Option<f64>,
}

/// Live utilization and frequency data for a single logical CPU core.
#[derive(Debug, Clone, Default)]
pub struct CoreSnapshot {
    pub id: usize,
    pub usage_percent: f64,
    pub freq_mhz: Option<f64>,
}

/// Live CPU metrics sampled on each monitoring tick.
#[derive(Debug, Clone, Default)]
pub struct CpuSnapshot {
    pub total_usage: f64,
    pub user_percent: f64,
    pub system_percent: f64,
    pub iowait_percent: f64,
    pub cores: Vec<CoreSnapshot>,
    pub avg_freq_mhz: Option<f64>,
    pub temperature_c: Option<f64>,
    pub temp_source: Option<String>,
    pub load_avg: [f64; 3],
    pub processes_running: u32,
    pub processes_total: u32,
}
