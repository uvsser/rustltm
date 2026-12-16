//! Anchored process menu, independent of the lifetime of a virtualized row.
use super::*;
use egui::{Color32, Pos2, Rect, Sense};

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Target {
    Process(Key),
    Group(String),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Action {
    Open(Pos2),
    Details,
    Close,
    CopyPid,
    CopyName,
    Pin,
    ToggleGroup,
    Preview(&'static str),
}

pub struct Menu {
    target: Target,
    anchor: Pos2,
    opened: f64,
    order: HashMap<Key, usize>,
    cursor: Option<usize>,
}
impl Menu {
    pub fn rank(&self, row: &Process) -> usize {
        self.order
            .get(&(row.pid, row.start))
            .copied()
            .unwrap_or(usize::MAX)
    }
    pub(super) fn matches(&self, row: &Process, group: bool) -> bool {
        match &self.target {
            Target::Process(key) => !group && *key == (row.pid, row.start),
            Target::Group(name) => group && *name == row.name,
        }
    }
}

pub(super) fn frame(p: Palette) -> egui::Frame {
    p.card()
        .inner_margin(7)
        .corner_radius(14)
        .shadow(egui::epaint::Shadow {
            spread: 1,
            blur: 24,
            offset: [0, 6],
            color: Color32::from_black_alpha(56),
        })
}

pub(super) fn danger(light: bool) -> Color32 {
    if light {
        Color32::from_rgb(180, 42, 48)
    } else {
        Color32::from_rgb(255, 141, 145)
    }
}
pub(super) fn chevron(ui: &Ui, c: Pos2, open: bool, color: Color32) {
    let points = if open {
        [(-4., -2.), (0., 2.), (4., -2.)]
    } else {
        [(-2., -4.), (2., 0.), (-2., 4.)]
    };
    ui.painter().add(egui::Shape::line(
        points.map(|(x, y)| c + vec2(x, y)).to_vec(),
        Stroke::new(1.7_f32, color),
    ));
}
pub(super) fn pin(ui: &Ui, c: Pos2, color: Color32) {
    let s = Stroke::new(1.55_f32, color);
    let path = [
        (-4., -7.),
        (4., -7.),
        (3., -5.),
        (3., 0.),
        (6., 3.),
        (-6., 3.),
        (-3., 0.),
        (-3., -5.),
    ];
    ui.painter().add(egui::Shape::closed_line(
        path.map(|(x, y)| c + vec2(x, y)).to_vec(),
        s,
    ));
    ui.painter()
        .line_segment([c + vec2(0., 3.), c + vec2(0., 8.)], s);
}
fn glyph(ui: &Ui, action: Action, c: Pos2, color: Color32, expanded: bool) {
    let s = Stroke::new(1.6_f32, color);
    let line = |x, y, a, b| {
        ui.painter()
            .line_segment([c + vec2(x, y), c + vec2(a, b)], s);
    };
    match action {
        Action::Details => design::icon(ui, c, crate::Page::System, color),
        Action::Pin => pin(ui, c, color),
        Action::CopyPid => {
            for i in [-2., 2.] {
                ui.painter().rect_stroke(
                    Rect::from_center_size(c + vec2(i, i), vec2(10., 12.)),
                    2.,
                    s,
                    egui::StrokeKind::Middle,
                );
            }
        }
        Action::CopyName => {
            line(-7., -6., 7., -6.);
            line(0., -6., 0., 7.);
            line(-3., 7., 3., 7.);
        }
        Action::ToggleGroup => chevron(ui, c, expanded, color),
        Action::Preview("End process") => {
            ui.painter().circle_stroke(c, 8., s);
            line(-3., -3., 3., 3.);
            line(3., -3., -3., 3.);
        }
        Action::Preview("Suspend") => {
            for x in [-3., 3.] {
                ui.painter().rect_filled(
                    Rect::from_center_size(c + vec2(x, 0.), vec2(3., 14.)),
                    1.,
                    color,
                );
            }
        }
        Action::Preview(_) => {
            ui.painter().add(egui::Shape::closed_line(
                vec![c + vec2(-5., -7.), c + vec2(7., 0.), c + vec2(-5., 7.)],
                s,
            ));
        }
        _ => {}
    }
}

fn origin(bounds: Rect, anchor: Pos2, size: egui::Vec2) -> Pos2 {
    let axis = |lo: f32, hi: f32, pos: f32, span: f32| {
        let start = if pos + span + 5. <= hi {
            pos + 5.
        } else {
            pos - span - 5.
        };
        start.clamp(lo, (hi - span).max(lo))
    };
    egui::pos2(
        axis(bounds.left(), bounds.right(), anchor.x, size.x),
        axis(bounds.top(), bounds.bottom(), anchor.y, size.y),
    )
}

impl App {
    pub(crate) fn dismiss_menu(&mut self) {
        if self.process_menu.take().is_some() {
            self.filter();
        }
    }
    pub(super) fn execute(&mut self, ctx: &egui::Context, target: Target, action: Action) {
        if let Action::Open(anchor) = action {
            let Some(rows) = self.snapshot.processes.as_ref() else {
                return;
            };
            let order = self
                .filtered
                .iter()
                .enumerate()
                .map(|(n, &i)| ((rows[i].pid, rows[i].start), n))
                .collect();
            self.preview = None;
            self.process_menu = Some(Menu {
                target,
                anchor,
                order,
                cursor: None,
                opened: ctx.input(|i| i.time),
            });
            ctx.memory_mut(|m| m.stop_text_input());
            ctx.request_repaint();
            return;
        }
        self.dismiss_menu();
        match target {
            Target::Group(name) => match action {
                Action::ToggleGroup => {
                    if !self.expanded.remove(&name) {
                        self.expanded.insert(name);
                    }
                    self.filter();
                }
                Action::CopyName => {
                    ctx.copy_text(name);
                    self.notify(ctx, "Group name copied".into());
                }
                _ => {}
            },
            Target::Process(key) => {
                let Some(row) = self.process(key) else {
                    return;
                };
                match action {
                    Action::Details => {
                        self.selection = Some(key);
                        self.preview = None;
                    }
                    Action::Close => {
                        self.selection = None;
                        self.preview = None;
                    }
                    Action::CopyPid => {
                        ctx.copy_text(row.pid.to_string());
                        self.notify(ctx, format!("Copied PID {}", row.pid));
                    }
                    Action::CopyName => {
                        ctx.copy_text(row.name.clone());
                        self.notify(ctx, "Process name copied".into());
                    }
                    Action::Pin => {
                        let msg = if self.pins.remove(&key) {
                            "Process unpinned"
                        } else {
                            self.pins.insert(key);
                            "Pinned to top"
                        };
                        self.filter();
                        self.notify(ctx, msg.into());
                    }
                    Action::Preview(label) if available_actions(row.state).contains(&label) => {
                        if label == "End process" {
                            self.prompt = Some(Prompt::new(row, label));
                        } else {
                            self.notify(ctx, format!("{label} preview · No signal sent"));
                        }
                    }
                    _ => {}
                }
            }
        }
        ctx.request_repaint();
    }

    pub(super) fn show_menu(&mut self, ctx: &egui::Context, p: Palette) {
        let Some(mut menu) = self.process_menu.take() else {
            return;
        };
        let now = ctx.input(|i| i.time);
        let close = ctx.input_mut(|i| {
            !i.focused
                || i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)
                || i.raw_scroll_delta != egui::Vec2::ZERO
        });
        if close || self.prompt.is_some() || self.quick.is_some() {
            self.filter();
            ctx.request_repaint();
            return;
        }
        let mut items = Vec::with_capacity(6);
        let (name, subtitle) = match &menu.target {
            Target::Process(key) => {
                let Some(row) = self.process(*key) else {
                    self.filter();
                    self.notify(ctx, "Process no longer available".into());
                    return;
                };
                items.extend([
                    (Action::Details, "Show details"),
                    (
                        Action::Pin,
                        if self.pins.contains(key) {
                            "Unpin"
                        } else {
                            "Pin to top"
                        },
                    ),
                    (Action::CopyPid, "Copy PID"),
                    (Action::CopyName, "Copy name"),
                ]);
                for &action in available_actions(row.state) {
                    items.push((Action::Preview(action), action));
                }
                (
                    row.name.as_str(),
                    format!("PID {}   ·   {}", row.pid, status(row.state)),
                )
            }
            Target::Group(name) => {
                let count = self.snapshot.processes.as_ref().map_or(0, |rows| {
                    self.filtered
                        .iter()
                        .filter(|&&i| rows[i].name == *name)
                        .count()
                });
                if !self.grouped || count < 2 {
                    self.filter();
                    return;
                }
                items.push((
                    Action::ToggleGroup,
                    if self.expanded.contains(name) {
                        "Collapse group"
                    } else {
                        "Expand group"
                    },
                ));
                items.push((Action::CopyName, "Copy group name"));
                (name.as_str(), format!("{count} processes"))
            }
        };
        let len = items.len();
        menu.cursor = menu.cursor.filter(|&idx| idx < len);
        let enter = ctx.input_mut(|i| {
            if i.pointer.delta() != egui::Vec2::ZERO {
                menu.cursor = None;
            }
            if i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown)
                || i.consume_key(egui::Modifiers::NONE, egui::Key::Tab)
            {
                menu.cursor = Some(menu.cursor.map_or(0, |n| (n + 1) % len));
            }
            if i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp)
                || i.consume_key(egui::Modifiers::SHIFT, egui::Key::Tab)
            {
                menu.cursor = Some(menu.cursor.map_or(len - 1, |n| (n + len - 1) % len));
            }
            i.consume_key(egui::Modifiers::NONE, egui::Key::Enter)
        });
        let bounds = ctx.content_rect().shrink(8.);
        let height = if bounds.height() < 345. { 32. } else { 38. };
        let size = vec2(
            260.,
            16. + 58. + height * len as f32 + if len > 4 { 28. } else { 0. },
        );
        let pos = origin(bounds, menu.anchor, size);
        let t = if self.reduced_motion {
            1.
        } else {
            design::ease(((now - menu.opened) / 0.15).clamp(0., 1.) as f32)
        };
        if t < 1. {
            ctx.request_repaint();
        }
        let mut chosen = None;
        let area = egui::Area::new("process-actions".into())
            .fixed_pos(pos + vec2(0., 3. * (1. - t)))
            .default_size(size)
            .order(egui::Order::Foreground)
            .fade_in(false)
            .constrain_to(bounds)
            .show(ctx, |ui| {
                ui.multiply_opacity(0.45 + 0.55 * t);
                frame(p).show(ui, |ui| {
                    ui.set_width(244.);
                    ui.spacing_mut().item_spacing = vec2(0., 0.);
                    let (header, _) = ui.allocate_exact_size(vec2(244., 58.), Sense::hover());
                    let center = header.left_center() + vec2(26., -2.);
                    self.icons.draw(ui, center, name, 32.);
                    ui.painter_at(header).text(
                        center + vec2(27., -10.),
                        Align2::LEFT_CENTER,
                        name,
                        design::bold(ui, 17.),
                        p.text,
                    );
                    ui.painter().text(
                        center + vec2(27., 11.),
                        Align2::LEFT_CENTER,
                        subtitle,
                        FontId::proportional(14.),
                        p.muted,
                    );
                    ui.painter().hline(
                        header.x_range().shrink(8.),
                        header.bottom() - 2.,
                        Stroke::new(1_f32, p.border),
                    );
                    for (index, &(action, label)) in items.iter().enumerate() {
                        if index == 4 {
                            let (sep, _) = ui.allocate_exact_size(vec2(244., 28.), Sense::hover());
                            ui.painter().hline(
                                sep.x_range().shrink(8.),
                                sep.top() + 2.,
                                Stroke::new(1_f32, p.border),
                            );
                            ui.painter().text(
                                sep.left_center() + vec2(12., 2.),
                                Align2::LEFT_CENTER,
                                "Preview only",
                                design::bold(ui, 14.),
                                p.muted,
                            );
                        }
                        let (r, response) =
                            ui.allocate_exact_size(vec2(244., height), Sense::click());
                        response.widget_info(|| {
                            egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label)
                        });
                        let hot = menu.cursor.map_or(response.hovered(), |i| i == index);
                        let amount = ctx.animate_bool_with_time(
                            response.id.with("highlight"),
                            hot,
                            if self.reduced_motion { 0. } else { 0.08 },
                        );
                        ui.painter().rect_filled(
                            r.shrink2(vec2(0., 1.)),
                            8.,
                            design::mix(p.surface, p.selected, amount),
                        );
                        let red = action == Action::Preview("End process");
                        let ink = if red { danger(self.light) } else { p.text };
                        glyph(
                            ui,
                            action,
                            r.left_center() + vec2(21., 0.),
                            if red {
                                ink
                            } else if hot {
                                p.accent
                            } else {
                                p.muted
                            },
                            self.expanded.contains(name),
                        );
                        ui.painter().text(
                            r.left_center() + vec2(43., 0.),
                            Align2::LEFT_CENTER,
                            label,
                            FontId::proportional(16.),
                            ink,
                        );
                        if response.clicked() || (enter && menu.cursor.unwrap_or(0) == index) {
                            chosen = Some(action);
                        }
                    }
                });
            });
        if let Some(action) = chosen {
            self.filter();
            self.execute(ctx, menu.target, action);
        } else if now > menu.opened
            && ctx.input(|i| {
                i.pointer.any_click()
                    && i.pointer
                        .interact_pos()
                        .is_some_and(|pos| !area.response.rect.contains(pos))
            })
        {
            self.filter();
            ctx.request_repaint();
        } else {
            self.process_menu = Some(menu);
        }
    }
}

