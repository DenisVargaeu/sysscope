<div align="center">

<img src="src/resources/sysscope.svg" alt="SysScope Logo" width="96" height="96" />

# SYSSCOPE

**Blazingly fast, 100% native Linux system monitor crafted in Rust, GTK4, and libadwaita.**

*Minimal Material Design 3 & Nothing OS aesthetics — zero Electron, zero WebViews, zero bloat.*

<p>
  <img src="https://img.shields.io/badge/Rust-Stable-000000?style=for-the-badge&logo=rust&logoColor=white" alt="Rust" />
  <img src="https://img.shields.io/badge/GTK4-Native_UI-24292f?style=for-the-badge&logo=gtk&logoColor=white" alt="GTK4" />
  <img src="https://img.shields.io/badge/libadwaita-Adaptive-24292f?style=for-the-badge&logo=gnome&logoColor=white" alt="libadwaita" />
  <img src="https://img.shields.io/badge/Ratatui-TUI_(-t)-14b8a6?style=for-the-badge&logo=gnubash&logoColor=white" alt="Ratatui TUI" />
  <img src="https://img.shields.io/badge/Linux-%2Fproc%20%26%20%2Fsys-e63946?style=for-the-badge&logo=linux&logoColor=white" alt="Linux" />
  <img src="https://img.shields.io/badge/License-MIT-555555?style=for-the-badge" alt="MIT License" />
</p>

<p>
  <a href="#-quick-install">Quick Install</a> •
  <a href="#-highlights">Highlights</a> •
  <a href="#-terminal-mode-tui">TUI Mode</a> •
  <a href="#-sections--telemetry">Sections</a> •
  <a href="#-blazingly-fast-by-design">Performance</a> •
  <a href="#-build-from-source">Build</a>
</p>

</div>

---

## ⚡ Quick Install

Install **SysScope** (binary + SVG icon + `.desktop` launcher entry) with a single command:

```bash
curl -fsSL https://raw.githubusercontent.com/DenisVargaeu/sysscope/main/install.sh | bash
```

<details>
<summary><strong>Update, build from source, or uninstall</strong></summary>

```bash
# Update to the latest GitHub Release (with SHA-256 checksum verification)
curl -fsSL https://raw.githubusercontent.com/DenisVargaeu/sysscope/main/update.sh | bash

# Build from source tuned for your CPU (-C target-cpu=native) + install .desktop entry
curl -fsSL https://raw.githubusercontent.com/DenisVargaeu/sysscope/main/install.sh | bash -s -- --from-source

# Cleanly remove binary, icon, and .desktop launcher entry
curl -fsSL https://raw.githubusercontent.com/DenisVargaeu/sysscope/main/uninstall.sh | bash
```

> Requires runtime libraries `gtk4` and `libadwaita` installed on your system.

</details>

---

## ✨ Highlights

> **Native instrument, not a web dashboard in disguise.**  
> Every chart, sidebar, table, dialog, and progress bar is rendered with native GTK4 widgets and Cairo — reading real telemetry straight from the Linux kernel.

<table>
  <tr>
    <td width="50%">
      <h3>🎨 Minimal, Crisp Interface</h3>
      <p>Inspired by <strong>Material Design 3</strong> and <strong>Nothing OS</strong>: subtle 1px borders, tabular monospace metrics that never jitter, compact density, and instant <strong>Dark / Light</strong> theme switching.</p>
    </td>
    <td width="50%">
      <h3>⚡ Engineered for Speed</h3>
      <p>Zero-allocation <code>/proc</code> parsers, syscall caching, mapped-only Cairo repaints, off-thread polling, and full cross-crate <code>fat</code> LTO release builds.</p>
    </td>
  </tr>
  <tr>
    <td width="50%">
      <h3>📡 Real Kernel Telemetry</h3>
      <p>Direct Linux <code>/proc</code>, <code>/sys</code>, <code>statvfs</code>, and <code>getifaddrs</code> interfaces with graceful handling of missing sensors and zero root requirement.</p>
    </td>
    <td width="50%">
      <h3>🛡️ Safe Process Control</h3>
      <p>Virtualized process table with live search, sorting, rich inspector, and confirmation-guarded <code>SIGTERM</code>, <code>SIGKILL</code>, <code>SIGSTOP</code>, and <code>SIGCONT</code> actions.</p>
    </td>
  </tr>
</table>

---

## 🖥️ Terminal Mode (TUI)

