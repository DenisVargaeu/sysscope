/// Execution state of a Linux process from `/proc/<pid>/stat`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProcessState {
    Running,
    Sleeping,
    DiskSleep,
    Zombie,
    Stopped,
    TracingStop,
    Idle,
    Unknown(char),
}

impl ProcessState {
    pub fn from_char(c: char) -> Self {
        match c {
            'R' => Self::Running,
            'S' => Self::Sleeping,
            'D' => Self::DiskSleep,
            'Z' => Self::Zombie,
            'T' => Self::Stopped,
            't' => Self::TracingStop,
            'I' => Self::Idle,
            other => Self::Unknown(other),
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::Running => "Running",
            Self::Sleeping => "Sleeping",
            Self::DiskSleep => "Disk Sleep",
            Self::Zombie => "Zombie",
            Self::Stopped => "Stopped",
            Self::TracingStop => "Tracing",
            Self::Idle => "Idle",
            Self::Unknown(_) => "Unknown",
        }
    }
}

/// Snapshot of a single running Linux process.
#[derive(Debug, Clone)]
pub struct ProcessInfo {
    pub pid: i32,
    pub ppid: i32,
    pub name: String,
    pub cmdline: String,
    pub user: String,
    pub uid: u32,
    pub state: ProcessState,
    pub cpu_percent: f64,
    pub memory_bytes: u64,
    pub memory_percent: f64,
    pub virtual_bytes: u64,
    pub threads: u32,
    pub nice: i32,
    pub read_bytes: Option<u64>,
    pub write_bytes: Option<u64>,
}

/// Sorting criteria for the process table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProcessSortBy {
    Cpu,
    Memory,
    Pid,
    Name,
}

/// Safe signals that can be sent to a process via confirmation dialog.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProcessSignal {
    Terminate,
    Kill,
    Stop,
    Continue,
}

impl ProcessSignal {
    pub fn as_libc_sig(self) -> libc::c_int {
        match self {
            Self::Terminate => libc::SIGTERM,
            Self::Kill => libc::SIGKILL,
            Self::Stop => libc::SIGSTOP,
            Self::Continue => libc::SIGCONT,
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Terminate => "Terminate (SIGTERM)",
            Self::Kill => "Force Kill (SIGKILL)",
            Self::Stop => "Suspend (SIGSTOP)",
            Self::Continue => "Resume (SIGCONT)",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Terminate => "Politely asks the process to save state and exit cleanly.",
            Self::Kill => "Immediately terminates the process without cleanup. Unsaved data may be lost.",
            Self::Stop => "Pauses execution of the process until resumed.",
            Self::Continue => "Resumes execution of a suspended process.",
        }
    }
}
