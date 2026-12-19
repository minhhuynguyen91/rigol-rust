use crate::types::{PortOption, PsuEvent, UiCommand};
use serialport::SerialPortType;
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::Duration;

const SCPI_DELAY: Duration = Duration::from_millis(100);
const AUTO_POLL_INTERVAL: Duration = Duration::from_millis(500);

#[cfg(windows)]
fn windows_friendly_names() -> HashMap<String, String> {
  use std::ptr;
  use windows_sys::Win32::Devices::DeviceAndDriverInstallation::{
    SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInfo, SetupDiGetClassDevsW,
    SetupDiGetDeviceRegistryPropertyW, DIGCF_PRESENT, GUID_DEVCLASS_PORTS,
    SPDRP_FRIENDLYNAME, SP_DEVINFO_DATA,
  };
  use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;

  let mut map = HashMap::new();

  unsafe {
    let dev_info = SetupDiGetClassDevsW(
      &GUID_DEVCLASS_PORTS,
      ptr::null(),
      ptr::null_mut(),
      DIGCF_PRESENT,
    );
    if dev_info == INVALID_HANDLE_VALUE as isize {
      return map;
    }

    let mut index = 0;
    let mut dev_data: SP_DEVINFO_DATA = std::mem::zeroed();
    dev_data.cbSize = std::mem::size_of::<SP_DEVINFO_DATA>() as u32;

    while SetupDiEnumDeviceInfo(dev_info, index, &mut dev_data) != 0 {
      index += 1;
      let mut buf = [0u16; 256];
      let mut required_size = 0u32;

      let ok = SetupDiGetDeviceRegistryPropertyW(
        dev_info,
        &dev_data,
        SPDRP_FRIENDLYNAME,
        ptr::null_mut(),
        buf.as_mut_ptr() as *mut u8,
        (buf.len() * 2) as u32,
        &mut required_size,
      );

      if ok != 0 {
        let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        let friendly = String::from_utf16_lossy(&buf[..len]);

        if let (Some(start), Some(end)) =
          (friendly.rfind('('), friendly.rfind(')'))
        {
          if start < end {
            let com_name = friendly[start + 1..end].trim().to_string();
            map.insert(com_name, friendly);
          }
        }
      }
    }

    SetupDiDestroyDeviceInfoList(dev_info);
  }

  map
}

#[cfg(not(windows))]
fn windows_friendly_names() -> HashMap<String, String> {
  HashMap::new()
}

pub fn scan_ports() -> Vec<PortOption> {
  let win_names = windows_friendly_names();

  serialport::available_ports()
    .unwrap_or_default()
    .into_iter()
    .filter(|p| {
      if cfg!(target_os = "macos") {
        p.port_name.starts_with("/dev/cu.")
      } else if cfg!(target_os = "linux") {
        p.port_name.starts_with("/dev/ttyUSB")
          || p.port_name.starts_with("/dev/ttyACM")
      } else {
        true
      }
    })
    .map(|p| {
      let label = if let Some(friendly) = win_names.get(&p.port_name) {
        friendly.clone()
      } else {
        let description = match &p.port_type {
          SerialPortType::UsbPort(info) => {
            info.product.clone().unwrap_or_default()
          }
          _ => String::new(),
        };

        if description.is_empty() {
          p.port_name.clone()
        } else {
          format!("{} - {}", p.port_name, description)
        }
      };

      PortOption {
        port_name: p.port_name,
        label,
      }
    })
    .collect()
}

/// Opens the port, executes one or more SCPI writes, and closes immediately on drop.
fn send_commands(
  port_name: &str,
  baud: u32,
  cmds: &[String],
) -> Result<(), String> {
  let mut port = serialport::new(port_name, baud)
    .timeout(Duration::from_millis(500))
    .open()
    .map_err(|e| format!("Port busy or unavailable ({}): {}", port_name, e))?;

  for cmd in cmds {
    let formatted = format!("{}\n", cmd.trim());
    port
      .write_all(formatted.as_bytes())
      .map_err(|e| format!("Write error: {}", e))?;
    port.flush().map_err(|e| format!("Flush error: {}", e))?;
    thread::sleep(SCPI_DELAY);
  }

  Ok(())
}

/// Opens the port, sends a query, reads one line, and closes immediately on drop.
fn query_command(
  port_name: &str,
  baud: u32,
  cmd: &str,
) -> Result<String, String> {
  let mut port = serialport::new(port_name, baud)
    .timeout(Duration::from_millis(500))
    .open()
    .map_err(|e| format!("Port busy or unavailable ({}): {}", port_name, e))?;

  let formatted = format!("{}\n", cmd.trim());
  port
    .write_all(formatted.as_bytes())
    .map_err(|e| format!("Write error: {}", e))?;
  port.flush().map_err(|e| format!("Flush error: {}", e))?;
  thread::sleep(SCPI_DELAY);

  let mut reader = BufReader::new(&mut port);
  let mut response = String::new();
  reader
    .read_line(&mut response)
    .map_err(|e| format!("Read timeout/error: {}", e))?;

  Ok(response.trim().to_string())
}

