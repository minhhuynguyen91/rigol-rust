# Rigol DP700 Power Supply Control (Rust GUI)

A lightweight, cross-platform desktop GUI for controlling **Rigol DP700 series** programmable DC power supplies (DP711 / DP712) over RS232 using SCPI commands. Built in pure Rust with [`eframe` / `egui`](https://github.com) (`glow` OpenGL backend) and [`serialport`](https://github.com).

## Features

- **Port-Sharing (Open-Per-Command) Architecture:** Opens the serial port only for the duration of a single SCPI command or measurement and releases it immediately afterward—allowing external Python scripts, CLI tools, or serial monitors to share the same COM / `/dev/cu.*` port without `Access Denied` or `Resource Busy` conflicts.
- **Cross-Platform Port Discovery:**
  - **Windows:** Uses Windows SetupAPI (`SPDRP_FRIENDLYNAME`) to display full Device Manager names (e.g., `Communications Port (COM1)`, `USB-SERIAL CH340 (COM4)`).
  - **macOS:** Filters automatically for `/dev/cu.*` callout serial devices to avoid modem DCD blocking.
  - **Linux:** Detects `/dev/ttyUSB*` and `/dev/ttyACM*` serial adapters.
- **Native 24-Hour Local Machine Clock (`HH:MM:SS.cc`):** Reads the exact OS wall-clock time directly from the local system (`GetLocalTime` on Windows, `localtime_r` on macOS/Linux) with hundredths-of-a-second precision.
- **On-Demand & Optional Auto-Poll Telemetry:** Read live **Voltage (V)**, **Current (A)**, and **Power (W)** manually with **Read Now**, or toggle **Auto-Poll (100ms)** for continuous monitoring while still releasing the port between cycles.
- **Output & Setpoint Control:** Set voltage (`0–50 V`) and current (`0–5 A`) limits and toggle channel output (`ON` / `OFF`).
- **Hardware Protection (OVP & OCP / OVA):** Configure and toggle Over-Voltage Protection (`OVP`) and Over-Current Protection (`OCP` / `OVA`) limits directly from the interface.
- **Standalone Single Binary:** Compiles to a single native executable with zero external runtime dependencies.

## Hardware Setup

1. **Cable Requirement:** The Rigol DP700 rear DB9 RS232 port is wired as DTE. Use a **null-modem (crossover) RS232 cable or adapter** between your USB-to-Serial converter and the power supply.
2. **Power Supply Settings:** On the DP700 front panel, navigate to **`Utility` -> `RS232`** and verify the serial configuration matches the app defaults:
   - **Baud Rate:** `9600`
   - **Data Bits:** `8`
   - **Parity:** `None`
   - **Stop Bits:** `1`
   - **Flow Control:** `None`
3. **Drivers:**
   - **macOS / Windows:** FTDI adapters usually work out of the box. If using a CH340-based adapter and no port appears, install the [WCH CH34x VCP Driver](https://wch-ic.com).
   - **Linux:** Ensure your user is in the `dialout` group (`sudo usermod -aG dialout $USER`).

## Project Structure

```text
rigol-dp700-cli/
├── Cargo.toml
└── src/
    ├── main.rs            # Entry point & native window configuration
    ├── clock.rs           # Native OS 24-hour local machine clock (Windows/Unix)
    ├── types.rs           # Shared UI commands, PSU events & port structs
    ├── ui.rs              # eframe/egui state management & UI rendering
    └── serial/
        ├── mod.rs         # Open-per-command SCPI I/O & background worker
        ├── windows.rs     # Windows SetupAPI Device Manager port discovery
        └── unix.rs        # macOS (/dev/cu.*) & Linux (/dev/tty*) port discovery
```

## Getting Started

### Prerequisites

- [Rust toolchain](https://rust-lang.org) (`cargo` and `rustc`)
- **Linux only:** System development headers for `serialport` and `egui`:
  ```bash
  sudo apt-get update && sudo apt-get install -y \
    libudev-dev libgtk-3-dev libxcb-render0-dev \
    libxcb-shape0-dev libxcb-xfixes0-dev libxkbcommon-dev libssl-dev
  ```

### Run Locally

```bash
git clone <your-repo-url>
cd rigol-dp700-cli
cargo run --release
```

## Building Cross-Platform Releases

### Native Build (Current OS)

```bash
cargo build --release
```

The compiled binary will be located at:
- **macOS / Linux:** `target/release/rigol-dp700-cli`
- **Windows:** `target/release/rigol-dp700-cli.exe` *(runs without a background console window)*

### Cross-Compile for Windows from macOS (`cargo-xwin`)

```bash
cargo install cargo-xwin
rustup target add x86_64-pc-windows-msvc
cargo xwin build --release --target x86_64-pc-windows-msvc
```

Output executable: `target/x86_64-pc-windows-msvc/release/rigol-dp700-cli.exe`

## SCPI Commands Used

| Action | SCPI Command |
| :--- | :--- |
| Device Identification | `*IDN?` |
| Set Voltage & Current | `:APPL CH1,<voltage>,<current>` |
| Toggle Channel Output | `:OUTP CH1,<ON\|OFF>` |
| Query Live V / A / W | `:MEAS:ALL? CH1` |
| Set & Toggle OVP | `:OUTP:OVP:VAL CH1,<v>` & `:OUTP:OVP CH1,<ON\|OFF>` |
| Set & Toggle OCP (OVA) | `:OUTP:OCP:VAL CH1,<a>` & `:OUTP:OCP CH1,<ON\|OFF>` |

## License

MIT License — feel free to modify and distribute for personal or lab use.
