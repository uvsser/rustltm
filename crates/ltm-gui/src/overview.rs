use crate::{
    App, Page, Palette, Resource,
    design::{self, bold},
};
use eframe::egui::{self, Align2, Color32, FontId, Rect, RichText, Stroke, Ui, vec2};

impl App {
    pub fn uptime(&self) -> String {
        self.snapshot
            .uptime_seconds
            .map_or("Unavailable".into(), |v| {
                format!("{}d  {}h  {}m", v / 86400, v / 3600 % 24, v / 60 % 60)
            })
    }
    pub fn overview(&mut self, ui: &mut Ui, p: Palette) {
        let w = ui.available_width();
        let columns = if w >= 826. {
            5
        } else if w >= 570. {
            3
        } else {
            2
        };
        ui.spacing_mut().item_spacing = vec2(14., 16.);
        for row in Resource::ALL.chunks(columns) {
            ui.columns(row.len(), |cols| {
                for (&r, col) in row.iter().zip(cols) {
                    let color = r.color(self.light);
                    let (area, res) = col.allocate_exact_size(
                        vec2(
                            col.available_width(),
                            if columns == 5 { 184. } else { 148. },
                        ),
                        egui::Sense::click(),
                    );
                    let hover = col.ctx().animate_bool_with_time(
                        res.id.with("hover"),
                        res.hovered() || res.has_focus(),
                        if self.reduced_motion { 0. } else { 0.16 },
                    );
                    let press = if res.is_pointer_button_down_on() {
                        1.
                    } else {
                        0.
                    };
                    let rect = area.translate(vec2(0., hover * (-2. + press * 3.)));
                    let painter = col.painter();
                    painter.add(
                        egui::epaint::Shadow {
                            offset: [0, 2],
                            blur: 7,
                            spread: 0,
                            color: Color32::from_black_alpha(9),
                        }
                        .as_shape(rect, 16),
                    );
                    painter.rect_filled(rect, 16., p.surface);
                    painter.rect_stroke(
                        rect,
                        16.,
                        Stroke::new(1_f32, design::mix(p.border, color, hover)),
                        egui::StrokeKind::Inside,
                    );
                    let origin = rect.min + vec2(15., 0.);
                    let center = origin + vec2(14., 29.);
                    painter.rect_filled(
                        Rect::from_center_size(center, vec2(30., 30.)),
                        9.,
                        color.gamma_multiply(0.12),
                    );
                    design::icon(col, center, r.page(), color);
                    painter.text(
                        origin + vec2(39., 29.),
                        Align2::LEFT_CENTER,
                        r.page().title(),
                        bold(col, 16.),
                        p.text,
                    );
                    let value = r.reading(&self.snapshot).unwrap_or("—".into());
                    let (number, unit) = value.split_once(' ').unwrap_or((&value, ""));
                    let size = if number.len() > 5 {
                        23.
                    } else if rect.width() < 177. {
                        26.
                    } else {
                        30.
                    };
                    let val = painter.text(
                        origin + vec2(0., 68.),
                        Align2::LEFT_CENTER,
                        number,
                        bold(col, size),
                        p.text,
                    );
                    painter.text(
                        val.right_center() + vec2(4., 4.),
                        Align2::LEFT_CENTER,
                        unit,
                        FontId::proportional(15.),
                        p.muted,
                    );
                    if columns == 5 {
                        painter.text(
                            origin + vec2(0., 96.),
                            Align2::LEFT_CENTER,
                            self.subtitle(r),
                            FontId::proportional(14.),
                            p.muted,
                        );
                    }
                    self.chart(
                        col,
                        Rect::from_min_max(
                            rect.left_bottom() + vec2(12., -60.),
                            rect.right_bottom() - vec2(12., 12.),
                        ),
                        r,
                        false,
                        p,
                    );
                    if res
                        .on_hover_text(format!("Open {} · {}", r.page().title(), self.subtitle(r)))
                        .clicked()
                    {
                        self.open_resource(r);
                    }
                }
            });
        }
        if w > 805. {
            let left = (w - 16.) * 0.605;
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(left);
                    self.top(ui, p);
                });
                ui.vertical(|ui| {
                    ui.set_width(ui.available_width());
                    self.machine(ui, p);
                });
            });
        } else {
            self.top(ui, p);
            self.machine(ui, p);
        }
    }
    fn top(&mut self, ui: &mut Ui, p: Palette) {
        p.card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 8.;
            ui.horizontal(|ui| {
                ui.label(RichText::new("Top processes").font(bold(ui, 21.)));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.link("View all").clicked() {
                        self.page = Page::Processes;
                        self.status_filter = Default::default();
                        self.grouped = false;
                        self.query.clear();
                        self.selection = None;
                        self.sort = if self.top_memory { 3 } else { 0 };
                        self.reverse = false;
                        self.filter();
                    }
                });
            });
            ui.add_space(5.);
            let (head, _) =
                ui.allocate_exact_size(vec2(ui.available_width(), 32.), egui::Sense::hover());
            ui.painter().text(
                head.left_center(),
                Align2::LEFT_CENTER,
                "Name",
                FontId::proportional(15.),
                p.muted,
            );
            for (label, x, mem) in [("CPU", 126., false), ("Memory", 3., true)] {
                let at = head.right_center() - vec2(x, 0.);
                let area = Rect::from_center_size(at - vec2(33., 0.), vec2(76., 32.));
                if ui
                    .interact(area, ui.id().with(label), egui::Sense::click())
                    .on_hover_text(format!("Sort by {label}"))
                    .clicked()
                {
                    self.top_memory = mem;
                }
                let bounds = ui.painter().text(
                    at,
                    Align2::RIGHT_CENTER,
                    label,
                    bold(ui, 15.),
                    if self.top_memory == mem {
                        p.accent
                    } else {
                        p.muted
                    },
                );
                if self.top_memory == mem {
                    let c = bounds.left_center() - vec2(9., 0.);
                    ui.painter().add(egui::Shape::line(
                        vec![c + vec2(-4., -2.), c + vec2(0., 2.), c + vec2(4., -2.)],
                        Stroke::new(1.6_f32, p.accent),
                    ));
                }
            }
            ui.spacing_mut().item_spacing.y = 0.;
            let Some(rows) = self.snapshot.processes.as_ref() else {
                ui.label("Waiting for processes…");
                return;
            };
            let mut top: Vec<_> = rows.iter().collect();
            if self.top_memory && top.len() > 7 {
                top.select_nth_unstable_by_key(7, |r| std::cmp::Reverse(r.rss));
            }
            top.truncate(7);
            if self.top_memory {
                top.sort_by_key(|r| std::cmp::Reverse(r.rss));
            }
            for row in top {
                let (rect, response) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 49.), egui::Sense::click());
                if response.hovered() || response.has_focus() {
                    ui.painter().rect_filled(rect, 8., p.base);
                }
                ui.painter()
                    .hline(rect.x_range(), rect.top(), Stroke::new(1_f32, p.border));
                self.icons
                    .draw(ui, rect.left_center() + vec2(16., 0.), &row.name, 28.);
                let mut clip = rect;
                clip.max.x -= if rect.width() > 430. { 232. } else { 187. };
                ui.painter_at(clip).text(
                    rect.left_center() + vec2(43., 0.),
                    Align2::LEFT_CENTER,
                    &row.name,
                    FontId::proportional(16.),
                    p.text,
                );
                let end = rect.right_center();
                if rect.width() > 430.
                    && let Some(percent) = row.cpu
                {
                    let meter = Rect::from_center_size(end - vec2(209., 0.), vec2(54., 5.));
                    ui.painter().rect_filled(meter, 3., p.border);
                    ui.painter().rect_filled(
                        Rect::from_min_size(meter.min, vec2((percent * 0.54).clamp(0., 54.), 5.)),
                        3.,
                        p.accent,
                    );
                }
                for (x, v) in [
                    (126., row.cpu.map(|v| format!("{v:.1}%"))),
                    (
                        3.,
                        row.rss.map(|v| format!("{:.1} MiB", v as f64 / 1048576.)),
                    ),
                ] {
                    ui.painter().text(
                        end - vec2(x, 0.),
                        Align2::RIGHT_CENTER,
                        v.unwrap_or("—".into()),
                        FontId::proportional(16.),
                        p.text,
                    );
                }
                if response.clicked() {
                    self.page = Page::Processes;
                    self.selection = Some((row.pid, row.start));
                    self.preview = None;
                    self.status_filter = Default::default();
                    self.grouped = false;
                    self.query = row.pid.to_string();
                }
            }
        });
        if self.page == Page::Processes {
            self.filter();
        }
    }
    fn machine(&mut self, ui: &mut Ui, p: Palette) {
        p.card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 10.;
            ui.horizontal(|ui| {
                ui.label(RichText::new("System").font(bold(ui, 21.)));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.link("Details").clicked() {
                        self.page = Page::System;
                    }
                });
            });
            let (area, _) =
                ui.allocate_exact_size(vec2(ui.available_width(), 118.), egui::Sense::hover());
            laptop(ui, area.center());
            ui.vertical_centered(|ui| {
                ui.label(
                    RichText::new(format!("Linux   ·   {}", std::env::consts::ARCH))
                        .font(bold(ui, 18.)),
                );
            });
            ui.add_space(4.);
            let s = &self.snapshot;
            let cpu = s
                .cpu_name
                .split_once(" Gen ")
                .map_or(s.cpu_name.as_str(), |(_, model)| model)
                .replace("(R)", "")
                .replace("(TM)", "")
                .split('@')
                .next()
                .unwrap_or("")
                .trim()
                .to_owned();
            for (page, label, value) in [
                (Page::Cpu, "Processor", cpu),
                (
                    Page::Memory,
                    "Memory",
                    s.memory_total
                        .map(|b| format!("{:.1} GiB", b as f64 / 1073741824.))
                        .unwrap_or_default(),
                ),
                (
                    Page::Gpu,
                    "Graphics",
                    s.graphics
                        .as_ref()
                        .map(|g| format!("{}  ·  {}", g.driver, g.device))
                        .unwrap_or_default(),
                ),
                (Page::Performance, "Uptime", self.uptime()),
            ] {
                ui.separator();
                ui.horizontal(|ui| {
                    ui.set_height(32.);
                    let (a, _) = ui.allocate_exact_size(vec2(20., 28.), egui::Sense::hover());
                    design::icon(ui, a.center(), page, p.muted);
                    ui.label(RichText::new(label).size(15.).color(p.muted));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.add(
                            egui::Label::new(
                                RichText::new(if value.is_empty() {
                                    "—".into()
                                } else {
                                    value
                                })
                                .size(15.),
                            )
                            .truncate(),
                        );
                    });
                });
            }
        });
    }
}

