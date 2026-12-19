use crate::serial::{scan_ports, spawn_serial_worker};
use crate::types::{PortOption, PsuEvent, UiCommand};
use eframe::egui;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Duration;

pub struct RigolApp {
    available_ports: Vec<PortOption>,
    selected_port: PortOption,
    baud_rate: u32,
    connected: bool,
    status_msg: String,

    target_v: f64,
    target_i: f64,
    output_on: bool,

    ovp_val: f64,
    ovp_on: bool,
    ocp_val: f64,
    ocp_on: bool,

    meas_v: String,
    meas_i: String,
    meas_p: String,

    cmd_tx: Sender<UiCommand>,
    evt_rx: Receiver<PsuEvent>,
}

impl RigolApp {
    pub fn new() -> Self {
        let (cmd_tx, cmd_rx) = mpsc::channel();
        let (evt_tx, evt_rx) = mpsc::channel();

        spawn_serial_worker(cmd_rx, evt_tx);

        let ports = scan_ports();
        let default_port = ports.first().cloned().unwrap_or_else(|| {
            let fallback = if cfg!(windows) {
                "COM3"
            } else if cfg!(target_os = "macos") {
                "/dev/cu.usbserial"
            } else {
                "/dev/ttyUSB0"
            };
            PortOption {
                port_name: fallback.into(),
                label: fallback.into(),
            }
        });

        Self {
            available_ports: ports,
            selected_port: default_port,
            baud_rate: 9600,
            connected: false,
            status_msg: "Disconnected".into(),
            target_v: 5.0,
            target_i: 1.0,
            output_on: false,
            ovp_val: 30.0,
            ovp_on: false,
            ocp_val: 5.0,
            ocp_on: false,
            meas_v: "0.000".into(),
            meas_i: "0.000".into(),
            meas_p: "0.000".into(),
            cmd_tx,
            evt_rx,
        }
    }

    fn process_events(&mut self) {
        while let Ok(evt) = self.evt_rx.try_recv() {
            match evt {
                PsuEvent::Connected(idn) => {
                    self.connected = true;
                    self.status_msg = format!("Connected: {}", idn);
                }
                PsuEvent::Disconnected(reason) => {
                    self.connected = false;
                    self.status_msg = reason;
                }
                PsuEvent::Measurement { v, i, p } => {
                    self.meas_v = v;
                    self.meas_i = i;
                    self.meas_p = p;
                }
            }
        }
    }

    fn render_connection_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label("Port:");
            egui::ComboBox::from_id_salt("port_select")
                .selected_text(&self.selected_port.label)
                .show_ui(ui, |ui| {
                    for p in &self.available_ports {
                        ui.selectable_value(&mut self.selected_port, p.clone(), &p.label);
                    }
                });

            if ui.button("Refresh").clicked() {
                self.available_ports = scan_ports();
                if let Some(first) = self.available_ports.first() {
                    self.selected_port = first.clone();
                }
            }

            if !self.connected {
                if ui.button("Connect").clicked() {
                    let _ = self.cmd_tx.send(UiCommand::Connect {
                        port: self.selected_port.port_name.clone(),
                        baud: self.baud_rate,
                    });
                }
            } else if ui.button("Disconnect").clicked() {
                let _ = self.cmd_tx.send(UiCommand::Disconnect);
            }
        });
        ui.label(&self.status_msg);
    }

    fn render_measurements(&self, ui: &mut egui::Ui) {
        ui.group(|ui| {
            ui.label("Live Measurement:");
            ui.horizontal(|ui| {
                ui.heading(format!("{} V", self.meas_v));
                ui.add_space(15.0);
                ui.heading(format!("{} A", self.meas_i));
                ui.add_space(15.0);
                ui.heading(format!("{} W", self.meas_p));
            });
        });
    }

    fn render_controls(&mut self, ui: &mut egui::Ui) {
        ui.add_enabled_ui(self.connected, |ui| {
            // Voltage & Current Setpoints
            ui.horizontal(|ui| {
                ui.label("Voltage (V):");
                ui.add(egui::DragValue::new(&mut self.target_v).speed(0.1).range(0.0..=50.0));
                ui.label("Current (A):");
                ui.add(egui::DragValue::new(&mut self.target_i).speed(0.05).range(0.0..=5.0));
                if ui.button("Apply").clicked() {
                    let _ = self.cmd_tx.send(UiCommand::Set {
                        voltage: self.target_v,
                        current: self.target_i,
                    });
                }
            });

            ui.add_space(8.0);

            // OVP & OCP (OVA) Protection Controls
            ui.group(|ui| {
                ui.label("Protection Limits:");
                ui.horizontal(|ui| {
                    ui.label("OVP (V):");
                    ui.add(egui::DragValue::new(&mut self.ovp_val).speed(0.1).range(0.0..=55.0));
                    let ovp_label = if self.ovp_on { "OVP: ON" } else { "OVP: OFF" };
                    if ui.button(ovp_label).clicked() {
                        self.ovp_on = !self.ovp_on;
                        let _ = self.cmd_tx.send(UiCommand::SetOvp {
                            value: self.ovp_val,
                            enabled: self.ovp_on,
                        });
                    }

                    ui.add_space(15.0);

                    ui.label("OCP / OVA (A):");
                    ui.add(egui::DragValue::new(&mut self.ocp_val).speed(0.05).range(0.0..=5.5));
                    let ocp_label = if self.ocp_on { "OVA: ON" } else { "OVA: OFF" };
                    if ui.button(ocp_label).clicked() {
                        self.ocp_on = !self.ocp_on;
                        let _ = self.cmd_tx.send(UiCommand::SetOcp {
                            value: self.ocp_val,
                            enabled: self.ocp_on,
                        });
                    }
                });
            });

            ui.add_space(8.0);

            // Master Output Toggle
            let btn_text = if self.output_on {
                "OUTPUT: ON (Click to Turn OFF)"
            } else {
                "OUTPUT: OFF (Click to Turn ON)"
            };
            if ui.button(btn_text).clicked() {
                self.output_on = !self.output_on;
                let _ = self.cmd_tx.send(UiCommand::Output(self.output_on));
            }
        });
    }
}

impl eframe::App for RigolApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.process_events();

        if self.connected {
            ui.ctx().request_repaint_after(Duration::from_millis(250));
        }

        egui::CentralPanel::default().show(ui, |ui| {
            ui.heading("Rigol DP700 Power Supply");
            ui.separator();
            self.render_connection_bar(ui);
            ui.separator();
            self.render_measurements(ui);
            ui.add_space(8.0);
            self.render_controls(ui);
        });
    }
}
