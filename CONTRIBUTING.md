# Contributing to SysScope

Thank you for your interest in contributing to **SysScope**! Contributions of all kinds — bug fixes, Linux hardware/sensor support, performance improvements, UI polish, and documentation — are very welcome.

By participating in this project, you agree to abide by our [Code of Conduct](CODE_OF_CONDUCT.md).

---

## Core Design Principles

Before opening a PR, please keep SysScope's non-negotiable standards in mind:

1. **100% Native Linux UI** — Rust + GTK4 + libadwaita + Cairo only. No Electron, Tauri, WebViews, HTML, or JavaScript frontends.
2. **Real Kernel Telemetry** — Never introduce hardcoded, mock, or synthetic fallback metrics. If a sensor or sysfs entry is missing, display its unavailable state gracefully.
3. **Never Block the GTK Main Thread** — All `/proc`, `/sys`, `statvfs`, and `getifaddrs` I/O must execute on the background worker thread (`src/monitor/`).
4. **Clean Separation of Concerns** — `src/models/` and `src/system/` must remain completely independent of GTK/libadwaita crates.
5. **No Root Required** — Ordinary monitoring must always work without elevated privileges.
6. **Minimal Aesthetic** — Follow the Material Design 3 + Nothing OS visual language: crisp typography, subtle 1px borders, compact density, tabular monospace numbers, and both Dark & Light theme support.

---

## Getting Started

### 1. Fork & Clone
```bash
git clone https://github.com/<your-username>/sysscope.git
cd sysscope
```

### 2. Install System Dependencies
- **Arch Linux**: `sudo pacman -S rust gtk4 libadwaita pkgconf`
- **Fedora**: `sudo dnf install rust cargo gtk4-devel libadwaita-devel pkg-config`
- **Ubuntu / Debian**: `sudo apt install cargo rustc libgtk-4-dev libadwaita-1-dev pkg-config`

### 3. Build & Verify Locally
```bash
# Fast check
cargo check

# Run in debug mode
cargo run

# Format code and run Clippy lints
cargo fmt
cargo clippy --all-targets

# Build optimized release binary
RUSTFLAGS="-C target-cpu=native" cargo build --release
```

---

## Project Layout

| Directory | Responsibility |
| :--- | :--- |
| `src/models/` | Pure Rust data structures (no GTK imports) |
| `src/system/` | Linux telemetry collectors (`/proc`, `/sys`, `libc`) & formatting helpers |
| `src/monitor/` | Background polling worker thread and bounded `async_channel` bridge |
| `src/ui/widgets/` | Reusable native GTK4 / Cairo widgets (`LiveGraph`, `StatTile`, `UsageBar`) |
| `src/ui/pages/` | Individual application views (Dashboard, CPU, Memory, Processes, Storage, Network, System Info) |
| `src/ui/theme.rs` | Dark / Light theme state and CSS provider |
| `src/resources/` | Embedded GTK CSS (`style.css`) and vector assets (`sysscope.svg`) |

---

## Performance Guidelines

SysScope targets low idle CPU and minimal allocator churn:

- Reuse `String` / `Vec` buffers inside stateful collectors instead of allocating per tick.
- Parse `/proc` and `/sys` files using single-pass iterators rather than collecting intermediate `Vec<&str>` slices.
- Cache static sysfs paths (`hwmon`, `cpufreq`) and slowly changing metadata (`cmdline`, UID -> username) where safe.
- Avoid scheduling Cairo redraws or rebuilding `gio::ListStore` models when a widget or page is not mapped (`widget.is_mapped()`).

---

## Submitting a Pull Request

1. Create a focused feature or fix branch (`git checkout -b feat/nvidia-temp-sensor` or `fix/nvme-label`).
2. Keep commits clean, atomic, and descriptive.
3. Run `cargo fmt` and `cargo clippy --all-targets` before pushing.
4. Test both **Dark** and **Light** themes if your change touches UI or CSS.
5. Open a Pull Request describing:
   - What changed and why.
   - Linux distro / kernel / hardware tested on (especially for sensor or GPU PRs).
   - Before/after screenshots if you modified UI layouts.

---

## Reporting Bugs

When filing an issue, please include:
- Distribution & kernel version (`uname -a`)
- Desktop environment / compositor (Wayland or X11)
- GTK4 & libadwaita versions (`pkg-config --modversion gtk4 libadwaita-1`)
- Steps to reproduce or relevant `/sys/class/hwmon` / `/proc` details if sensor-related
