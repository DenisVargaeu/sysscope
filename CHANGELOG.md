# Changelog

All notable changes to **SysScope** are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.2.0] - 2026-12-09

### Added
- **Native Ratatui Terminal UI (`-t` / `--tui`)** — Full 7-tab cockpit TUI with live sparklines, per-core bars, interactive process search/sort/signaling modal, and headless/SSH support without initializing GTK.
- **Version & Build Metadata System** — Compile-time `build.rs` embeds `v0.2.0`, short git commit hash, and build profile, displayed in the GTK4 HeaderBar badge, TUI header, System Info pages, and `sysscope -V`.
- **Bento Cockpit UI Redesign** — Floating top segmented pill dock, persistent bottom telemetry rail, smooth Bezier Cairo oscilloscopes, 20-dot Nothing OS radial `RingGauge` dials, live `CoreHeatmap` spectrum, and live Top 4 Processes on Overview.
- **One-liner `install.sh` & `uninstall.sh`** + Freedesktop `.desktop` launcher entry.

## [0.1.0] - 2026-12-09

### Added
- Initial native Linux release built with Rust, GTK4, and libadwaita.
- Material Design 3 + Nothing OS inspired interface with instant Dark / Light theme switching and responsive `adw::NavigationSplitView` sidebar.
- **Dashboard**: Live CPU & Network graphs, RAM & Swap usage, aggregate disk space, uptime, CPU temperature, load average, and hardware summary.
- **CPU**: Overall 60s history chart, User/System/I/O breakdown, per-core utilization and frequencies, hardware specs, and `hwmon`/`thermal` sensor discovery.
- **Memory**: Physical RAM, Available, Page Cache, Kernel Buffers, Swap tracking, and dual-series live chart.
- **Processes**: Virtualized `gtk4::ColumnView` table, instant search, sorting, live detail inspector, and confirmation-guarded process signaling (`SIGTERM`, `SIGKILL`, `SIGSTOP`, `SIGCONT`).
- **Storage**: Block device discovery (`/sys/block`) and mounted filesystem usage (`/proc/mounts` + `statvfs`).
- **Network**: Interface switcher, IPv4/IPv6 (`getifaddrs`), MAC, MTU, link speed, live Rx/Tx rates, and auto-scaling dual-series graph.
- **System Info**: Distribution, kernel, hostname, architecture, live uptime, CPU, GPU(s), motherboard/BIOS, and one-click clipboard export.
- High-performance off-thread polling worker with zero-allocation `/proc` parsers, `(pid, starttime)` command-line caching, mapped-only UI updates, and full `fat` LTO release profile.
