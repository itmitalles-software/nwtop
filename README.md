<p align="center">
  <a href="https://nwtop.wutz.io">
    <img src="docs/media/banner.svg" alt="nwtop — Linux terminal network monitor with nvtop-style live RX/TX graphs and privilege-separated helper" width="100%">
  </a>
</p>

<p align="center">
  <a href="https://github.com/itmitalles-software/nwtop/releases"><img src="https://img.shields.io/badge/release-v0.1.0-8be374?style=flat-square&amp;labelColor=0d1117" alt="Release v0.1.0"></a>
  <a href="Cargo.toml"><img src="https://img.shields.io/badge/rust-1.88%2B-f6cb68?style=flat-square&amp;labelColor=0d1117" alt="Rust 1.88 or newer"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-GPL--3.0--or--later-56d4dd?style=flat-square&amp;labelColor=0d1117" alt="License: GPL-3.0-or-later"></a>
  <img src="https://img.shields.io/badge/platform-Linux%20x86__64%20%7C%20aarch64-a5d6ff?style=flat-square&amp;labelColor=0d1117" alt="Platform: Linux x86_64 and aarch64">
  <img src="https://img.shields.io/badge/UI%20languages-EN%20%7C%20DE-c9d1d9?style=flat-square&amp;labelColor=0d1117" alt="UI Languages: English and German">
</p>

<p align="center">
  <strong>Live Linux network graphs, per-process &amp; connection traffic, and keyboard-first F2 Setup — right in your terminal.</strong><br>
  Inspired by <a href="https://github.com/htop-dev/htop">htop</a> and <a href="https://github.com/Syllo/nvtop">nvtop</a>. Run the UI as your normal user without <code>sudo</code> after a one-time helper setup.
</p>

<p align="center">
  <a href="https://nwtop.wutz.io">Website</a> ·
  <a href="#install">Install</a> ·
  <a href="#visual-showcase">Showcase</a> ·
  <a href="#architecture--how-it-works">Architecture</a> ·
  <a href="#keyboard-controls">Keyboard</a> ·
  <a href="#development">Development</a>
</p>

<p align="center">
  <img src="docs/media/demo-preview.webp" alt="Animated nwtop terminal demo preview showing live RX/TX stepped graphs, process traffic table, F2 Setup, and sorting" width="840">
  <br>
  <sub>Actual <code>nwtop --demo</code> terminal recording (synthetic data). <a href="docs/media/demo.mp4">Watch full H.264 MP4 clip</a>.</sub>
</p>

---

## Table of Contents

