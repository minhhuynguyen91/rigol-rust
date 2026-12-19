#[derive(Debug, Clone)]
pub enum UiCommand {
    Connect { port: String, baud: u32 },
    Disconnect,
    Set { voltage: f64, current: f64 },
    Output(bool),
    SetOvp { value: f64, enabled: bool },
    SetOcp { value: f64, enabled: bool },
}

#[derive(Debug, Clone)]
pub enum PsuEvent {
    Connected(String),
    Disconnected(String),
    Measurement { v: String, i: String, p: String },
}

#[derive(Debug, Clone, PartialEq)]
pub struct PortOption {
    pub port_name: String,
    pub label: String,
}
