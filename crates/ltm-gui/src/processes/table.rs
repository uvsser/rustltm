//! Virtualized rows with a shared column layout for headers and values.
use super::*;
use egui::{Pos2, Rect, Sense};

const HEIGHT: f32 = 44.;
const MORE: f32 = 40.;
const LABELS: [(&str, usize); 8] = [
    ("Name", 1),
    ("PID", 2),
    ("CPU", 0),
    ("Memory", 3),
    ("Disk", 7),
    ("Network", 4),
    ("User", 5),
    ("Status", 6),
];

fn columns(width: f32) -> [f32; 8] {
    let mut cells = [0., 78., 78., 108., 108., 86., 66., 112.];
    for (index, threshold) in [
        (5, 855.),
        (6, 765.),
        (4, 688.),
        (7, 584.),
        (1, 462.),
        (3, 376.),
    ] {
        if width < threshold {
            cells[index] = 0.;
        }
    }
    cells[0] = width - MORE - cells.iter().sum::<f32>();
    cells
}

fn label(ui: &Ui, text: String, start: Pos2, width: f32, p: Palette) -> bool {
    let mut job = egui::text::LayoutJob::simple_singleline(text, FontId::proportional(16.), p.text);
    job.wrap = egui::text::TextWrapping::truncate_at_width(width);
    let galley = ui.painter().layout_job(job);
    let truncated = galley.elided;
    ui.painter()
        .galley(start - vec2(0., galley.size().y / 2.), galley, p.text);
    truncated
}

