use crate::{App, Page, Palette, Resource, design};
use eframe::egui::{self, Align2, Color32, FontId, Rect, RichText, Stroke, Ui, vec2};

impl App {
    pub fn subtitle(&self, r: Resource) -> String {
        let s = &self.snapshot;
        match r {
            Resource::Cpu => {
                if s.logical.is_empty() {
                    "Utilization".into()
                } else {
                    format!("{} logical CPUs", s.logical.len())
                }
            }
            Resource::Memory => s.memory_total.map_or("Physical memory".into(), |v| {
                format!("of {:.1} GiB", v as f64 / 1073741824.)
            }),
            Resource::Gpu => if s.gpu_percent.is_some() {
                "Utilization"
            } else {
                "Clock speed"
            }
            .into(),
            Resource::Disk => "Read + write".into(),
            Resource::Network => "Receive + send".into(),
        }
    }
    pub fn chart(&self, ui: &Ui, rect: Rect, r: Resource, large: bool, p: Palette) {
        if !ui.is_rect_visible(rect) {
            return;
        }
        let frequency = r == Resource::Gpu && self.snapshot.gpu_percent.is_none();
        let index = if frequency { 5 } else { r as usize };
        let capacity = match self.span {
            1 => 30,
            2 => 15,
            _ => 60,
        };
        let skip = self.history.len().saturating_sub(capacity);
        let mut samples: Vec<_> = self.history.iter().skip(skip).map(|h| h[index]).collect();
        let fixed = !frequency && matches!(r, Resource::Cpu | Resource::Memory | Resource::Gpu);
        let mut phase = 1.;
        if !self.reduced_motion
            && let Some(stamp) = self.sample_at
            && samples.len() > 1
            && samples.windows(2).any(|pair| pair[0] != pair[1])
        {
            let t = ((ui.input(|i| i.time) - stamp) / 0.15).clamp(0., 1.) as f32;
            if t < 1. {
                phase = design::ease(t);
                ui.ctx().request_repaint();
            }
        }
        if phase < 1. {
            let mut prior = if skip > 0 {
                self.history[skip - 1][index]
            } else {
                self.prior.map(|v| v[index]).unwrap_or(samples[0])
            };
            for value in &mut samples {
                let next = *value;
                if let (Some(a), Some(b)) = (prior, next) {
                    *value = Some(egui::lerp(a..=b, phase));
                }
                prior = next;
            }
        }
        let max = if fixed && large {
            100.
        } else {
            samples
                .iter()
                .flatten()
                .copied()
                .fold(if fixed { 15_f32 } else { 1. }, f32::max)
                * 1.18
        };
        let color = r.color(self.light);
        if large {
            for i in 0..=4 {
                let y = rect.top() + rect.height() * i as f32 / 4.;
                ui.painter()
                    .hline(rect.x_range(), y, Stroke::new(1_f32, p.border));
            }
        }
        if large && samples.iter().all(Option::is_none) {
            ui.painter().text(
                rect.center(),
                Align2::CENTER_CENTER,
                if samples.len() < 2 {
                    "Waiting for samples…"
                } else {
                    "Reading unavailable"
                },
                FontId::proportional(16.),
                p.muted,
            );
        }
        draw(ui, rect, &samples, color, max);
        if large && !samples.is_empty() {
            let res = ui.interact(rect, ui.id().with(("plot", index)), egui::Sense::hover());
            if let Some(pos) = res.hover_pos() {
                let fraction = ((pos.x - rect.left()) / rect.width()).clamp(0., 1.);
                let i = ((samples.len() - 1) as f32 * fraction).round() as usize;
                let x = rect.left() + rect.width() * i as f32 / (samples.len() - 1).max(1) as f32;
                ui.painter()
                    .vline(x, rect.y_range(), Stroke::new(1_f32, p.muted));
                let val = self.history[skip + i][index].map_or("Unavailable".into(), |v| {
                    if fixed {
                        format!("{v:.1}%")
                    } else if frequency {
                        format!("{v:.0} MHz")
                    } else {
                        crate::state::rate(v as u64)
                    }
                });
                res.on_hover_text_at_pointer(format!(
                    "{}   {val}   ·   Sample {}",
                    r.labels().0,
                    i + 1
                ));
            }
        }
    }
    pub fn detail(&mut self, ui: &mut Ui, p: Palette, r: Resource) {
        p.card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new(r.reading(&self.snapshot).unwrap_or("Unavailable".into()))
                        .font(design::bold(ui, 30.)),
                );
                ui.label(RichText::new(self.subtitle(r)).color(p.muted));
                if ui.available_width() > 240. {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        for (idx, n) in [(0, 60), (1, 30), (2, 15)] {
                            ui.selectable_value(&mut self.span, idx, n.to_string())
                                .on_hover_text(format!("Last {n} samples"));
                        }
                    });
                }
            });
            ui.add_space(10.);
            let height = (ui.ctx().content_rect().height() * 0.31).clamp(135., 330.);
            let (area, _) =
                ui.allocate_exact_size(vec2(ui.available_width(), height), egui::Sense::hover());
            self.chart(ui, area, r, true, p);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Sample history").size(15.).color(p.muted));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.small("Now");
                });
            });
        });
    }
    pub fn performance(&mut self, ui: &mut Ui, p: Palette) {
        if self.page == Page::Performance {
            ui.horizontal_wrapped(|ui| {
                for r in Resource::ALL {
                    ui.selectable_value(&mut self.resource, r, r.page().title());
                }
            });
        }
        let r = self.resource;
        self.detail(ui, p, r);
        let s = &self.snapshot;
        p.card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            match r {
                Resource::Cpu => {
                    ui.label(RichText::new(&s.cpu_name).font(design::bold(ui, 18.)));
                    let n = if ui.available_width() > 620. { 4 } else { 2 };
                    for (row, chunk) in self.cores.chunks(n).enumerate() {
                        ui.columns(n, |cols| {
                            for (i, h) in chunk.iter().enumerate() {
                                let col = &mut cols[i];
                                let (rect, _) = col.allocate_exact_size(
                                    vec2(col.available_width(), 92.),
                                    egui::Sense::hover(),
                                );
                                col.painter().rect_filled(rect, 9., p.base);
                                let mut plot = rect.shrink(7.);
                                plot.min.y += 19.;
                                draw(
                                    col,
                                    plot,
                                    &h.iter().copied().collect::<Vec<_>>(),
                                    r.color(self.light),
                                    100.,
                                );
                                col.painter().text(
                                    rect.min + vec2(9., 6.),
                                    Align2::LEFT_TOP,
                                    format!(
                                        "CPU {}    {}",
                                        s.logical_ids[row * n + i],
                                        h.back()
                                            .copied()
                                            .flatten()
                                            .map_or("—".into(), |v| format!("{v:.1}%"))
                                    ),
                                    FontId::proportional(15.),
                                    p.text,
                                );
                            }
                        });
                    }
                }
                Resource::Memory => {
                    for (name, used, total) in [
                        ("Physical memory", s.memory_used_bytes, s.memory_total),
                        ("Swap", s.swap_used, s.swap_total),
                    ] {
                        if let Some((a, b)) = used.zip(total) {
                            ui.label(format!(
                                "{name}    {:.1} of {:.1} GiB",
                                a as f64 / 1073741824.,
                                b as f64 / 1073741824.
                            ));
                            if b > 0 {
                                let v = design::spring(
                                    ui.ctx(),
                                    name,
                                    a as f32 / b as f32,
                                    self.reduced_motion,
                                );
                                ui.add(
                                    egui::ProgressBar::new(v)
                                        .desired_height(9.)
                                        .fill(r.color(self.light)),
                                );
                            }
                        } else {
                            ui.label(format!("{name} unavailable"));
                        }
                    }
                }
                Resource::Disk | Resource::Network => {
                    let disk = r == Resource::Disk;
                    ui.columns(3, |cols| {
                        for (c, t) in cols.iter_mut().zip(if disk {
                            ["Device", "Read", "Write"]
                        } else {
                            ["Interface", "Received", "Sent"]
                        }) {
                            c.strong(t);
                        }
                    });
                    self.traffic(ui, p, disk);
                }
                Resource::Gpu => self.graphics(ui, p),
            }
        });
    }
}

