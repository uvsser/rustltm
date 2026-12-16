use crate::{App, Page, Palette, Resource, design, state::rate};
use eframe::egui::{self, RichText, Ui};
fn pair(ui: &mut Ui, label: &str, value: impl Into<String>, p: Palette) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).color(p.muted));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(value.into());
        });
    });
}
impl App {
    pub fn content(&mut self, ui: &mut Ui, p: Palette) {
        match self.page {
            Page::Overview => self.overview(ui, p),
            Page::Processes => self.processes(ui, p),
            Page::Performance
            | Page::Cpu
            | Page::Memory
            | Page::Storage
            | Page::Gpu
            | Page::Network => self.performance(ui, p),
            Page::System => {
                p.card().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.heading("Hardware");
                    let s = &self.snapshot;
                    ui.label(&s.cpu_name);
                    pair(ui, "Logical CPUs", s.logical.len().to_string(), p);
                    if let Some(bytes) = s.memory_total {
                        pair(
                            ui,
                            "Memory",
                            format!("{:.1} GiB", bytes as f64 / 1073741824.),
                            p,
                        );
                    }
                    pair(
                        ui,
                        "Platform",
                        format!("Linux   ·   {}", std::env::consts::ARCH),
                        p,
                    );
                    pair(ui, "Uptime", self.uptime(), p);
                    if ui.button("System Security").clicked() {
                        self.page = Page::Security;
                    }
                });
                p.card().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    self.graphics(ui, p);
                });
            }
            Page::Services | Page::Security => {
                p.card().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    if self.page == Page::Services {
                        ui.heading("System services");
                        ui.label(
                            RichText::new("Live service discovery is unavailable.").color(p.muted),
                        );
                        ui.toggle_value(&mut self.service_preview, "Preview with sample data");
                        if self.service_preview {
                            ui.separator();
                            ui.label(
                                RichText::new("Sample services · for layout preview only")
                                    .color(p.accent),
                            );
                            for (unit, state) in [
                                ("NetworkManager.service", "Running"),
                                ("systemd-journald.service", "Running"),
                                ("cups.service", "Inactive"),
                                ("bluetooth.service", "Running"),
                                ("cron.service", "Running"),
                            ] {
                                ui.separator();
                                pair(ui, unit, state, p);
                            }
                        }
                    } else {
                        for field in [
                            "CPU vulnerability mitigations",
                            "Kernel security capabilities",
                            "System security status",
                        ] {
                            pair(ui, field, "Unavailable", p);
                        }
                    }
                });
            }
            Page::Settings => {
                p.card().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.strong("Appearance");
                    ui.horizontal(|ui| {
                        let dark = ui.selectable_value(&mut self.light, false, "Dark");
                        let light = ui.selectable_value(&mut self.light, true, "Light");
                        if dark.changed() || light.changed() {
                            design::apply(ui.ctx(), self.light);
                        }
                    });
                    ui.separator();
                    ui.checkbox(&mut self.collapsed, "Compact sidebar");
                    ui.checkbox(&mut self.reduced_motion, "Reduce motion");
                    ui.separator();
                    ui.horizontal_wrapped(|ui| {
                        ui.label("Interface size");
                        for (name, zoom) in [("100%", 1.), ("110%", 1.1), ("125%", 1.25)] {
                            if ui
                                .selectable_label(
                                    (ui.ctx().zoom_factor() - zoom).abs() < 0.01,
                                    name,
                                )
                                .clicked()
                            {
                                ui.ctx().set_zoom_factor(zoom);
                            }
                        }
                    });
                });
                ui.label(RichText::new("Changes apply to this session only.").color(p.muted));
            }
        }
    }

    pub fn traffic(&self, ui: &mut Ui, p: Palette, disk: bool) {
        let rows = if disk {
            &self.snapshot.disks
        } else {
            &self.snapshot.network
        };
        if rows.is_empty() {
            ui.label("Rates unavailable");
        }
        for t in rows {
            ui.separator();
            ui.columns(3, |cols| {
                cols[0].label(&t.name);
                cols[1].label(
                    RichText::new(rate(t.incoming)).color(
                        if disk {
                            Resource::Disk
                        } else {
                            Resource::Network
                        }
                        .color(self.light),
                    ),
                );
                cols[2].label(RichText::new(rate(t.outgoing)).color(p.accent));
            });
        }
    }

    pub fn graphics(&self, ui: &mut Ui, p: Palette) {
        ui.heading("Graphics device");
        if let Some(g) = &self.snapshot.graphics {
            pair(ui, "PCI vendor and device", &g.device, p);
            pair(ui, "Kernel driver", &g.driver, p);
            pair(
                ui,
                "Frequency",
                g.mhz.map_or("Unavailable".into(), |v| format!("{v} MHz")),
                p,
            );
        } else {
            ui.label("Device identification unavailable");
        }
        if self.snapshot.gpu_percent.is_none() {
            pair(ui, "Utilization", "Unavailable", p);
        }
        for label in ["Graphics memory", "Engine activity", "Temperature"] {
            pair(ui, label, "Unavailable", p);
        }
    }
}
