//! Client-side Linux decorations. Window state always comes from the compositor.
use crate::{Palette, design};
use eframe::egui::{
    self, Color32, CursorIcon, Rect, Stroke, Ui, ViewportCommand as Command, vec2,
    viewport::ResizeDirection as Edge,
};

#[derive(Clone, Copy)]
pub struct Window {
    full: bool,
    maximized: bool,
}

fn edge(rect: Rect, pos: egui::Pos2) -> Option<(Edge, CursorIcon)> {
    let dx = (pos.x - rect.left()).min(rect.right() - pos.x);
    let dy = (pos.y - rect.top()).min(rect.bottom() - pos.y);
    if !rect.contains(pos) || (dx > 5. && dy > 5.) {
        return None;
    }
    let west = pos.x < rect.center().x;
    let north = pos.y < rect.center().y;
    Some(if dx < 15. && dy < 15. {
        match (west, north) {
            (true, true) => (Edge::NorthWest, CursorIcon::ResizeNwSe),
            (false, true) => (Edge::NorthEast, CursorIcon::ResizeNeSw),
            (true, false) => (Edge::SouthWest, CursorIcon::ResizeNeSw),
            (false, false) => (Edge::SouthEast, CursorIcon::ResizeNwSe),
        }
    } else if dx < dy {
        (
            if west { Edge::West } else { Edge::East },
            CursorIcon::ResizeHorizontal,
        )
    } else {
        (
            if north { Edge::North } else { Edge::South },
            CursorIcon::ResizeVertical,
        )
    })
}
impl Window {
    pub fn read(ctx: &egui::Context) -> Self {
        ctx.input(|i| Self {
            full: i.viewport().fullscreen.unwrap_or(false),
            maximized: i.viewport().maximized.unwrap_or(false),
        })
    }
    pub fn frame(self, p: Palette) -> egui::Frame {
        let flat = self.full || self.maximized;
        egui::Frame::new()
            .fill(p.base)
            .corner_radius(if flat { 0 } else { 18 })
            .stroke(if flat {
                Stroke::NONE
            } else {
                Stroke::new(1_f32, design::mix(p.border, p.muted, 0.24))
            })
    }
    pub fn input(self, ctx: &egui::Context) {
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::F11))
            || self.full
                && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
        {
            ctx.send_viewport_cmd(Command::Fullscreen(!self.full));
        }
        if self.full || self.maximized {
            return;
        }
        let Some(pos) = ctx.pointer_hover_pos() else {
            return;
        };
        if let Some((direction, cursor)) = edge(ctx.content_rect(), pos) {
            ctx.set_cursor_icon(cursor);
            if ctx.input(|i| i.pointer.primary_pressed()) {
                ctx.send_viewport_cmd(Command::BeginResize(direction));
            }
        }
    }
    pub fn title(self, ctx: &egui::Context, bottom: f32, controls: Rect, toggle: Rect) {
        // Issue the native move on press while the compositor still owns the
        // button serial. Waiting for egui's drag threshold loses short drags.
        let Some(pos) = ctx.input(|i| {
            i.pointer
                .press_origin()
                .filter(|_| i.pointer.primary_pressed())
        }) else {
            return;
        };
        if self.full
            || pos.y >= bottom
            || controls.contains(pos)
            || toggle.contains(pos)
            || (!self.maximized && edge(ctx.content_rect(), pos).is_some())
            || ctx
                .layer_id_at(pos)
                .is_some_and(|layer| layer.order > egui::Order::Background)
        {
            return;
        }
        let now = ctx.input(|i| i.time);
        let (delay, dist) = ctx.options(|o| {
            (
                o.input_options.max_double_click_delay,
                o.input_options.max_click_dist,
            )
        });
        let id = egui::Id::new("title press");
        // Some window managers consume the release after a native move.
        let twice = ctx.data_mut(|d| {
            let double = d
                .get_temp::<(f64, egui::Pos2)>(id)
                .is_some_and(|(time, last)| now - time < delay && last.distance(pos) <= dist);
            if double {
                d.remove::<(f64, egui::Pos2)>(id);
            } else {
                d.insert_temp(id, (now, pos));
            }
            double
        });
        if twice {
            ctx.send_viewport_cmd(Command::Maximized(!self.maximized));
        } else if ctx.input(|i| i.pointer.primary_down()) {
            ctx.send_viewport_cmd(Command::StartDrag);
        }
    }

    pub fn buttons(self, ui: &mut Ui, p: Palette) {
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.x = 6.;
            self.button(ui, p, Control::Close);
            if !self.full {
                self.button(ui, p, Control::Maximize);
            }
            self.button(ui, p, Control::Full);
            self.button(ui, p, Control::Minimize);
        });
    }
    fn button(self, ui: &mut Ui, p: Palette, kind: Control) {
        let (label, command) = match kind {
            Control::Close => ("Close", Command::Close),
            Control::Minimize => ("Minimize", Command::Minimized(true)),
            Control::Maximize => (
                if self.maximized {
                    "Restore window"
                } else {
                    "Maximize"
                },
                Command::Maximized(!self.maximized),
            ),
            Control::Full => (
                if self.full {
                    "Exit fullscreen    F11"
                } else {
                    "Fullscreen    F11"
                },
                Command::Fullscreen(!self.full),
            ),
        };
        let (rect, res) = ui.allocate_exact_size(vec2(32., 40.), egui::Sense::click());
        let res = res.on_hover_text(label);
        res.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label));
        let hover = ui
            .ctx()
            .animate_bool(res.id.with("hover"), res.hovered() || res.has_focus());
        let close = matches!(kind, Control::Close);
        let fill = design::mix(
            p.rail,
            if close {
                Color32::from_rgb(219, 57, 65)
            } else {
                p.selected
            },
            hover,
        );
        let ink = design::mix(p.text, if close { Color32::WHITE } else { p.accent }, hover);
        let c = rect.center();
        let pen = Stroke::new(1.65_f32, ink);
        let painter = ui.painter();
        painter.circle_filled(
            c,
            if res.is_pointer_button_down_on() {
                13.
            } else {
                15.
            },
            fill,
        );
        let line = |x, y, a, b| {
            painter.line_segment([c + vec2(x, y), c + vec2(a, b)], pen);
        };
        let square = |x, y, w| {
            painter.rect_stroke(
                Rect::from_center_size(c + vec2(x, y), vec2(w, w)),
                2.,
                pen,
                egui::StrokeKind::Middle,
            );
        };
        match kind {
            Control::Close => {
                line(-5., -5., 5., 5.);
                line(5., -5., -5., 5.);
            }
            Control::Minimize => line(-6., 1., 6., 1.),
            Control::Maximize if self.maximized => {
                square(-1.5, 1.5, 9.);
                line(-3., -6., 6., -6.);
                line(6., -6., 6., 3.);
            }
            Control::Maximize => square(0., 0., 11.),
            Control::Full => {
                for i in [-1., 1.] {
                    let a = if self.full { 1. } else { 6. } * i;
                    let b = if self.full { 6. } else { 1. } * i;
                    line(a, -a, b, -a);
                    line(a, -a, a, -b);
                    line(a, -a, b, -b);
                }
            }
        }
        if res.clicked() {
            ui.ctx().send_viewport_cmd(command);
        }
    }
}
enum Control {
    Close,
    Minimize,
    Maximize,
    Full,
}