fn draw(ui: &Ui, area: Rect, samples: &[Option<f32>], color: Color32, max: f32) {
    let painter = ui.painter_at(area);
    let mut path = Vec::new();
    let mut mesh = egui::Mesh::default();
    for (i, sample) in samples.iter().enumerate() {
        let Some(value) = sample else {
            if path.len() > 1 {
                painter.add(egui::Shape::line(
                    std::mem::take(&mut path),
                    Stroke::new(2_f32, color),
                ));
            }
            path.clear();
            continue;
        };
        let x = area.right()
            - 2.
            - (area.width() - 4.) * (samples.len() - 1 - i) as f32
                / (samples.len() - 1).max(1) as f32;
        let y = area.bottom() - 3. - (area.height() - 6.) * (value / max).clamp(0., 1.);
        let point = egui::pos2(x, y);
        let k = mesh.vertices.len() as u32;
        mesh.colored_vertex(point, color.gamma_multiply(0.24));
        mesh.colored_vertex(egui::pos2(x, area.bottom()), color.gamma_multiply(0.015));
        if !path.is_empty() {
            mesh.add_triangle(k - 2, k - 1, k);
            mesh.add_triangle(k, k - 1, k + 1);
        }
        path.push(point);
    }
    painter.add(egui::Shape::mesh(mesh));
    if let Some(last) = path.last() {
        painter.circle_filled(*last, 2.3, color);
    }
    if path.len() > 1 {
        painter.add(egui::Shape::line(path, Stroke::new(2_f32, color)));
    }
}
