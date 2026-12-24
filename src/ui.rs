use crate::serial::{scan_ports, spawn_serial_worker};
use crate::types::{PortOption, PsuEvent, UiCommand};
use eframe::egui;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Duration;

pub struct RigolApp {
    available_ports: Vec<PortOption>,
    selected_port: PortOption,
    baud_rate: u32,
    auto_poll: bool,
    status_msg: String,

    target_v: f64,
    target_i: f64,
    quick_voltages: [f64; 3],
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
    dark_mode: bool,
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
            auto_poll: false,
            status_msg: "Idle (port closed & shared)".into(),
            target_v: 5.0,
            target_i: 1.0,
            quick_voltages: [5.0, 12.0, 18.0],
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
            dark_mode: true,
        }
    }

    fn sync_auto_poll(&self) {
        let _ = self.cmd_tx.send(UiCommand::SetAutoPoll {
            enabled: self.auto_poll,
            port: self.selected_port.port_name.clone(),
            baud: self.baud_rate,
        });
    }

    fn apply_setpoint(&self) {
        let _ = self.cmd_tx.send(UiCommand::Set {
            port: self.selected_port.port_name.clone(),
            baud: self.baud_rate,
            voltage: self.target_v,
            current: self.target_i,
        });
    }

    fn process_events(&mut self) {
        while let Ok(evt) = self.evt_rx.try_recv() {
            match evt {
                PsuEvent::Status(msg) => {
                    self.status_msg = msg;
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
            let prev_port = self.selected_port.port_name.clone();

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

            if self.selected_port.port_name != prev_port && self.auto_poll {
                self.sync_auto_poll();
            }

            if ui.button("Test (*IDN?)").clicked() {
                let _ = self.cmd_tx.send(UiCommand::TestConnection {
                    port: self.selected_port.port_name.clone(),
                    baud: self.baud_rate,
                });
            }
        });
        ui.label(&self.status_msg);
    }

    fn render_measurements(&mut self, ui: &mut egui::Ui) {
        // High-contrast colors tuned for Dark Mode vs Light Mode
        let (v_color, i_color, p_color) = if self.dark_mode {
            (
                egui::Color32::from_rgb(0, 230, 118),  // Bright emerald green
                egui::Color32::from_rgb(255, 193, 7),  // Bright amber
                egui::Color32::from_rgb(64, 196, 255), // Bright sky blue
            )
        } else {
            (
                egui::Color32::from_rgb(0, 130, 50),   // Deep high-contrast green
                egui::Color32::from_rgb(180, 95, 0),   // Deep burnt amber
                egui::Color32::from_rgb(0, 100, 180),  // Deep cobalt blue
            )
        };

        ui.group(|ui| {
            ui.horizontal(|ui| {
                ui.label("Measurement:");
                if ui.button("Read Now").clicked() {
                    let _ = self.cmd_tx.send(UiCommand::Measure {
                        port: self.selected_port.port_name.clone(),
                        baud: self.baud_rate,
                    });
                }

                ui.add_space(10.0);

                if ui.checkbox(&mut self.auto_poll, "Auto-Poll (100ms)").changed() {
                    self.sync_auto_poll();
                }
            });

            ui.add_space(4.0);

            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(format!("{} V", self.meas_v))
                        .monospace()
                        .strong()
                        .size(24.0)
                        .color(v_color),
                );
                ui.add_space(20.0);
                ui.label(
                    egui::RichText::new(format!("{} A", self.meas_i))
                        .monospace()
                        .strong()
                        .size(24.0)
                        .color(i_color),
                );
                ui.add_space(20.0);
                ui.label(
                    egui::RichText::new(format!("{} W", self.meas_p))
                        .monospace()
                        .strong()
                        .size(24.0)
                        .color(p_color),
                );
            });
        });
    }


    fn render_quick_presets(&mut self, ui: &mut egui::Ui) {
        ui.group(|ui| {
            ui.horizontal(|ui| {
                ui.label("Quick Voltage:");
                for &preset_v in &self.quick_voltages {
                    let label = format!("{:.1} V", preset_v);
                    if ui.button(label).clicked() {
                        self.target_v = preset_v;
                        self.apply_setpoint();
                    }
                }
            });

            ui.collapsing("Edit Presets", |ui| {
                ui.horizontal(|ui| {
                    for (idx, preset_v) in self.quick_voltages.iter_mut().enumerate() {
                        ui.label(format!("P{}:", idx + 1));
                        ui.add(
                            egui::DragValue::new(preset_v)
                                .speed(0.1)
                                .range(0.0..=50.0)
                                .suffix(" V"),
                        );
                    }
                });
            });
        });
    }

    fn render_controls(&mut self, ui: &mut egui::Ui) {
        // Voltage & Current Setpoints
        ui.horizontal(|ui| {
            ui.label("Voltage (V):");
            ui.add(egui::DragValue::new(&mut self.target_v).speed(0.1).range(0.0..=50.0));
            ui.label("Current (A):");
            ui.add(egui::DragValue::new(&mut self.target_i).speed(0.05).range(0.0..=5.0));
            if ui.button("Apply").clicked() {
                self.apply_setpoint();
            }
        });

        ui.add_space(8.0);

        // Quick Voltage Presets
        self.render_quick_presets(ui);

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
                        port: self.selected_port.port_name.clone(),
                        baud: self.baud_rate,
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
                        port: self.selected_port.port_name.clone(),
                        baud: self.baud_rate,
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
            let _ = self.cmd_tx.send(UiCommand::Output {
                port: self.selected_port.port_name.clone(),
                baud: self.baud_rate,
                on: self.output_on,
            });
        }
    }
}

impl eframe::App for RigolApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.process_events();

        // Apply active theme
        let visuals = if self.dark_mode {
            egui::Visuals::dark()
        } else {
            egui::Visuals::light()
        };
        ui.ctx().set_visuals(visuals);

        // Keep the fractional-second local clock and 100ms polling smooth
        ui.ctx().request_repaint_after(Duration::from_millis(50));

        egui::CentralPanel::default().show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.heading("Rigol DP700 Power Supply");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let theme_label = if self.dark_mode { "☀ Light" } else { "🌙 Dark" };
                    if ui.button(theme_label).clicked() {
                        self.dark_mode = !self.dark_mode;
                    }

                    ui.add_space(10.0);

                    ui.monospace(
                        egui::RichText::new(crate::clock::current_local_clock())
                            .strong()
                            .size(15.0),
                    );
                });
            });

            ui.separator();
            self.render_connection_bar(ui);
            ui.separator();
            self.render_measurements(ui);
            ui.add_space(8.0);
            self.render_controls(ui);
        });
    }
}