#[test]
fn resize_only_on_window_edges() {
    let rect = Rect::from_min_size(egui::Pos2::ZERO, vec2(900., 600.));
    assert!(matches!(
        edge(rect, rect.left_top()),
        Some((Edge::NorthWest, _))
    ));
    assert!(matches!(
        edge(rect, rect.right_center()),
        Some((Edge::East, _))
    ));
    assert!(matches!(
        edge(rect, rect.center_bottom()),
        Some((Edge::South, _))
    ));
    assert!(edge(rect, rect.center()).is_none());
}

#[test]
fn title_moves_on_press_but_reserves_buttons_and_resize_edges() {
    let moves = |pos: egui::Pos2, full: bool| {
        let ctx = egui::Context::default();
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1200., 800.))),
            events: vec![egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            }],
            ..Default::default()
        };
        let out = ctx.run(input, |ctx| {
            let frame = Window {
                full,
                maximized: false,
            };
            frame.title(
                ctx,
                80.,
                Rect::from_min_size(egui::pos2(680., 18.), vec2(505., 42.)),
                Rect::from_min_size(egui::pos2(200., 18.), vec2(38., 42.)),
            );
        });
        out.viewport_output.values().any(|v| {
            v.commands
                .iter()
                .any(|cmd| matches!(cmd, Command::StartDrag))
        })
    };
    for x in [80., 310., 510.] {
        assert!(moves(egui::pos2(x, 34.), false));
    }
    for (x, y) in [
        (212., 40.),
        (715., 37.),
        (1164., 35.),
        (440., 2.),
        (440., 89.),
    ] {
        assert!(!moves(egui::pos2(x, y), false));
    }
    assert!(!moves(egui::pos2(440., 26.), true));
}