#[test]
fn fits_near_every_corner() {
    let bounds = Rect::from_min_size(Pos2::ZERO, vec2(680., 480.));
    let size = vec2(260., 330.);
    for anchor in [
        bounds.left_top(),
        bounds.left_bottom(),
        bounds.right_top(),
        bounds.right_bottom(),
        bounds.center(),
    ] {
        assert!(bounds.contains_rect(Rect::from_min_size(origin(bounds, anchor, size), size)));
    }
}

#[test]
fn menu_holds_order_but_rechecks_the_target_before_actions() {
    let ctx = egui::Context::default();
    let mut app = App::default();
    app.snapshot.processes = Some(
        [1, 2]
            .map(|pid| Process {
                pid,
                start: 1,
                name: format!("app-{pid}"),
                state: 'R',
                threads: 1,
                rss: None,
                cpu: None,
                uid: None,
                disk_bytes_per_second: None,
            })
            .into(),
    );
    app.filter();
    let target = Target::Process((1, 1));
    app.execute(&ctx, target.clone(), Action::Open(Pos2::ZERO));
    app.snapshot.processes.as_mut().unwrap().reverse();
    app.filter();
    assert_eq!(app.filtered, [1, 0]);
    app.dismiss_menu();
    assert_eq!(app.filtered, [0, 1]);
    app.execute(&ctx, target.clone(), Action::Preview("Resume"));
    assert!(app.preview.is_none());
    app.execute(&ctx, target.clone(), Action::Open(Pos2::ZERO));
    app.snapshot.processes.as_mut().unwrap()[1].start = 2;
    app.execute(&ctx, target, Action::Pin);
    assert!(app.pins.is_empty());
    assert!(app.process_menu.is_none());
}
