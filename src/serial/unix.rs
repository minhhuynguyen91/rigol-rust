use crate::types::PortOption;
use serialport::SerialPortType;

fn is_supported_port(name: &str) -> bool {
    #[cfg(target_os = "macos")]
    {
        name.starts_with("/dev/cu.")
    }
    #[cfg(not(target_os = "macos"))]
    {
        name.starts_with("/dev/ttyUSB") || name.starts_with("/dev/ttyACM")
    }
}

pub fn scan_ports() -> Vec<PortOption> {
    serialport::available_ports()
        .unwrap_or_default()
        .into_iter()
        .filter(|p| is_supported_port(&p.port_name))
        .map(|p| {
            let description = match &p.port_type {
                SerialPortType::UsbPort(info) => info.product.clone().unwrap_or_default(),
                _ => String::new(),
            };

            let label = if description.is_empty() {
                p.port_name.clone()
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
