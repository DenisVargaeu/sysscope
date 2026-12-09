/// Classification of a Linux network interface.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InterfaceKind {
    Ethernet,
    Wifi,
    Loopback,
    Bridge,
    Virtual,
    Other,
}

impl InterfaceKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Ethernet => "Ethernet",
            Self::Wifi => "Wi-Fi",
            Self::Loopback => "Loopback",
            Self::Bridge => "Bridge",
            Self::Virtual => "Virtual",
            Self::Other => "Network",
        }
    }

    pub fn icon_name(self) -> &'static str {
        match self {
            Self::Ethernet => "network-wired-symbolic",
            Self::Wifi => "network-wireless-symbolic",
            Self::Loopback => "network-transmit-receive-symbolic",
            Self::Bridge | Self::Virtual => "network-vpn-symbolic",
            Self::Other => "network-workgroup-symbolic",
        }
    }
}

/// Live traffic and configuration info for a single network interface.
#[derive(Debug, Clone)]
pub struct NetworkInterfaceInfo {
    pub name: String,
    pub kind: InterfaceKind,
    pub is_up: bool,
    pub operstate: String,
    pub mac_address: Option<String>,
    pub ipv4_addrs: Vec<String>,
    pub ipv6_addrs: Vec<String>,
    pub mtu: Option<u32>,
    pub speed_mbps: Option<u64>,
    pub rx_bytes: u64,
    pub tx_bytes: u64,
    pub rx_packets: u64,
    pub tx_packets: u64,
    pub rx_errors: u64,
    pub tx_errors: u64,
    pub rx_bytes_per_sec: f64,
    pub tx_bytes_per_sec: f64,
}

/// Aggregate network snapshot across all interfaces.
#[derive(Debug, Clone, Default)]
pub struct NetworkSnapshot {
    pub interfaces: Vec<NetworkInterfaceInfo>,
    pub total_rx_bytes_per_sec: f64,
    pub total_tx_bytes_per_sec: f64,
    pub total_rx_bytes: u64,
    pub total_tx_bytes: u64,
}