fn poll_once(
  port: &str,
  baud: u32,
  evt_tx: &Sender<PsuEvent>,
  update_status: bool,
) {
  match query_command(port, baud, ":MEAS:ALL? CH1") {
    Ok(line) => {
      let parts: Vec<&str> = line.split(',').collect();
      if parts.len() == 3 {
        let _ = evt_tx.send(PsuEvent::Measurement {
          v: parts[0].into(),
          i: parts[1].into(),
          p: parts[2].into(),
        });
        if update_status {
          let _ = evt_tx.send(PsuEvent::Status(
            "Measurement updated (port released)".into(),
          ));
        }
      } else {
        let _ =
          evt_tx.send(PsuEvent::Status(format!("Unexpected reply: {}", line)));
      }
    }
    Err(err) => {
      let _ = evt_tx.send(PsuEvent::Status(err));
    }
  }
}

pub fn spawn_serial_worker(
  cmd_rx: Receiver<UiCommand>,
  evt_tx: Sender<PsuEvent>,
) {
  thread::spawn(move || {
    let mut auto_poll = false;
    let mut poll_port = String::new();
    let mut poll_baud = 9600;

    loop {
      let next_cmd = if auto_poll {
        match cmd_rx.recv_timeout(AUTO_POLL_INTERVAL) {
          Ok(cmd) => Some(cmd),
          Err(RecvTimeoutError::Timeout) => {
            poll_once(&poll_port, poll_baud, &evt_tx, false);
            None
          }
          Err(RecvTimeoutError::Disconnected) => break,
        }
      } else {
        match cmd_rx.recv() {
          Ok(cmd) => Some(cmd),
          Err(_) => break,
        }
      };

      if let Some(cmd) = next_cmd {
        match cmd {
          UiCommand::TestConnection { port, baud } => {
            match query_command(&port, baud, "*IDN?") {
              Ok(idn) => {
                let _ = evt_tx.send(PsuEvent::Status(format!(
                  "OK: {} (port released)",
                  idn
                )));
              }
              Err(err) => {
                let _ = evt_tx.send(PsuEvent::Status(err));
              }
            }
          }
          UiCommand::Set {
            port,
            baud,
            voltage,
            current,
          } => {
            let scpi = format!(":APPL CH1,{:.3},{:.3}", voltage, current);
            match send_commands(&port, baud, &[scpi]) {
              Ok(()) => {
                let _ = evt_tx.send(PsuEvent::Status(format!(
                  "Applied {:.3} V, {:.3} A (port released)",
                  voltage, current
                )));
              }
              Err(err) => {
                let _ = evt_tx.send(PsuEvent::Status(err));
              }
            }
          }
          UiCommand::Output { port, baud, on } => {
            let state = if on { "ON" } else { "OFF" };
            let scpi = format!(":OUTP CH1,{}", state);
            match send_commands(&port, baud, &[scpi]) {
              Ok(()) => {
                let _ = evt_tx.send(PsuEvent::Status(format!(
                  "Output {} (port released)",
                  state
                )));
              }
              Err(err) => {
                let _ = evt_tx.send(PsuEvent::Status(err));
              }
            }
          }
          UiCommand::SetOvp {
            port,
            baud,
            value,
            enabled,
          } => {
            let state = if enabled { "ON" } else { "OFF" };
            let cmds = vec![
              format!(":OUTP:OVP:VAL CH1,{:.3}", value),
              format!(":OUTP:OVP CH1,{}", state),
            ];
            match send_commands(&port, baud, &cmds) {
              Ok(()) => {
                let _ = evt_tx.send(PsuEvent::Status(format!(
                  "OVP {:.3} V {} (port released)",
                  value, state
                )));
              }
              Err(err) => {
                let _ = evt_tx.send(PsuEvent::Status(err));
              }
            }
          }
          UiCommand::SetOcp {
            port,
            baud,
            value,
            enabled,
          } => {
            let state = if enabled { "ON" } else { "OFF" };
            let cmds = vec![
              format!(":OUTP:OCP:VAL CH1,{:.3}", value),
              format!(":OUTP:OCP CH1,{}", state),
            ];
            match send_commands(&port, baud, &cmds) {
              Ok(()) => {
                let _ = evt_tx.send(PsuEvent::Status(format!(
                  "OVA/OCP {:.3} A {} (port released)",
                  value, state
                )));
              }
              Err(err) => {
                let _ = evt_tx.send(PsuEvent::Status(err));
              }
            }
          }
          UiCommand::Measure { port, baud } => {
            poll_once(&port, baud, &evt_tx, true);
          }
          UiCommand::SetAutoPoll {
            enabled,
            port,
            baud,
          } => {
            auto_poll = enabled;
            poll_port = port;
            poll_baud = baud;
            let msg = if enabled {
              "Auto-Poll ON (opens/closes every 500ms)"
            } else {
              "Auto-Poll OFF (port closed & shared)"
            };
            let _ = evt_tx.send(PsuEvent::Status(msg.into()));
          }
        }
      }
    }
  });
}