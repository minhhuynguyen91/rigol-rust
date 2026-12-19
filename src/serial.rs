use crate::types::{PortOption, PsuEvent, UiCommand};
use serialport::{SerialPort, SerialPortType};
use std::io::{BufRead, BufReader, Write};
use std::sync::mpsc::{Receiver, Sender};
use std::thread;
use std::time::Duration;

const SCPI_DELAY: Duration = Duration::from_millis(100);
const POLL_INTERVAL: Duration = Duration::from_millis(200);

pub fn scan_ports() -> Vec<PortOption> {
    serialport::available_ports()
        .unwrap_or_default()
        .into_iter()
        .filter(|p| {
            if cfg!(target_os = "macos") {
                p.port_name.starts_with("/dev/cu.")
            } else if cfg!(target_os = "linux") {
                p.port_name.starts_with("/dev/ttyUSB") || p.port_name.starts_with("/dev/ttyACM")
            } else {
                true
            }
        })
        .map(|p| {
            let description = match &p.port_type {
                SerialPortType::UsbPort(info) => info.product.clone().unwrap_or_default(),
                _ => String::new(),
            };

            let label = if description.is_empty() {
                p.port_name.clone()
            } else if description.contains(&p.port_name) {
                description
            } else {
                format!("{} - {}", p.port_name, description)
            };

            PortOption {
                port_name: p.port_name,
                label,
            }
        })
        .collect()
}

struct RigolDriver {
    port: Box<dyn SerialPort>,
}

impl RigolDriver {
    fn open(port_name: &str, baud: u32) -> serialport::Result<Self> {
        let port = serialport::new(port_name, baud)
            .timeout(Duration::from_millis(500))
            .open()?;
        Ok(Self { port })
    }

    fn send(&mut self, cmd: &str) -> std::io::Result<()> {
        let formatted = format!("{}\n", cmd.trim());
        self.port.write_all(formatted.as_bytes())?;
        self.port.flush()?;
        thread::sleep(SCPI_DELAY);
        Ok(())
    }

    fn query(&mut self, cmd: &str) -> std::io::Result<String> {
        self.send(cmd)?;
        let mut reader = BufReader::new(&mut self.port);
        let mut response = String::new();
        reader.read_line(&mut response)?;
        Ok(response.trim().to_string())
    }
}

pub fn spawn_serial_worker(cmd_rx: Receiver<UiCommand>, evt_tx: Sender<PsuEvent>) {
    thread::spawn(move || {
        let mut driver: Option<RigolDriver> = None;

        loop {
            while let Ok(cmd) = cmd_rx.try_recv() {
                match cmd {
                    UiCommand::Connect { port, baud } => match RigolDriver::open(&port, baud) {
                        Ok(mut dev) => {
                            let idn = dev.query("*IDN?").unwrap_or_else(|_| "Unknown Rigol PSU".into());
                            let _ = evt_tx.send(PsuEvent::Connected(idn));
                            driver = Some(dev);
                        }
                        Err(e) => {
                            let _ = evt_tx.send(PsuEvent::Disconnected(format!("Error: {}", e)));
                        }
                    },
                    UiCommand::Disconnect => {
                        driver = None;
                        let _ = evt_tx.send(PsuEvent::Disconnected("Disconnected".into()));
                    }
                    UiCommand::Set { voltage, current } => {
                        if let Some(dev) = driver.as_mut() {
                            let _ = dev.send(&format!(":APPL CH1,{:.3},{:.3}", voltage, current));
                        }
                    }
                    UiCommand::Output(on) => {
                        if let Some(dev) = driver.as_mut() {
                            let state = if on { "ON" } else { "OFF" };
                            let _ = dev.send(&format!(":OUTP CH1,{}", state));
                        }
                    }
                    UiCommand::SetOvp { value, enabled } => {
                        if let Some(dev) = driver.as_mut() {
                            let state = if enabled { "ON" } else { "OFF" };
                            let _ = dev.send(&format!(":OUTP:OVP:VAL CH1,{:.3}", value));
                            let _ = dev.send(&format!(":OUTP:OVP CH1,{}", state));
                        }
                    }
                    UiCommand::SetOcp { value, enabled } => {
                        if let Some(dev) = driver.as_mut() {
                            let state = if enabled { "ON" } else { "OFF" };
                            let _ = dev.send(&format!(":OUTP:OCP:VAL CH1,{:.3}", value));
                            let _ = dev.send(&format!(":OUTP:OCP CH1,{}", state));
                        }
                    }
                }
            }

            if let Some(dev) = driver.as_mut() {
                if let Ok(line) = dev.query(":MEAS:ALL? CH1") {
                    let parts: Vec<&str> = line.split(',').collect();
                    if parts.len() == 3 {
                        let _ = evt_tx.send(PsuEvent::Measurement {
                            v: parts[0].into(),
                            i: parts[1].into(),
                            p: parts[2].into(),
                        });
                    }
                }
            }

            thread::sleep(POLL_INTERVAL);
        }
    });
}
