mod menu;
mod table;
pub use menu::Menu;
use menu::{Action, Target};

use crate::{App, Palette, design, state::rate};
use eframe::egui::{self, Align2, FontId, RichText, Stroke, Ui, vec2};
use ltm_core::Process;
use std::collections::{HashMap, HashSet};

type Key = (u32, u64);

#[derive(Default, Debug, PartialEq, Eq, Clone, Copy)]
pub enum Filter {
    #[default]
    All,
    Pinned,
    Running,
    Sleeping,
    Stopped,
    Waiting,
    Zombie,
}
impl Filter {
    const ALL: [Self; 7] = [
        Self::All,
        Self::Pinned,
        Self::Running,
        Self::Sleeping,
        Self::Stopped,
        Self::Waiting,
        Self::Zombie,
    ];
    fn label(self) -> &'static str {
        match self {
            Self::All => "All states",
            Self::Pinned => "Pinned",
            Self::Running => "Running",
            Self::Sleeping => "Sleeping",
            Self::Stopped => "Stopped",
            Self::Waiting => "Waiting",
            Self::Zombie => "Zombie",
        }
    }
    pub(crate) fn matches(self, row: &Process, pinned: bool) -> bool {
        match self {
            Self::All => true,
            Self::Pinned => pinned,
            _ => status(row.state) == self.label(),
        }
    }
}
fn status(state: char) -> &'static str {
    match state {
        'R' => "Running",
        'S' => "Sleeping",
        'D' => "Waiting",
        'Z' => "Zombie",
        'T' => "Stopped",
        't' => "Traced",
        'I' => "Idle",
        'X' | 'x' => "Exited",
        _ => "Other",
    }
}
fn available_actions(state: char) -> &'static [&'static str] {
    match state {
        'T' => &["Resume", "End process"],
        'R' | 'S' | 'D' => &["Suspend", "End process"],
        // Tracing stops belong to a debugger. Do not present them as user suspensions.
        _ => &[],
    }
}
pub struct GroupRow {
    index: usize,
    count: usize,
    child: bool,
}

pub fn groups(rows: &[Process], indices: &[usize], expanded: &HashSet<String>) -> Vec<GroupRow> {
    let mut members = HashMap::new();
    for &i in indices {
        members
            .entry(&rows[i].name)
            .or_insert_with(Vec::new)
            .push(i);
    }
    let mut result = Vec::new();
    for &i in indices {
        let name = &rows[i].name;
        if let Some(list) = members.remove(name) {
            let count = list.len();
            result.push(GroupRow {
                index: i,
                count,
                child: false,
            });
            if count > 1 && expanded.contains(name) {
                result.extend(list.into_iter().map(|index| GroupRow {
                    index,
                    count: 1,
                    child: true,
                }));
            }
        }
    }
    result
}
pub struct Prompt {
    key: (u32, u64),
    action: &'static str,
    name: String,
}
impl Prompt {
    fn new(row: &Process, action: &'static str) -> Self {
        Self {
            key: (row.pid, row.start),
            name: row.name.clone(),
            action,
        }
    }
}
fn cpu(row: &Process) -> String {
    row.cpu.map_or("—".into(), |v| format!("{v:.1}%"))
}
fn rss(row: &Process) -> String {
    row.rss
        .map_or("—".into(), |v| format!("{:.1} MiB", v as f64 / 1048576.))
}
impl App {
    pub fn action_dialog(&mut self, ctx: &egui::Context, p: Palette) {
        let Some(prompt) = &self.prompt else {
            return;
        };
        let res = egui::Modal::new("process-preview".into())
            .frame(p.card())
            .show(ctx, |ui| {
                design::reveal(ui, self.reduced_motion);
                ui.set_width(380.);
                ui.heading(format!("{} · Preview", prompt.action));
                ui.label(format!("{}   ·   PID {}", prompt.name, prompt.key.0));
                ui.label("This preview leaves the process unchanged. No signal will be sent.");
                ui.horizontal(|ui| {
                    if ui.button("Cancel").clicked() {
                        return Some(false);
                    }
                    let text = "Preview ending process";
                    if ui.button(RichText::new(text).color(p.accent)).clicked() {
                        return Some(true);
                    }
                    None
                })
                .inner
            });
        if res.inner == Some(true) {
            self.selection = Some(prompt.key);
            self.preview = Some((
                "Preview complete · No signal sent".into(),
                ctx.input(|i| i.time),
            ));
        }
        if res.inner.is_some() || res.should_close() {
            self.prompt = None;
        }
    }
}
#[test]
fn groups_preserve_sort_order_and_filter_members() {
    let rows: Vec<_> = ["a", "b", "a", "a"]
        .into_iter()
        .enumerate()
        .map(|(idx, name)| Process {
            pid: idx as u32 + 1,
            start: 10,
            name: name.into(),
            state: 'R',
            threads: 1,
            rss: None,
            cpu: None,
            uid: None,
            disk_bytes_per_second: None,
        })
        .collect();
    let order = [1, 2, 0];
    let collapsed = groups(&rows, &order, &HashSet::new());
    assert_eq!(collapsed.len(), 2);
    assert_eq!(collapsed[1].count, 2);
    let opened = groups(&rows, &order, &HashSet::from(["a".into()]));
    assert_eq!(
        opened.iter().map(|r| r.index).collect::<Vec<_>>(),
        [1, 2, 2, 0]
    );
    assert!(opened[2].child && opened[3].child);
}