impl App {
    fn headings(&mut self, ui: &mut Ui, p: Palette, cells: [f32; 8]) -> bool {
        let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width(), 42.), Sense::hover());
        let mut x = bar.left();
        let mut changed = false;
        for (i, ((title, id), w)) in LABELS.into_iter().zip(cells).enumerate() {
            if w == 0. {
                continue;
            }
            let rect = Rect::from_min_size(egui::pos2(x, bar.top()), vec2(w, bar.height()));
            x += w;
            let active = self.sort == id;
            let response = ui.interact(
                rect,
                ui.id().with(("sort", id)),
                if id == 4 {
                    Sense::hover()
                } else {
                    Sense::click()
                },
            );
            let ink = if active {
                p.accent
            } else if response.hovered() || response.has_focus() {
                p.text
            } else {
                p.muted
            };
            if response.hovered() || response.has_focus() {
                ui.painter().rect_filled(rect.shrink(3.), 8., p.rail);
            }
            let left = match i {
                0 => rect.left_center() + vec2(14., 0.),
                7 => rect.left_center() + vec2(12., 0.),
                _ => rect.center() - vec2(if active { 8. } else { 0. }, 0.),
            };
            let title_rect = ui.painter().text(
                left,
                if matches!(i, 0 | 7) {
                    Align2::LEFT_CENTER
                } else {
                    Align2::CENTER_CENTER
                },
                title,
                design::bold(ui, 15.),
                ink,
            );
            if active {
                let down = matches!(id, 0 | 3 | 7) ^ self.reverse;
                let c = title_rect.right_center() + vec2(10., 0.);
                let y = if down { 2. } else { -2. };
                ui.painter().add(egui::Shape::line(
                    vec![c - vec2(4., y), c + vec2(0., y), c + vec2(4., -y)],
                    Stroke::new(1.6_f32, ink),
                ));
            }
            if id == 4 {
                response.on_hover_text("Per-process network readings unavailable");
            } else {
                response.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::WidgetType::Button, true, title)
                });
                if response.clicked() {
                    self.reverse = active && !self.reverse;
                    self.sort = id;
                    self.filter();
                    changed = true;
                }
            }
        }
        ui.painter()
            .hline(bar.x_range(), bar.bottom(), Stroke::new(1_f32, p.border));
        changed
    }

    pub(super) fn table(
        &mut self,
        ui: &mut Ui,
        p: Palette,
        mut reset: bool,
    ) -> Option<(Target, Action)> {
        let mut event = None;
        let menu_open = self.process_menu.is_some();
        let keyboard = !menu_open
            && self.prompt.is_none()
            && self.quick.is_none()
            && ui.input_mut(|i| i.consume_key(egui::Modifiers::SHIFT, egui::Key::F10));
        let bottom = ui.max_rect().right_bottom() - vec2(8., 8.);
        p.card().inner_margin(8).show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            ui.spacing_mut().item_spacing.y = 0.;
            let cells = columns(ui.available_width());
            reset |= self.headings(ui, p, cells);
            ui.add_space(4.);
            let Some(rows) = &self.snapshot.processes else {
                ui.centered_and_justified(|ui| {
                    ui.label(if self.history.is_empty() {
                        "Loading processes…"
                    } else {
                        "Process list unavailable"
                    })
                });
                return;
            };
            if self.filtered.is_empty() {
                ui.vertical_centered(|ui| {
                    ui.add_space((ui.available_height() * 0.36).max(8.));
                    if self.status_filter == Filter::Pinned && self.pins.is_empty() {
                        ui.heading("No pinned processes");
                        ui.label("Switch to All states and right-click a process to pin it.");
                    } else {
                        ui.heading("No matching processes");
                        ui.label("Try a different search or state filter.");
                    }
                });
                return;
            }
            let mut scroll = egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .id_salt("rows");
            if reset {
                scroll = scroll.vertical_scroll_offset(0.);
            }
            let count = if self.grouped {
                self.groups.len()
            } else {
                self.filtered.len()
            };
            scroll.show_rows(ui, HEIGHT, count, |ui, range| {
                for index in range {
                    let group = self.grouped.then(|| &self.groups[index]);
                    let row = &rows[group.map_or_else(|| self.filtered[index], |g| g.index)];
                    let count = group.map_or(1, |g| g.count);
                    let child = group.is_some_and(|g| g.child);
                    let key = (row.pid, row.start);
                    let grouped = count > 1;
                    let target = || {
                        if grouped {
                            Target::Group(row.name.clone())
                        } else {
                            Target::Process(key)
                        }
                    };
                    let id = if grouped {
                        ui.id().with(("group", &row.name))
                    } else {
                        ui.id().with(key)
                    };
                    let (rect, _) =
                        ui.allocate_exact_size(vec2(ui.available_width(), HEIGHT), Sense::hover());
                    let split = rect.right() - MORE;
                    let main = ui.interact(rect.with_max_x(split), id, Sense::click());
                    let more = ui.interact(
                        rect.with_min_x(split).shrink2(vec2(4., 5.)),
                        id.with("more"),
                        Sense::click(),
                    );
                    more.widget_info(|| {
                        egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "Process actions")
                    });
                    main.widget_info(|| {
                        egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &row.name)
                    });
                    let active = self
                        .process_menu
                        .as_ref()
                        .is_some_and(|menu| menu.matches(row, grouped));
                    let focused = main.has_focus() || more.has_focus();
                    let selected = !grouped && self.selection == Some(key);
                    if more.secondary_clicked() || main.secondary_clicked() {
                        event = Some((
                            target(),
                            Action::Open(ui.ctx().pointer_interact_pos().unwrap_or(rect.center())),
                        ));
                    } else if more.clicked() && !active || (keyboard && focused) {
                        event = Some((target(), Action::Open(more.rect.center())));
                    } else if main.clicked() && !menu_open {
                        event = Some((
                            target(),
                            if grouped {
                                Action::ToggleGroup
                            } else {
                                Action::Details
                            },
                        ));
                        main.request_focus();
                        if !grouped && rect.bottom() > ui.clip_rect().bottom() - 120. {
                            main.scroll_to_me(Some(egui::Align::Center));
                        }
                    }
                    let hovered = !menu_open && (main.hovered() || more.hovered() || focused);
                    let hover = ui.ctx().animate_bool_with_time(
                        id.with("hover"),
                        hovered,
                        if self.reduced_motion { 0. } else { 0.10 },
                    );
                    let base = if index % 2 == 0 {
                        design::mix(p.surface, p.base, 0.32)
                    } else {
                        p.surface
                    };
                    let bg = if active || selected && !menu_open {
                        p.selected
                    } else {
                        design::mix(base, p.selected, 0.48 * hover)
                    };
                    ui.painter()
                        .rect_filled(rect.shrink2(vec2(0., 0.5)), 9., bg);
                    if focused && !menu_open && !selected {
                        ui.painter().rect_stroke(
                            rect.shrink(1.),
                            9.,
                            Stroke::new(1_f32, p.accent),
                            egui::StrokeKind::Inside,
                        );
                    }
                    let offset = if child {
                        53.
                    } else if grouped {
                        39.
                    } else {
                        23.
                    };
                    if grouped {
                        menu::chevron(
                            ui,
                            rect.left_center() + vec2(13., 0.),
                            self.expanded.contains(&row.name),
                            p.muted,
                        );
                    }
                    let icon = rect.left_center() + vec2(offset, 0.);
                    self.icons.draw(ui, icon, &row.name, 25.);
                    let pinned = self.pins.contains(&key) && !grouped;
                    let width = cells[0] - offset - 28. - if pinned { 20. } else { 0. };
                    let name = if grouped {
                        format!("{} ({count})", row.name)
                    } else {
                        row.name.clone()
                    };
                    let truncated = label(ui, name, icon + vec2(22., 0.), width, p);
                    if pinned {
                        menu::pin(ui, rect.left_center() + vec2(cells[0] - 13., 0.), p.accent);
                    }
                    if truncated && main.hovered() && !menu_open {
                        main.on_hover_text(&row.name);
                    }
                    if !grouped {
                        self.values(ui, p, row, rect, cells);
                    }
                    let ink = if hovered || active || selected {
                        p.accent
                    } else {
                        p.muted
                    };
                    if more.hovered() && !menu_open {
                        ui.painter().rect_filled(more.rect, 8., p.selected);
                        more.clone().on_hover_text("Actions    Shift+F10");
                    }
                    for dx in [-6., 0., 6.] {
                        ui.painter()
                            .circle_filled(more.rect.center() + vec2(dx, 0.), 1.7, ink);
                    }
                }
            });
        });
        if keyboard
            && event.is_none()
            && let Some(key) = self.selection
        {
            event = Some((Target::Process(key), Action::Open(bottom)));
        }
        event
    }

    fn values(&self, ui: &Ui, p: Palette, row: &Process, rect: Rect, cells: [f32; 8]) {
        let mut x = rect.left() + cells[0];
        for (i, w) in cells.into_iter().enumerate().skip(1) {
            if w <= 0. {
                continue;
            }
            let cell = Rect::from_min_size(egui::pos2(x, rect.top()), vec2(w, HEIGHT));
            x += w;
            if i == 7 {
                let color = match row.state {
                    'R' => {
                        if self.light {
                            egui::Color32::from_rgb(15, 139, 100)
                        } else {
                            egui::Color32::from_rgb(76, 201, 155)
                        }
                    }
                    'T' | 'D' | 't' => {
                        if self.light {
                            egui::Color32::from_rgb(186, 111, 12)
                        } else {
                            egui::Color32::from_rgb(245, 179, 90)
                        }
                    }
                    'Z' => menu::danger(self.light),
                    _ => p.muted,
                };
                ui.painter()
                    .circle_filled(cell.left_center() + vec2(14., 0.), 3.5, color);
                ui.painter().text(
                    cell.left_center() + vec2(25., 0.),
                    Align2::LEFT_CENTER,
                    status(row.state),
                    FontId::proportional(15.),
                    p.text,
                );
                continue;
            }
            let value = match i {
                1 => row.pid.to_string(),
                2 => cpu(row),
                3 => rss(row),
                4 => row.disk_bytes_per_second.map_or("—".into(), rate),
                6 => row.uid.map_or("—".into(), |u| u.to_string()),
                _ => "—".into(),
            };
            let usage = match i {
                2 => row.cpu,
                3 => row
                    .rss
                    .zip(self.snapshot.memory_total)
                    .map(|(rss, total)| 100. * rss as f32 / total.max(1) as f32),
                _ => None,
            };
            if let Some(v) = usage
                && v >= 0.1
            {
                let intensity = 0.04 + 0.17 * (v / 12.).min(1.);
                ui.painter().rect_filled(
                    cell.shrink2(vec2(4., 6.)),
                    7.,
                    p.accent.gamma_multiply(intensity),
                );
            }
            let ink = if matches!(i, 1 | 5 | 6) || value == "—" {
                p.muted
            } else {
                p.text
            };
            ui.painter_at(cell).text(
                cell.center(),
                Align2::CENTER_CENTER,
                value,
                FontId::proportional(15.5),
                ink,
            );
        }
    }
}

#[test]
fn columns_fit_and_preserve_the_primary_metrics() {
    for w in 390..1500 {
        let cells = columns(w as f32);
        assert!(cells[0] >= 144. && cells[2] > 0. && cells[3] > 0.);
        assert_eq!(cells.iter().sum::<f32>() + MORE, w as f32);
    }
}
