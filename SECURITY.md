# Security Policy

## Scope & Safety Design

SysScope is designed with a minimal attack surface:

- **Unprivileged execution** — SysScope reads standard Linux `/proc` and `/sys` interfaces without requiring `root` or `setuid`.
- **No network listeners or embedded browser engines** — There is no web server, IPC socket, JavaScript runtime, or WebView.
- **Guarded process control** — Sending POSIX signals (`SIGTERM`, `SIGKILL`, `SIGSTOP`, `SIGCONT`) always requires explicit confirmation via a native `adw::AlertDialog`, respects standard Linux kernel permission boundaries (`EPERM`), and explicitly blocks signaling `PID <= 1` or SysScope itself.

## Reporting a Vulnerability

If you discover a security vulnerability (for example, an unsafe FFI/memory bug in `libc` interop or an issue in process signaling):

1. **Do not** open a public issue with exploit details.
2. Report it privately via GitHub Security Advisories (**Security → Advisories → Report a vulnerability**) or contact the maintainers directly.
3. Include steps to reproduce, affected versions, and any suggested fix.

We will acknowledge reports promptly and coordinate a fix before public disclosure.