// A generic display illustration, independent of what hardware was detected.
fn laptop(ui: &Ui, c: egui::Pos2) {
    let painter = ui.painter();
    let frame = Rect::from_center_size(c, vec2(152., 98.));
    painter.rect_filled(frame, 8., Color32::from_rgb(39, 45, 59));
    let screen = frame.shrink(4.);
    let mut mesh = egui::Mesh::default();
    let bands = [
        (0., (44, 64, 170)),
        (0.38, (78, 145, 241)),
        (0.52, (113, 213, 253)),
        (0.55, (206, 242, 252)),
        (0.57, (105, 160, 252)),
        (0.76, (46, 86, 213)),
        (0.79, (102, 113, 237)),
        (1., (25, 39, 123)),
    ];
    for i in 0..=64 {
        let f = i as f32 / 64.;
        for (j, &(y, (r, g, b))) in bands.iter().enumerate() {
            let dy = (f * 5. + j as f32 * 0.2).sin() * y * (1. - y) * 0.86;
            let k = mesh.vertices.len() as u32;
            mesh.colored_vertex(
                screen.min + vec2(f * screen.width(), (y + dy) * screen.height()),
                Color32::from_rgb(r, g, b),
            );
            if i > 0 && j > 0 {
                mesh.add_triangle(k - 9, k - 8, k);
                mesh.add_triangle(k - 9, k, k - 1);
            }
        }
    }
    painter.add(egui::Shape::mesh(mesh));
    let base = frame.center_bottom();
    painter.rect_filled(
        Rect::from_center_size(base, vec2(180., 6.)),
        3.,
        Color32::from_rgb(165, 175, 190),
    );
    painter.rect_filled(
        Rect::from_center_size(base - vec2(0., 1.), vec2(34., 3.)),
        2.,
        Color32::from_rgb(104, 116, 134),
    );
}