Run SysScope directly inside any terminal — including over **SSH** or on headless Linux servers (GTK is never initialized in TUI mode):

```bash
sysscope -t
# or
sysscope --tui
```

| Key | Action |
| :--- | :--- |
| `1` – `7` / `Tab` / `←` `→` / `h` `l` | Switch tabs (`Overview`, `CPU`, `Memory`, `Processes`, `Storage`, `Network`, `System`) |
| `Space` | Pause / Resume live telemetry |
| `+` / `-` | Faster / Slower polling interval (`0.5s`, `1.0s`, `2.0s`, `5.0s`) |
| `R` | Force immediate refresh |
| `↑` `↓` / `j` `k` / `PgUp` `PgDn` / `g` `G` | Navigate processes list |
| `/` | Filter processes live (`Esc` clears filter) |
| `c` / `m` / `p` / `n` / `r` | Sort processes by CPU, Memory, PID, Name, or Reverse order |
| `x` / `K` / `z` / `Z` | Signal selected process (`SIGTERM`, `SIGKILL`, `SIGSTOP`, `SIGCONT`) with confirmation modal |
| `q` / `Ctrl+C` | Quit cleanly |

---

## 📊 Sections & Telemetry

| Section | What You See | Linux Source |
| :--- | :--- | :--- |
| **Overview** | Asymmetric Bento Cockpit: CPU smooth oscilloscope + live Core Spectrum Heatmap, Network oscilloscope, RAM & Storage radial dials (`RingGauge`), live Top 4 Processes, Swap & System Pulse | `/proc/stat`, `/proc/meminfo`, `/proc/net/dev`, `hwmon` |
| **CPU** | Radial CPU dial + 60s smooth oscilloscope, User/Sys/I/O split, per-core utilization & clock speeds, model, cache, thermal sensor | `/proc/stat`, `/proc/cpuinfo`, `cpufreq`, `hwmon` / `thermal` |
| **Memory** | Dual RAM & Swap radial dials, 60s dual-series oscilloscope, Used / Available / Free / Page Cache / Buffers / Swap breakdown | `/proc/meminfo` |
| **Processes** | Virtualized `ColumnView`, instant search, sort by CPU / Memory / PID / Name, live inspector & safe signaling | `/proc/<pid>/stat`, `cmdline`, `io`, `libc::kill` |
| **Storage** | Block devices (`NVMe`, `SSD`, `HDD`, `Removable`), partitions, mounted filesystems, capacity & usage bars | `/sys/block`, `/proc/mounts`, `libc::statvfs` |
| **Network** | Interface switcher, live Download/Upload 60s oscilloscope, IPv4/IPv6, MAC, MTU, link speed, packet & error counters | `/proc/net/dev`, `/sys/class/net`, `libc::getifaddrs` |
| **System** | Distro, Kernel, Hostname, Architecture, live Uptime, CPU, GPU(s), Motherboard & BIOS, one-click clipboard copy | `/etc/os-release`, `/sys/class/drm`, DMI, `/proc/uptime` |

### Cockpit Controls at a Glance
- **Floating Segmented Pill Dock** — Centered navigation dock in the header bar for instant one-click view switching.
- **Persistent Hardware Telemetry Rail** — Always-visible bottom status strip displaying `LIVE · CPU · RAM · NET · Host · Uptime · Procs`.
- **Polling & Theme Controls** — Live polling interval selector (`0.5s`, `1.0s`, `2.0s`, `5.0s`), **Pause / Resume**, **Refresh Now**, and instant **Dark / Light** theme switching.

---

## ⚡ Blazingly Fast by Design

SysScope is built to consume negligible CPU and RAM while keeping graphs silky smooth:

| Optimization | How It Works | Why It Matters |
| :--- | :--- | :--- |
| **Off-Thread Worker** | Dedicated `sysscope-monitor` OS thread pushes snapshots over a bounded `async_channel` | GTK4 main thread never stalls on I/O |
| **Zero-Alloc Parsers** | Single-pass iterator parsing for `/proc/stat`, `/proc/<pid>/stat`, and `/proc/net/dev` | Eliminates hundreds of transient `Vec` / `String` allocations per tick |
| **Reusable I/O Buffers** | Pre-allocated read & path buffers plus double-buffered `HashMap` swaps | Steady-state memory footprint with minimal allocator churn |
| **Syscall Caching** | Process `cmdline` cached by `(pid, starttime)`; UIDs & `cpufreq` / `hwmon` paths cached | Cuts hundreds of redundant `open` + `read` + `close` syscalls every second |
| **Zero-Copy Storage** | Shared `Arc<StorageSnapshot>` refreshed on a staggered 5-tick cadence | Avoids deep-cloning mount/device tables every tick |
| **Mapped-Only UI Work** | Off-screen `LiveGraph`s accumulate data in $O(1)$ without repainting; `Processes` skips `ListStore` diffing when hidden | Keeps idle GPU/GTK overhead near zero |
| **Aggressive Release Profile** | `opt-level = 3`, `lto = "fat"`, `codegen-units = 1`, `panic = "abort"`, `strip = "symbols"` | Tight machine code, tiny stripped binary |