#[test]
fn resume_only_for_job_control_stops() {
    for state in ['R', 'S', 'D'] {
        assert_eq!(available_actions(state), ["Suspend", "End process"]);
    }
    assert_eq!(available_actions('T'), ["Resume", "End process"]);
    for state in ['Z', 't', 'X', 'x', 'I', '?'] {
        assert!(available_actions(state).is_empty());
    }
}

impl App {
    fn notify(&mut self, ctx: &egui::Context, text: String) {
        self.preview = Some((text, ctx.input(|i| i.time)));
        ctx.request_repaint();
    }

    fn notice(&mut self, ui: &Ui, p: Palette) {
        let Some((text, start)) = &self.preview else {
            return;
        };
        let t = ui.input(|i| i.time) - start;
        if t >= 2.0 {
            self.preview = None;
            return;
        }
        let alpha = if self.reduced_motion {
            1.
        } else {
            ((2. - t) * 5.).min(1.) as f32
        };
        if alpha < 1. {
            ui.ctx().request_repaint();
        } else {
            let deadline = if self.reduced_motion { 2. } else { 1.81 };
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_secs_f64(
                    (deadline - t).max(0.02),
                ));
        }
        let center = ui.max_rect().center_bottom() - vec2(0., 30.);
        let painter = ui.ctx().layer_painter(egui::LayerId::new(
            egui::Order::Tooltip,
            "process-feedback".into(),
        ));
        let galley = painter.layout_no_wrap(text.clone(), design::bold(ui, 16.), p.base);
        painter.rect_filled(
            egui::Rect::from_center_size(center, galley.size() + vec2(32., 18.)),
            18.,
            p.text.gamma_multiply(alpha),
        );
        painter.galley_with_override_text_color(
            center - galley.size() * 0.5,
            galley,
            p.base.gamma_multiply(alpha),
        );
    }

    fn toolbar(&mut self, ui: &mut Ui, p: Palette) -> bool {
        let mut changed = false;
        let width = ui.available_width();
        let group_width = if width >= 690. { 158. } else { 50. };
        let count = width >= 780. && self.snapshot.processes.is_some();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 10.;
            let remaining = width - group_width - 164. - if count { 120. } else { 0. };
            ui.allocate_ui_with_layout(
                vec2(remaining, 53.),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    changed |= design::search(
                        ui,
                        &mut self.query,
                        "Search name or PID",
                        std::mem::take(&mut self.focus_search),
                        p,
                    );
                },
            );
            if count {
                let total = self.snapshot.processes.as_ref().map_or(0, Vec::len);
                let label = if self.filtered.len() == total {
                    format!("{total} processes")
                } else {
                    format!("{} of {total}", self.filtered.len())
                };
                let (r, _) = ui.allocate_exact_size(vec2(110., 42.), egui::Sense::hover());
                ui.painter().text(
                    r.center(),
                    Align2::CENTER_CENTER,
                    label,
                    FontId::proportional(15.),
                    p.muted,
                );
            }
            let filter = ui.add_sized(
                [144., 46.],
                egui::Button::new("")
                    .fill(if self.status_filter == Filter::All {
                        p.surface
                    } else {
                        p.selected
                    })
                    .corner_radius(12)
                    .stroke(Stroke::new(1_f32, p.border)),
            );
            let c = filter.rect.left_center() + vec2(21., 0.);
            for (i, w) in [8., 5., 2.].into_iter().enumerate() {
                let pt = c + vec2(0., (i as f32 - 1.) * 4.);
                ui.painter().line_segment(
                    [pt - vec2(w, 0.), pt + vec2(w, 0.)],
                    Stroke::new(1.6_f32, p.muted),
                );
            }
            ui.painter().text(
                c + vec2(17., 0.),
                Align2::LEFT_CENTER,
                self.status_filter.label(),
                FontId::proportional(16.),
                p.text,
            );
            menu::chevron(
                ui,
                filter.rect.right_center() - vec2(17., 0.),
                true,
                p.muted,
            );
            filter.widget_info(|| {
                egui::WidgetInfo::labeled(
                    egui::WidgetType::Button,
                    true,
                    self.status_filter.label(),
                )
            });
            egui::Popup::menu(&filter)
                .width(158.)
                .frame(menu::frame(p))
                .show(|ui| {
                    ui.set_width(150.);
                    ui.spacing_mut().item_spacing.y = 2.;
                    for option in Filter::ALL {
                        if ui
                            .add_sized(
                                [150., 34.],
                                egui::Button::selectable(
                                    self.status_filter == option,
                                    option.label(),
                                ),
                            )
                            .clicked()
                        {
                            self.status_filter = option;
                            changed = true;
                        }
                    }
                });
            let group = ui.add_sized(
                [group_width, 46.],
                egui::Button::new("")
                    .fill(if self.grouped { p.selected } else { p.surface })
                    .corner_radius(12)
                    .stroke(Stroke::new(1_f32, p.border)),
            );
            let ink = if self.grouped { p.accent } else { p.muted };
            let c = group.rect.left_center() + vec2(24., 0.);
            for y in [-5., 0., 5.] {
                let pt = c + vec2(0., y);
                ui.painter().line_segment(
                    [pt - vec2(8., 2.), pt + vec2(0., 2.)],
                    Stroke::new(1.6_f32, ink),
                );
                ui.painter().line_segment(
                    [pt + vec2(0., 2.), pt + vec2(8., -2.)],
                    Stroke::new(1.6_f32, ink),
                );
            }
            if group_width > 50. {
                ui.painter().text(
                    c + vec2(17., 0.),
                    Align2::LEFT_CENTER,
                    "Group by name",
                    FontId::proportional(16.),
                    if self.grouped { ink } else { p.text },
                );
            }
            group.widget_info(|| {
                egui::WidgetInfo::selected(
                    egui::WidgetType::Checkbox,
                    true,
                    self.grouped,
                    "Group by name",
                )
            });
            if group
                .on_hover_text(if self.grouped {
                    "Show individual processes"
                } else {
                    "Group by name"
                })
                .clicked()
            {
                self.grouped = !self.grouped;
                changed = true;
            }
        });
        if changed {
            self.filter();
        }
        changed
    }

    pub fn processes(&mut self, ui: &mut Ui, p: Palette) {
        let reset = self.toolbar(ui, p);
        let compact = ui.available_width() < 545. || ui.available_height() < 320.;
        let height = if compact { 62. } else { 108. };
        let area = ui.available_rect_before_wrap();
        let selected = self.selection.and_then(|key| self.process(key));
        let target = if selected.is_some() { height + 10. } else { 0. };
        let inset = design::spring(ui.ctx(), "inspector", target, self.reduced_motion);
        let mut table_rect = area;
        table_rect.max.y -= inset;
        let mut table = ui.new_child(
            egui::UiBuilder::new()
                .id_salt("process-table")
                .max_rect(table_rect),
        );
        table.set_clip_rect(table_rect);
        let mut event = self.table(&mut table, p, reset);
        if let Some(key) = self.selection
            && let Some(row) = self.process(key)
            && inset > 1.
        {
            let rect = egui::Rect::from_min_size(
                egui::pos2(area.left(), table_rect.bottom() + 10.),
                vec2(area.width(), height),
            );
            let mut details = ui.new_child(
                egui::UiBuilder::new()
                    .id_salt("process-details")
                    .max_rect(rect),
            );
            details.set_clip_rect(rect.intersect(area));
            details.multiply_opacity((inset / height).min(1.));
            if let Some(action) = self.inspector(&mut details, p, row, compact)
                && self.process_menu.is_none()
            {
                event = Some((Target::Process(key), action));
            }
        }
        if let Some((target, action)) = event {
            self.execute(ui.ctx(), target, action);
        }
        self.show_menu(ui.ctx(), p);
        self.notice(&table, p);
    }

    fn process(&self, key: Key) -> Option<&Process> {
        self.snapshot
            .processes
            .as_ref()?
            .iter()
            .find(|row| (row.pid, row.start) == key)
    }

    fn inspector(&self, ui: &mut Ui, p: Palette, row: &Process, compact: bool) -> Option<Action> {
        let pinned = self.pins.contains(&(row.pid, row.start));
        let mut action = None;
        p.card().inner_margin(12).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing = vec2(8., 8.);
            ui.spacing_mut().button_padding = vec2(11., 7.);
            ui.horizontal(|ui| {
                let (slot, _) = ui.allocate_exact_size(vec2(34., 36.), egui::Sense::hover());
                self.icons.draw(ui, slot.center(), &row.name, 32.);
                let width = ui.available_width();
                let name = ui.add(
                    egui::Label::new(RichText::new(&row.name).font(design::bold(ui, 18.)))
                        .truncate(),
                );
                name.on_hover_text(&row.name);
                if ui.available_width() > 245. {
                    ui.label(
                        RichText::new(format!("PID {}  ·  {}", row.pid, status(row.state)))
                            .color(p.muted)
                            .size(15.),
                    );
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add_sized(
                            [32., 32.],
                            egui::Button::new(RichText::new("×").size(21.)).frame(false),
                        )
                        .on_hover_text("Close details    Esc")
                        .clicked()
                    {
                        action = Some(Action::Close);
                    }
                    if compact {
                        let more = ui.button("•••");
                        let anchor = more.rect.right_top();
                        if more.on_hover_text("Process actions    Shift+F10").clicked() {
                            action = Some(Action::Open(anchor));
                        }
                    } else if width > 630. && ui.available_width() > 290. {
                        ui.label(
                            RichText::new(format!(
                                "{} {}    ·    {} RSS    ·    {} CPU",
                                row.threads,
                                if row.threads == 1 {
                                    "thread"
                                } else {
                                    "threads"
                                },
                                rss(row),
                                cpu(row)
                            ))
                            .size(15.)
                            .color(p.muted),
                        );
                    }
                });
            });
            if !compact {
                ui.horizontal(|ui| {
                    if ui.button(if pinned { "Unpin" } else { "Pin" }).clicked() {
                        action = Some(Action::Pin);
                    }
                    if ui.button("Copy PID").clicked() {
                        action = Some(Action::CopyPid);
                    }
                    let actions = available_actions(row.state);
                    if !actions.is_empty() {
                        ui.separator();
                        ui.label(RichText::new("Preview only").size(14.).color(p.muted));
                        for &item in actions {
                            let color = if item == "End process" {
                                menu::danger(self.light)
                            } else {
                                p.text
                            };
                            if ui.button(RichText::new(item).color(color)).clicked() {
                                action = Some(Action::Preview(item));
                            }
                        }
                    }
                });
            }
        });
        action
    }
}