- [Overview & What It Does](#overview--what-it-does)
- [Visual Showcase](#visual-showcase)
- [Architecture & How It Works](#architecture--how-it-works)
- [Install](#install)
- [Getting Started & CLI Reference](#getting-started--cli-reference)
- [Keyboard Controls & F2 Setup](#keyboard-controls--f2-setup)
- [Configuration File & Environment Variables](#configuration-file--environment-variables)
- [What the Numbers Mean (Measurement Boundaries)](#what-the-numbers-mean-measurement-boundaries)
- [Security & Privilege Model](#security--privilege-model)
- [Development](#development)
- [Project Status, Roadmap & Limitations](#project-status-roadmap--limitations)
- [Upgrading from nettop](#upgrading-from-nettop)
- [License](#license)

---

## Overview & What It Does

**nwtop** (formerly `nettop`) is a compact Linux terminal network monitor written in Rust. It puts **interface throughput**, **stepped or Braille RX/TX history graphs**, and **per-process or per-connection traffic tables** in one keyboard-driven screen that fits comfortably in split panes all the way down to **36 × 16** terminal cells (and expands cleanly at 94–120+ columns).

Unlike monitors that force you to run the entire interactive interface as `root`, nwtop splits privileges cleanly:

1. **`nwtop` (terminal UI)** — Runs strictly as your regular user with **zero Linux capabilities**. Inherits your terminal's native ANSI color palette, supports English and German (`Auto` / `EN` / `DE`), and saves preferences atomically to your XDG config directory.
2. **`/usr/local/libexec/nwtop-collector` (optional helper)** — A small root-owned, group-restricted (`0750`) binary that captures IP packet headers via `libpcap`, resolves socket inodes to PIDs, drops unneeded capabilities on every worker thread, and speaks a bounded version-1 JSON-line stdio protocol to the UI. No background daemon, no listening port, no configuration files read as root.

### Feature Matrix

| Area | Implemented Behavior | Status |
| --- | --- | --- |
| **Interface monitoring** | Real-time RX/TX rates, link speed bars, MTU, IP address, cumulative totals, and link-state badges from Linux `/proc/net/dev`, sysfs, and `getifaddrs` | Stable |
| **Live history graphs** | Stepped box-drawing lines (nvtop-style) or high-resolution Braille curves, auto-scaled to visible peak + 10% headroom, 10–600 s window | Stable |
| **Per-process & connection rates** | Captured TCP/UDP IP packet bytes correlated with `/proc/PID/fd`, `/proc/net/{tcp,udp}`, and `SOCK_DIAG` dual-stack metadata | Stable |
| **Interactive table controls** | Switch between Processes (`PID`, `USER`, `RX/s`, `TX/s`, `TOTAL`, `CONN`, `COMMAND`) and Connections (`PID`, `PROTO`, `RX/s`, `TX/s`, `LOCAL`, `REMOTE`, `COMMAND`), search (`/`), sort (`F6`/`s`), pause (`Space`/`F9`) | Stable |
| **F2 Setup & persistence** | Four categories (**General**, **Interface**, **Chart**, **Processes**); live preview; `F12` saves only user-modified settings atomically (`0600`) | Stable |
| **Bilingual terminal UI** | English and German TUI (`Auto` detects `LC_ALL`, `LC_MESSAGES`, `LANG`); CLI help, errors, `--once`, and `--json` stay English | Stable |
| **Scriptable & preview modes** | `--once` text table, `--json` structured `Snapshot`, `--no-capture` interface-only fallback, and explicit `--demo` synthetic preview | Stable |
| **Release archives** | Prebuilt standard `x86_64` and `aarch64` Linux tarballs (glibc 2.35+, Ubuntu 22.04+) with `SHA256SUMS` via GitHub Actions | Stable |
| **Extended attribution (`--features ebpf`)** | Optional CO-RE eBPF backend (23 hooks), `/proc/PID/net` namespace inventory, `ctnetlink` NAT translation, and `rtnetlink` veth discovery for short-lived sockets & containers | Experimental (bug fixes only, source-only) |
| **Distro packages (`.deb`, AUR)** | Planned after the `0.1` stabilization cycle ([Issue #26](https://github.com/itmitalles-software/nwtop/issues/26)) | Planned |

---

## Visual Showcase

> **Privacy note:** All terminal captures and JSON samples below use explicit `nwtop --demo` mode (synthetic RFC 5737 documentation IP addresses such as `192.0.2.10`). No private host addresses, live process lists, or captured payloads appear anywhere in this repository.

| Main Monitor View (`nwtop --demo`) | Sort Picker Overlay (`F6`) |
| :---: | :---: |
| ![nwtop monitor view with green RX and yellow TX stepped graph above the process traffic table](docs/media/screenshot-monitor.png) | ![nwtop F6 sort overlay offering traffic, RX, TX, total, PID, and command sorting](docs/media/screenshot-sort.png) |
| Stepped RX/TX history graph, link-speed utilization bars, process table, and native ANSI function-key bar. | Press `F6` (or cycle with `s`) to reorder processes or connections without pausing updates. |

| CLI Help & Single Snapshot (`--once`) | Machine-Readable JSON Output (`--json`) |
| :---: | :---: |
| ![Terminal capture of nwtop --help followed by nwtop --demo --once output](docs/media/screenshot-cli.png) | ![Terminal capture of nwtop --demo --json output showing the structured interface array](docs/media/screenshot-json.png) |
| Complete verified option surface and compact tabular output for pipes or scripts. | Full typed `Snapshot` payload (`elapsed`, `interfaces`, `processes`, `connections`, `capture`). |

| Static Project Website (`site/`) | Animated Recording (`docs/media/demo.mp4`) |
| :---: | :---: |
| ![Screenshot of the dependency-free static nwtop website served from site/](docs/media/screenshot-site.png) | [Watch full H.264 MP4 demo clip](docs/media/demo.mp4) (`180 KB`, `yuv420p`, `7.4s`) |
| Deployed to [nwtop.wutz.io](https://nwtop.wutz.io) via GitHub Pages with light/dark themes and EN/DE toggle. | Cycles through live monitoring, `F2` Setup (recorded prior to the Language option), and `F6` sorting. |

### Privilege-Separated Architecture Infographic

![nwtop privilege-separated architecture showing Linux kernel sources, capability-restricted nwtop-collector worker threads, stdio JSON IPC protocol v1, and unprivileged terminal UI](docs/media/architecture.svg)

---

## Architecture & How It Works

nwtop is designed around strict least-privilege boundaries, bounded memory, and honest observability: if a packet is dropped, a socket owner cannot be proven, or the capture helper fails, nwtop reports the gap rather than hiding it or falling back to guesses.

### 1. Collection & Privilege-Separation Pipeline

```mermaid
flowchart LR
    subgraph Kernel["Linux Kernel Sources"]
        KNET["/proc/net/dev + sysfs + getifaddrs"]
        KPCAP["AF_PACKET via libpcap (snaplen 192 B)"]
        KPROC["/proc/PID/fd + /proc/net/{tcp,udp} + SOCK_DIAG"]
        KBPF["Optional CO-RE eBPF (23 hooks) + ctnetlink + rtnetlink"]
    end

    subgraph Helper["nwtop-collector (root:group, mode 0750)"]
        ENV["clearenv() + PR_SET_DUMPABLE=0 + RLIMIT_CORE=0"]
        CAP["pcap worker thread (drops to 0 caps after open)"]
        ATT["sampling + nwtop-attrib (250-500 ms, DAC_READ_SEARCH + SYS_PTRACE)"]
        EBPF["ebpf worker (opt, drops to 0 caps after attach)"]
        CT["conntrack worker (opt, retains NET_ADMIN only)"]
        IPC["Bounded stdio JSON-line server (protocol v1)"]
    end

    subgraph UI["nwtop UI (0 capabilities, regular user)"]
        CLI["Helper Client (10 s deadline + auto fallback)"]
        TUI["ratatui TUI + --once + --json"]
        CFG["XDG config.json (version 1, atomic 0600)"]
    end

    KNET --> ATT
    KPCAP --> CAP
    KPROC --> ATT
    KBPF -.-> EBPF
    KBPF -.-> CT
    ENV --> CAP
    ENV --> ATT
    CAP -->|"flow deltas + drops"| ATT
    EBPF -.->|"112 B event / 80 B pkt ABI"| ATT
    CT -.->|"NAT tuples + 6 s tombstones"| ATT
    ATT --> IPC
    IPC -->|"stdin / stdout pipes"| CLI
    CLI --> TUI
    CFG <--> TUI
```

### 2. Sampling, Attribution & Failure-Handling Sequence

```mermaid
sequenceDiagram
    participant U as User / Terminal
    participant UI as nwtop (unprivileged)
    participant H as nwtop-collector (helper)
    participant A as nwtop-attrib thread
    participant K as Linux Kernel

    U->>UI: Launch nwtop
    UI->>UI: Load XDG config.json, apply CLI & NO_COLOR overrides
    UI->>H: Spawn /usr/local/libexec/nwtop-collector --stdio (env_clear)
    H->>K: Open libpcap (non-promiscuous), clear env, drop capture caps
    H->>A: Spawn background attribution worker (inherits read caps)
    loop Every 250-500 ms (independent of UI interval)
        A->>K: Drain captured flow deltas before reading socket tables
        A->>K: Refresh /proc/net tables, /proc/PID/fd & SOCK_DIAG
        A->>A: Match exact endpoints, defer new owners (1-6 s), skip lower-device dups
    end
    loop Every UI refresh interval (0.1-60 s)
        UI->>H: Request { version: 1, interface }
        H-->>UI: Snapshot { elapsed, interfaces, processes, connections, capture }
        UI->>U: Render graph, bars, status line & table
    end
    alt Helper stalls (>10 s), exits, or is revoked
        UI->>UI: Stop helper & switch to direct --no-capture counters
        UI->>U: Show visible red/yellow notice in status row
    end
    U->>UI: q / F10 / Ctrl+C / SIGTERM / terminal POLLHUP
    UI->>U: Restore raw mode, alternate screen & cursor cleanly
```

### 3. TUI Input & Responsive Rendering Loop

```mermaid
flowchart TD
    IN["nwtop-input thread (avoids crossterm EOF spin)"] --> LOOP["Event loop (100 ms wake steps + POLLHUP check)"]
    SIG["SignalGuard (SIGINT, SIGTERM, SIGHUP)"] --> LOOP
    LOOP -->|"Key event"| KEY["App::handle_key()"]
    KEY -->|"Mutated field"| TOUCH["Record changed Field in touched set"]
    KEY -->|"F12"| SAVE["Write saved settings + touched fields only"]
    KEY -->|"F2 / F3 / F4 / F5 / F6"| OVL["Update overlay, filter, view, interface, or sort"]
    LOOP -->|"Timer elapsed"| DRAW["ui::render::draw()"]
    DRAW --> CHK{"Terminal >= 36 x 16?"}
    CHK -->|"No"| TINY["Show resize notice (q / F10 to quit)"]
    CHK -->|"Yes"| GRP["Draw Steps or Braille RX/TX graph (peak + 10%)"]
    GRP --> TBL{"Width breakpoint"}
    TBL -->|">= 94 cols"| WIDE["Full 7-col Process or Connection table"]
    TBL -->|"52-93 cols"| MED["5-col Process / 4-col Connection table"]
    TBL -->|"36-51 cols"| NAR["Compact 4-col table + short rate labels"]
```

### Repository Layout

```text
nwtop/
├── Cargo.toml                  # Crate manifest (Rust 1.88, edition 2024, optional ebpf feature)
├── build.rs                    # Compiles bpf/lifecycle.bpf.c only when --features ebpf is enabled
├── bpf/
│   ├── lifecycle.bpf.c         # 23 CO-RE hooks (socket lifecycle + socket-bound TCP/UDP IP packets)
│   └── README.md               # Kernel ABI (112 B lifecycle / 80 B packet), safety invariants
├── docs/
│   ├── capture-helper.md       # Helper installation, group checks, capabilities & revocation
│   ├── development.md          # Isolated Docker tests, QEMU/KVM eBPF suites, release workflow
│   ├── extended-attribution.md # Experimental eBPF backend scope, limits & requirements
│   ├── measurements.md         # Counter vs packet-capture boundaries & privacy rules
│   └── media/                  # README SVG graphics, curated screenshots & demo videos
├── scripts/
│   ├── install.sh              # Unprivileged installer -> ~/.local/bin/nwtop (SHA-256 receipt)
│   └── setup-capture.sh        # Builds as user, installs root-owned helper via pkexec/sudo
├── site/                       # Dependency-free static site deployed to https://nwtop.wutz.io
├── src/
│   ├── main.rs                 # CLI parsing, runtime overrides, helper fallback, terminal restore
│   ├── lib.rs                  # Public crate exports
│   ├── bin/nwtop-collector.rs  # Privileged helper binary (--stdio, clearenv, core dumps disabled)
│   ├── helper.rs               # Bounded stdio JSON protocol v1 (1 KiB req / 32 MiB resp)
│   ├── privilege.rs            # Per-thread Linux capset/capget + PR_SET_NO_NEW_PRIVS + clearenv
│   ├── config.rs               # XDG config discovery & atomic 0600 file I/O (symlink-safe)
│   ├── config/settings.rs      # Version 1 preference schema, defaults & validation
│   ├── model.rs                # Shared Snapshot, Interface, ProcessRow, ConnectionRow, CaptureNote
│   ├── i18n.rs                 # English & German UI strings + structured CaptureNote translation
│   ├── input.rs                # Dedicated nwtop-input thread + POLLHUP/POLLERR hang-up detection
│   ├── shutdown.rs             # Cooperative SIGINT / SIGTERM / SIGHUP signal handling
│   ├── collector.rs            # Snapshot sampling, worker orchestration & flow attribution
│   ├── collector/              # endpoints, interfaces, rows, status, event_owners, extended
│   ├── capture.rs              # Dynamic libloading libpcap session, fragment cache, drop deltas
│   ├── packet.rs               # Header-only IPv4/IPv6/VLAN/TCP/UDP parser (no payloads)
│   ├── sockets.rs              # Socket table, PID/start-time ownership & SOCK_DIAG queries
│   ├── conntrack.rs            # Optional ctnetlink NAT cache with 6 s tombstones & codec.rs
│   ├── events.rs               # Optional libbpf loader, ring consumer & ABI size assertions
│   ├── links.rs                # Optional rtnetlink veth discovery
│   └── ui/                     # App state, format units, demo.rs, render/{graph,overlays}.rs
└── tests/
    ├── Dockerfile              # Isolated Ubuntu test container (--network none)
    ├── live_capture.py         # Real IPv4/IPv6 TCP & UDP loopback capture test suite
    ├── short_lived.py          # Attribution of sockets closed inside one UI interval
    ├── helper.py               # Privilege separation, cross-user capture, stall fallback
    ├── terminal.py             # Terminal restore, signal exit & hang-up tests
    ├── setup.py                # F2 Setup navigation & config persistence tests
    ├── release_layout.sh       # Release tarball install path without Rust toolchain
    ├── ui_contract.rs          # 48 deterministic full-buffer UI rendering snapshots
    ├── extended.py / namespaces.py / adversarial.py / pressure.py  # VM-only eBPF suites
```

---

## Install

You need **Linux** (`x86_64` or `aarch64`, glibc `2.35+`, e.g., Ubuntu 22.04 or newer) and the **libpcap runtime** for packet capture. No `libpcap` development headers are required because `libpcap` is loaded dynamically at runtime via `libloading`.

### From a Release Archive

Release archives contain prebuilt standard (non-eBPF) `nwtop` and `nwtop-collector` binaries alongside the installer scripts, built on Ubuntu 22.04 for broad glibc `2.35+` compatibility:

```bash
# Ubuntu / Debian: capture runtime and setcap/getcap capability tools
sudo apt install libpcap0.8t64 libcap2-bin   # use libpcap0.8 on older releases

version=0.1.0 arch=$(uname -m)
curl -LO "https://github.com/itmitalles-software/nwtop/releases/download/v${version}/nwtop-${version}-${arch}-linux.tar.gz"
curl -LO "https://github.com/itmitalles-software/nwtop/releases/download/v${version}/SHA256SUMS"
sha256sum --check --ignore-missing SHA256SUMS

tar xzf "nwtop-${version}-${arch}-linux.tar.gz"
cd "nwtop-${version}-${arch}-linux"
./scripts/install.sh          # Installs ~/.local/bin/nwtop (no sudo)
./scripts/setup-capture.sh    # One-time pkexec/sudo prompt for the helper
nwtop
```

### From Source

Requires **Rust 1.88+** (edition 2024).

```bash
git clone https://github.com/itmitalles-software/nwtop.git
cd nwtop
./scripts/install.sh          # Builds release binary & installs ~/.local/bin/nwtop
./scripts/setup-capture.sh    # One-time pkexec/sudo prompt for /usr/local/libexec/nwtop-collector
nwtop
```

Make sure `~/.local/bin` is on your `PATH`. **Always start both scripts as your regular user, without `sudo`.** Both scripts refuse to overwrite untracked or modified binaries using SHA-256 receipts (`.nwtop-install.sha256` and `.nwtop-collector.sha256`).

Without `libpcap` or helper setup, `nwtop --no-capture` still works immediately — showing kernel interface counters and accessible socket rows while marking unavailable process rates as `-`.

### Optional Experimental eBPF Build (`--extended-attribution`)

For very short-lived sockets and container published ports across network namespaces, you can opt in to the source-only eBPF backend. It is **experimental, receives bug fixes only**, requires Linux with BTF + compatible tracing hooks (tested on x86_64 Linux 6.8), `libbpf.so.1`, `clang` (`bpfel` target), and `libbpf-dev`, and grants additional capabilities (`CAP_BPF`, `CAP_PERFMON`, `CAP_NET_ADMIN`):

```bash
sudo apt install clang libbpf-dev
./scripts/install.sh --extended-attribution
./scripts/setup-capture.sh --extended-attribution
```

Rerun both scripts **without** `--extended-attribution` to revert to the standard build and capability set. See [docs/extended-attribution.md](docs/extended-attribution.md) and [bpf/README.md](bpf/README.md) for full details.

---

## Getting Started & CLI Reference

```bash
nwtop                              # Monitor default-route interface (1 s interval, 60 s history)
nwtop -i eth0                      # Monitor a specific interface
nwtop --interface all              # Aggregate across interfaces (includes virtual links)
nwtop -d 0.5 --history 90          # 0.5 s refresh, 90 s visible history
nwtop --bits                       # Display rates in bits/s instead of bytes/s
nwtop --bytes                      # Override saved bit/s preference for this run
nwtop --no-color                   # Start in monochrome (also respects non-empty NO_COLOR)
nwtop --no-capture                 # Interface counters & accessible sockets only (no helper)
nwtop --once                       # Print one tabular snapshot after one interval and exit
nwtop --json                       # Print one pretty-printed JSON Snapshot and exit
nwtop --demo                       # Explicit synthetic UI preview clearly labeled DEMO
```

### Complete CLI Options

| Flag | Argument | Default | Description |
| --- | --- | --- | --- |
| `-i`, `--interface` | `<INTERFACE>` | Auto (default route) | Network interface to monitor; `all` aggregates across links (including virtual links) |
| `-d`, `--interval` | `<INTERVAL>` | `1.0` s | Refresh interval in seconds (`0.1` to `60.0`) |
| `--history` | `<HISTORY>` | `60` s | Visible graph history window in seconds (`10` to `600`) |
| `-b`, `--bits` | — | Off (`bytes/s`) | Display rates in bits/s (conflicts with `--bytes`) |
| `--bytes` | — | Off | Override saved bits/s preference and display bytes/s |
| `--no-color` | — | Color enabled | Disable ANSI colors for this run (also toggleable in `F2` Setup) |
| `--no-capture` | — | Capture enabled | Inspect kernel counters and accessible sockets without invoking the helper |
| `--once` | — | Off | Wait one refresh interval, print a single text snapshot, and exit |
| `--json` | — | Off | Wait one refresh interval, print a single JSON `Snapshot`, and exit |
| `--demo` | — | Off | Preview UI with synthetic RFC 5737 data clearly marked `DEMO` |
| `-h`, `--help` | — | — | Print help (always English) |
| `-V`, `--version` | — | — | Print version (`nwtop 0.1.0`) |

All CLI flags apply **only to the current run** and are never written to `config.json` by `F12` unless you explicitly change that setting inside the UI or Setup. Early downstream pipe exits (`nwtop --json | head`) exit cleanly without broken-pipe errors.

---

## Keyboard Controls & F2 Setup

| Key | Action |
| --- | --- |
| `F1` / `?` | Open Help (scroll with `↑` / `↓`, `Page Up` / `Page Down`; `Esc` closes) |
| `F2` | Open Setup (`General`, `Interface`, `Chart`, `Processes`) |
| `F3` / `/` | Search PID, user, command, or endpoint (`Enter` applies, `Esc` clears) |
| `F4` / `c` | Toggle between **Processes** and **Connections** views |
| `F5` / `i` | Open interface picker (`↑` / `↓` + `Enter`, `Esc` closes) |
| `F6` | Open sort picker (`traffic`, `RX`, `TX`, `total`, `PID`, `command`); `s` cycles directly |
| `F9` / `Space` | Pause or resume live updates |
| `F12` | Save current user-modified preferences to `config.json` |
| `Tab` / `Shift+Tab` | Cycle active interfaces and loopback |
| `b` | Toggle bytes/s ↔ bits/s |
| `↑` / `↓`, `k` / `j` | Move selection through the table |
| `Page Up` / `Page Down`, `Home` / `End` | Page or jump to start/end of table |
| `q` / `F10` / `Ctrl+C` | Quit (`q` closes overlays; `F10` returns from Setup) |

### F2 Setup Categories

Navigate categories with `↑` / `↓`, enter options with `Tab` or `→`, return with `←`, and change values with `Enter`, `Space`, `+`, or `-`. Changes take effect immediately; **`F10` or `Esc`** returns to monitoring, and **`F12`** persists changes.

- **General**: Color (`[*]` / `[ ]`), Update interval (`0.1s`–`60.0s`), Rates in bits/s, Language (`Auto` / `English` / `Deutsch`).
- **Interface**: `Auto` (follows default route at startup), `All interfaces`, or any discovered device with current link state.
- **Chart**: Show graph (hide to give the table full height), History (`10s`–`600s`), Drawing (`Steps` / `Braille`), Receive color, Send color (`Green`, `Yellow`, `Cyan`, `Red`, `Blue`, `Magenta`, `White`).
- **Processes**: View (`Processes` / `Connections`), Sort by, Show idle rows.

---

## Configuration File & Environment Variables

Settings are stored as versioned JSON (schema version `1`) at `$XDG_CONFIG_HOME/nwtop/config.json`, falling back to `~/.config/nwtop/config.json` when `XDG_CONFIG_HOME` is unset, empty, or relative. Files are written atomically with private (`0600`) permissions, symlink checks, and a `64 KiB` size cap.

```json
{
  "version": 1,
  "interface": null,
  "interval_ms": 1000,
  "history_seconds": 60,
  "bits": false,
  "color": true,
  "show_graph": true,
  "graph_style": "steps",
  "rx_color": "green",
  "tx_color": "yellow",
  "connections": false,
  "sort": "traffic",
  "show_idle": true,
  "language": "auto"
}
```

| Field | Valid Values | Default |
| --- | --- | --- |
| `version` | `1` (unsupported versions warn & use defaults) | `1` |
| `interface` | `null` (auto), `"all"`, or valid Linux interface name (`< IFNAMSIZ`, no `/`, `:`, or whitespace) | `null` |
| `interval_ms` | `100` – `60000` | `1000` |
| `history_seconds` | `10` – `600` | `60` |
| `bits` / `color` / `show_graph` / `connections` / `show_idle` | `true` / `false` | `false` / `true` / `true` / `false` / `true` |
| `graph_style` | `"steps"` \| `"braille"` | `"steps"` |
| `rx_color` / `tx_color` | `"green"` \| `"yellow"` \| `"cyan"` \| `"red"` \| `"blue"` \| `"magenta"` \| `"white"` | `"green"` / `"yellow"` |
| `sort` | `"traffic"` \| `"receive"` \| `"send"` \| `"total"` \| `"pid"` \| `"name"` | `"traffic"` |
| `language` | `"auto"` \| `"en"` \| `"de"` | `"auto"` |

**Unknown keys** (such as future options or typos) emit a warning and are preserved when saving with `F12`. Running `nwtop` as `root` refuses to save into a settings directory owned by another user (e.g., after `sudo -E nwtop`).

### Environment Variables

| Variable | Effect |
| --- | --- |
| `XDG_CONFIG_HOME` | Base config directory if set and absolute (otherwise `$HOME/.config`) |
| `HOME` | Fallback base directory for settings when `XDG_CONFIG_HOME` is absent |
| `NO_COLOR` | Any non-empty value starts the UI in monochrome (runtime only; never persisted) |
| `LC_ALL`, `LC_MESSAGES`, `LANG` | Used when `language` is `"auto"` (`de*` selects German, otherwise English) |
| `NWTOP_BPF_CLANG` | Optional custom `clang` binary for `--features ebpf` builds in `build.rs` and installer scripts |

---

## What the Numbers Mean (Measurement Boundaries)

- **Interface rates** come strictly from Linux kernel byte counters (`/proc/net/dev`). Totals are cumulative since boot and include link-layer overhead and non-TCP/UDP protocols.
- **Process and connection rates** come strictly from captured TCP/UDP **IP packet lengths** correlated with socket inodes and `(PID, start_time)`. **Socket queue lengths are never used as traffic estimates.**
- **No silent fabrication:** Missing permissions, dropped packets (`pcap_stats` deltas), unreadable packets, and unattributed traffic stay visible as warnings or `[unattributed]` rows — never filled with demo data.
- **Stacked virtual links (`--interface all`):** Host traffic observed on a bridge port, bond slave, or VLAN parent is skipped in `all` rows to prevent double-counting, while remaining visible when you select that specific link.
- **Attribution limits:** Short-lived, shared, or overlapping socket incarnations may stay unattributed. Equally matching `SO_REUSEPORT` sockets owned by a single process credit that process without attributing a single connection row. Wildcard-only matches to a `docker-proxy` listener on non-loopback links stay unattributed because `AF_PACKET` sees published-port traffic before Docker DNAT. IPv6 wildcard sockets match IPv4 only when `SOCK_DIAG` confirms dual-stack mode (`V6ONLY = 0`).
- **Privacy:** Packet parsing inspects headers only (`snaplen = 192` bytes); payloads are never retained or logged, and nwtop never performs DNS lookups.

See [docs/measurements.md](docs/measurements.md) for the complete reference.

---

## Security & Privilege Model

The terminal UI holds **zero Linux capabilities**. Only `/usr/local/libexec/nwtop-collector` receives file capabilities, and it is strictly restricted:

- Owned by `root`, mode `0750`, executable only by `root` and your primary group. Because **every member of that group can monitor system-wide network metadata**, `scripts/setup-capture.sh` refuses shared groups (e.g., `users` or `domain users`) unless you explicitly pass `--allow-shared-group`, and refuses silently taking access from another group unless you pass `--reassign-group`.
- Clears its entire environment (`clearenv()`, sets only `LANG=C`) before loading `libpcap` (preventing driver-loading env injection such as `libibverbs`).
- Disables core dumps (`PR_SET_DUMPABLE = 0` and `RLIMIT_CORE = 0`) so transient packet headers cannot hit disk.
- Drops per-thread capabilities and locks `PR_SET_NO_NEW_PRIVS = 1`:
  - **Standard build (`CAP_NET_RAW`, `CAP_DAC_READ_SEARCH`, `CAP_SYS_PTRACE`)**: capture worker drops to **0** capabilities after opening the socket; sampling and `nwtop-attrib` keep only `DAC_READ_SEARCH` + `SYS_PTRACE`.
  - **Extended eBPF build (adds `CAP_BPF`, `CAP_PERFMON`, `CAP_NET_ADMIN`)**: BPF worker drops to **0** capabilities after attaching all 23 hooks; `conntrack` worker retains only `NET_ADMIN`.
- Communicates solely over private `stdin`/`stdout` pipes (no socket, no daemon, `1 KiB` request cap, `32 MiB` reply cap, `10 s` reply timeout) and exits when the UI closes.

To **revoke capture access** at any time:

```bash
sudo rm -f /usr/local/libexec/nwtop-collector /usr/local/libexec/.nwtop-collector.sha256
```

Full details: [docs/capture-helper.md](docs/capture-helper.md).

---

## Development

### Core Local Checks

```bash
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --release --locked
shellcheck scripts/*.sh tests/*.sh
bash tests/release_layout.sh target/release
python3 tests/terminal.py target/release/nwtop
python3 tests/setup.py target/release/nwtop
```

### Optional eBPF Backend Checks

```bash
cargo clippy --locked --all-targets --features ebpf -- -D warnings
cargo test --locked --features ebpf
cargo build --release --locked --features ebpf
```

### Isolated Capture & Helper Tests (Docker)

These run real IPv4/IPv6 TCP and UDP traffic inside a read-only mount with `--network none`:

```bash
docker build -t nwtop-test tests
docker run --rm --network none -v "$PWD:/work:ro" nwtop-test \
  python3 tests/live_capture.py target/release/nwtop
docker run --rm --network none -v "$PWD:/work:ro" nwtop-test \
  python3 tests/short_lived.py target/release/nwtop
docker run --rm --network none --cap-add DAC_READ_SEARCH --cap-add SYS_PTRACE \
  -v "$PWD:/work:ro" nwtop-test \
  python3 tests/helper.py --isolated target/release/nwtop target/release/nwtop-collector
```

### CI, Releases & Website

- **CI ([`.github/workflows/ci.yml`](.github/workflows/ci.yml))**: `cargo fmt`, Clippy and tests for both default and `--features ebpf` modes, Rust `1.88.0` MSRV checks, release builds, terminal/Setup tests, isolated Docker capture/short-lived/helper tests, `shellcheck`, release layout test, and `cargo audit`.
- **Releases ([`.github/workflows/release.yml`](.github/workflows/release.yml))**: Pushing a `vX.Y.Z` tag matching `Cargo.toml` builds standard `x86_64` and `aarch64` archives on Ubuntu 22.04 (glibc 2.35+), smoke-tests `--version` and `--no-capture --once`, generates `SHA256SUMS`, and publishes a GitHub Release.
- **Website ([`.github/workflows/pages.yml`](.github/workflows/pages.yml))**: Deploys the dependency-free static [`site/`](site/) directory to [https://nwtop.wutz.io](https://nwtop.wutz.io) on pushes to `main`.

See [docs/development.md](docs/development.md) for VM-only eBPF suites (`tests/extended.py`, `tests/namespaces.py`, `tests/adversarial.md`, `tests/pressure.py`) and [AGENTS.md](AGENTS.md) for contributor invariants.

---

## Project Status, Roadmap & Limitations

- **Current version:** `v0.1.0` (`main` branch, public).
- **Test baseline:** 166 default Rust tests / 176 with `--features ebpf`, plus Python integration harnesses, deterministic UI buffer contract tests (`tests/ui_contract.rs` — 48 buffers), and isolated Docker suites.
- **Experimental eBPF scope:** `--features ebpf` is maintained for bug fixes only and is not included in release tarballs. Its kernel integration suites (`tests/namespaces.py`, `tests/extended.py`, `tests/adversarial.md`, `tests/pressure.py`) target x86_64 Linux 6.8 in a disposable QEMU/KVM guest.
- **Open GitHub Issues:**
  - [#25](https://github.com/itmitalles-software/nwtop/issues/25) — Remove `nettop` legacy config migration in `0.2`
  - [#26](https://github.com/itmitalles-software/nwtop/issues/26) — Distribution packages (`.deb`, AUR)
  - [#27](https://github.com/itmitalles-software/nwtop/issues/27) — Share privilege, shutdown, helper, and setup code with sibling monitor `dftop`
  - [#29](https://github.com/itmitalles-software/nwtop/issues/29)–[#31](https://github.com/itmitalles-software/nwtop/issues/31) — Minor follow-ups from the [#22](https://github.com/itmitalles-software/nwtop/issues/22) module-boundary refactor (including step-graph label width byte vs char count and startup fallback error context)

---

## Upgrading from nettop

The project, executable, and helper were renamed from `nettop` / `nettop-collector` to **`nwtop` / `nwtop-collector`**, and the website moved to [https://nwtop.wutz.io](https://nwtop.wutz.io).

1. Rerun both `./scripts/install.sh` and `./scripts/setup-capture.sh` (from a release archive or source checkout).
2. Existing `nettop/config.json` preferences are still read automatically when no `nwtop/config.json` exists; saving with `F12` writes `nwtop/config.json` and leaves the old file intact (this migration is planned for removal in `0.2`, see [Issue #25](https://github.com/itmitalles-software/nwtop/issues/25)).
3. After verifying `nwtop`, remove the legacy binaries and helper receipts:

```bash
rm -f ~/.local/bin/nettop ~/.local/bin/.nettop-install.sha256
sudo rm -f /usr/local/libexec/nettop-collector /usr/local/libexec/.nettop-collector.sha256
```

---

## License

Copyright (C) 2026 itmitalles

`nwtop` is free software: you can redistribute it and/or modify it under the terms of the **GNU General Public License as published by the Free Software Foundation, either version 3 of the License, or (at your option) any later version** (SPDX: `GPL-3.0-or-later`).

`nwtop` is distributed in the hope that it will be useful, but WITHOUT ANY WARRANTY; without even the implied warranty of MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See [LICENSE](LICENSE) for the full license text.

---

<p align="center">
  <sub>No affiliation with other projects named <em>nettop</em> or <em>ntop</em>. Inspired by <a href="https://github.com/htop-dev/htop">htop</a> and <a href="https://github.com/Syllo/nvtop">nvtop</a>.</sub>
</p>