---

## 🏗️ Architecture

```mermaid
flowchart LR
    K["Linux Kernel\n/proc • /sys • statvfs • getifaddrs"] --> W["Background Worker Thread\nsysscope-monitor"]
    W -->|"Bounded async_channel\n(drops stale frames)"| M["GLib Main Loop\nglib::MainContext::spawn_local"]
    M --> D["Dashboard & LiveGraph\n(Cairo DrawingArea)"]
    M --> P["Virtualized Process Table\n(GTK4 ColumnView)"]
    M --> O["CPU • Memory • Storage\nNetwork • System Info"]
```

```text
src/
├── main.rs               # Entry point
├── app.rs                # GTK4 / libadwaita application lifecycle & CSS registration
├── window.rs             # NavigationSplitView, sidebar, headerbar, snapshot dispatch
├── models/               # Pure Rust data structures (zero GTK dependencies)
├── system/               # /proc, /sys, statvfs, getifaddrs, and safe signal helpers
├── monitor/              # Off-thread polling engine & control channel
├── ui/
│   ├── theme.rs          # Dark / Light theme engine (adw::StyleManager + CSS tokens)
│   ├── widgets/          # Cairo LiveGraph, StatTile, UsageBar
│   └── pages/            # Dashboard, CPU, Memory, Processes, Storage, Network, System Info
└── resources/            # Embedded GTK CSS stylesheet & SVG app icon
```

---

## 🛠️ Build from Source

### 1. System Dependencies

<details open>
<summary><strong>Arch Linux / EndeavourOS / Manjaro</strong></summary>

```bash
sudo pacman -S rust gtk4 libadwaita pkgconf
```

</details>

<details>
<summary><strong>Fedora</strong></summary>

```bash
sudo dnf install rust cargo gtk4-devel libadwaita-devel pkg-config
```

</details>

<details>
<summary><strong>Ubuntu / Debian</strong></summary>

```bash
sudo apt install cargo rustc libgtk-4-dev libadwaita-1-dev pkg-config
```

</details>

### 2. Compile & Launch

```bash
# Development run (fast incremental builds)
cargo run

# Optimized release build (fat LTO, stripped, panic=abort)
cargo build --release
./target/release/sysscope
```

### 3. Maximum Performance Build (Native CPU Instructions)

Tune codegen specifically for your processor (`AVX2`, `BMI2`, native instruction scheduling):

```bash
RUSTFLAGS="-C target-cpu=native" cargo build --release
./target/release/sysscope
```

### 4. Install Locally (with `.desktop` launcher)

```bash
# Installs ./target/release/sysscope + SVG icon + .desktop entry
./install.sh
```

---

## 🛡️ Safety & Permissions

- **No root required** — Ordinary monitoring runs completely unprivileged.
- **Graceful fallbacks** — Missing thermal sensors, frequency scaling files, or restricted `/proc/<pid>/io` entries are handled cleanly without crashes or fake placeholder numbers.
- **Guarded process management** — Every signal action (`Terminate`, `Force Kill`, `Suspend`, `Resume`) prompts an `adw::AlertDialog` confirmation, reports OS permission errors cleanly via toast notifications, and explicitly refuses to signal `PID <= 1` or SysScope itself.

---

## 🤝 Contributing & License

Contributions, bug reports, and hardware/sensor improvements are welcome!

- Read [CONTRIBUTING.md](CONTRIBUTING.md) for architecture rules, performance guidelines, and PR workflow.
- See [CHANGELOG.md](CHANGELOG.md) for release history.
- See [SECURITY.md](SECURITY.md) for security boundaries and reporting.
- Licensed under the [MIT License](LICENSE) • [Code of Conduct](CODE_OF_CONDUCT.md).

<div align="center">
  <sub>Built with 🦀 Rust, GTK4, and libadwaita — MIT Licensed</sub>
</div>
