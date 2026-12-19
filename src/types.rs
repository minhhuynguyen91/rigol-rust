#[derive(Debug, Clone)]
pub enum UiCommand {
    TestConnection { port: String, baud: u32 },
    Set { port: String, baud: u32, voltage: f64, current: f64 },
    Output { port: String, baud: u32, on: bool },
    SetOvp { port: String, baud: u32, value: f64, enabled: bool },
    SetOcp { port: String, baud: u32, value: f64, enabled: bool },
    Measure { port: String, baud: u32 },
    SetAutoPoll { enabled: bool, port: String, baud: u32 },
}

#[derive(Debug, Clone)]
pub enum PsuEvent {
    Status(String),
    Measurement { v: String, i: String, p: String },
}

#[derive(Debug, Clone, PartialEq)]
pub struct PortOption {
    pub port_name: String,
    pub label: String,
}
