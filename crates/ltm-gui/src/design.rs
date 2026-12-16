use crate::state::Page;
use eframe::egui::{self, Color32 as Color, Stroke, Ui, vec2};

#[derive(Clone, Copy)]
pub struct Palette {
    pub base: Color,
    pub surface: Color,
    pub rail: Color,
    pub text: Color,
    pub muted: Color,
    pub accent: Color,
    pub border: Color,
    pub selected: Color,
}
pub fn mix(a: Color, b: Color, f: f32) -> Color {
    let channel = |x: u8, y: u8| egui::lerp(x as f32..=y as f32, f) as u8;
    Color::from_rgb(
        channel(a.r(), b.r()),
        channel(a.g(), b.g()),
        channel(a.b(), b.b()),
    )
}
impl Palette {
    pub fn new(t: f32) -> Self {
        let rgb = |a: u32| Color::from_rgb((a >> 16) as u8, (a >> 8) as u8, a as u8);
        let c = |a, b| mix(rgb(a), rgb(b), t);
        Self {
            base: c(0x181a1f, 0xf6f7fa),
            surface: c(0x24272e, 0xffffff),
            rail: c(0x20242d, 0xe9eff8),
            text: c(0xf1f3f8, 0x191e28),
            muted: c(0xafb8c8, 0x586477),
            accent: c(0x76b6ff, 0x0966d9),
            border: c(0x353943, 0xe5e8ef),
            selected: c(0x304b70, 0xd3e5ff),
        }
    }
    pub fn card(self) -> egui::Frame {
        egui::Frame::new()
            .fill(self.surface)
            .stroke(Stroke::new(1_f32, self.border))
            .shadow(egui::epaint::Shadow {
                offset: [0, 2],
                blur: 7,
                spread: 0,
                color: Color::from_black_alpha(8),
            })
            .corner_radius(16)
            .inner_margin(19)
    }
}
pub fn bold(ui: &Ui, size: f32) -> egui::FontId {
    let family = egui::FontFamily::Name("semibold".into());
    if ui
        .style()
        .text_styles
        .contains_key(&egui::TextStyle::Name("semibold".into()))
    {
        egui::FontId::new(size, family)
    } else {
        egui::FontId::proportional(size)
    }
}
pub fn apply(ctx: &egui::Context, light: bool) {
    let p = Palette::new(if light { 1. } else { 0. });
    ctx.set_theme(if light {
        egui::Theme::Light
    } else {
        egui::Theme::Dark
    });
    ctx.style_mut(|s| {
        s.spacing.item_spacing = vec2(12., 10.);
        s.spacing.button_padding = vec2(14., 9.);
        s.text_styles
            .insert(egui::TextStyle::Heading, egui::FontId::proportional(21.));
        s.text_styles
            .insert(egui::TextStyle::Body, egui::FontId::proportional(17.));
        s.text_styles
            .insert(egui::TextStyle::Button, egui::FontId::proportional(16.));
        s.text_styles
            .insert(egui::TextStyle::Small, egui::FontId::proportional(15.));
        s.animation_time = 0.16;
        s.visuals.hyperlink_color = p.accent;
        let v = &mut s.visuals;
        for w in [
            &mut v.widgets.inactive,
            &mut v.widgets.hovered,
            &mut v.widgets.active,
        ] {
            w.corner_radius = 9.into();
        }
        v.window_fill = p.surface;
        v.window_corner_radius = 14.into();
        v.selection.bg_fill = if light {
            Color::from_rgb(214, 231, 252)
        } else {
            Color::from_rgb(48, 66, 91)
        };
        v.selection.stroke = Stroke::new(1.0_f32, p.accent);
        v.panel_fill = p.base;
        v.widgets.inactive.weak_bg_fill = if light {
            Color::from_gray(233)
        } else {
            Color::from_gray(57)
        };
        v.widgets.hovered.weak_bg_fill = if light {
            Color::from_gray(220)
        } else {
            Color::from_gray(67)
        };
        v.override_text_color = Some(if light {
            Color::from_gray(35)
        } else {
            Color::from_gray(234)
        });
        v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, p.accent);
        v.widgets.active.bg_stroke = Stroke::new(2.0_f32, p.accent);
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.border);
        v.widgets.noninteractive.fg_stroke.color = if light {
            Color::from_rgb(29, 40, 56)
        } else {
            Color::from_rgb(235, 235, 235)
        };
    });
}

// Draw in logical points to keep the symbols independent of installed fonts.
pub fn icon(ui: &Ui, center: egui::Pos2, page: Page, color: Color) {
    let painter = ui.painter();
    let stroke = Stroke::new(1.6_f32, color);
    let point = |x, y| center + vec2(x, y);
    let line = |x, y, a, b| {
        painter.line_segment([point(x, y), point(a, b)], stroke);
    };
    let rect = |x, y, w, h| {
        painter.rect_stroke(
            egui::Rect::from_center_size(point(x, y), vec2(w, h)),
            1.,
            stroke,
            egui::StrokeKind::Middle,
        );
    };
    match page {
        Page::Overview => {
            for x in [-4.5, 4.5] {
                for y in [-4.5, 4.5] {
                    rect(x, y, 6., 6.);
                }
            }
        }
        Page::Processes => {
            for y in [-5., 0., 5.] {
                line(-7., y, -5., y);
                line(-2., y, 8., y);
            }
        }
        Page::Performance => {
            line(-8., 2., -4., 2.);
            line(-4., 2., -1., -7.);
            line(-1., -7., 3., 7.);
            line(3., 7., 5., 0.);
            line(5., 0., 9., 0.);
        }
        Page::Cpu => {
            rect(0., 0., 13., 13.);
            rect(0., 0., 6., 6.);
            for i in [-4., 0., 4.] {
                for side in [-1., 1.] {
                    line(i, side * 7., i, side * 9.);
                    line(side * 7., i, side * 9., i);
                }
            }
        }
        Page::Memory => {
            rect(0., -1., 18., 11.);
            for i in [-6., -2., 2., 6.] {
                line(i, 5., i, 7.);
            }
            for i in [-5., 0., 5.] {
                line(i, -3., i, 1.);
            }
        }
        Page::Storage => {
            rect(0., 4., 18., 7.);
            line(-9., 1., -6., -7.);
            line(9., 1., 6., -7.);
            line(-6., -7., 6., -7.);
            line(4., 4., 5., 4.);
        }
        Page::System => {
            painter.circle_stroke(center, 8.5, stroke);
            line(0., -1., 0., 5.);
            painter.circle_filled(point(0., -4.), 1.2, color);
        }
        Page::Gpu => {
            rect(0., 0., 16., 11.);
            painter.circle_stroke(point(-2., 0.), 3., stroke);
            line(-5., 8., 4., 8.);
        }
        Page::Network => {
            rect(0., -6., 6., 4.);
            line(0., -4., 0., 1.);
            line(-6., 1., 6., 1.);
            for x in [-6., 6.] {
                line(x, 1., x, 4.);
                rect(x, 6., 5., 4.);
            }
        }
        Page::Services => {
            for (x, h) in [(-6., 4.), (0., 7.), (6., 5.)] {
                rect(x, 0., 3., 2. * h);
            }
        }
        Page::Security => {
            painter.add(egui::Shape::closed_line(
                vec![
                    point(0., -8.),
                    point(7., -5.),
                    point(6., 3.),
                    point(0., 8.),
                    point(-6., 3.),
                    point(-7., -5.),
                ],
                stroke,
            ));
        }
        Page::Settings => {
            for (x, y) in [(-3., -5.), (3., 0.), (-2., 5.)] {
                line(-8., y, x - 2., y);
                line(x + 2., y, 8., y);
                painter.circle_stroke(point(x, y), 2., stroke);
            }
        }
    }
}

pub fn install_font(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    for path in [
        "/usr/share/fonts/truetype/lato/Lato-Regular.ttf",
        "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    ] {
        if let Ok(data) = std::fs::read(path) {
            fonts
                .font_data
                .insert("desktop".into(), egui::FontData::from_owned(data).into());
            fonts
                .families
                .entry(egui::FontFamily::Proportional)
                .or_default()
                .insert(0, "desktop".into());
            if let Ok(weight) = std::fs::read("/usr/share/fonts/truetype/lato/Lato-Bold.ttf") {
                let family = egui::FontFamily::Name("semibold".into());
                fonts
                    .font_data
                    .insert("weight".into(), egui::FontData::from_owned(weight).into());
                let mut names = fonts.families[&egui::FontFamily::Proportional].clone();
                names.insert(0, "weight".into());
                fonts.families.insert(family.clone(), names);
                ctx.all_styles_mut(|s| {
                    s.text_styles.insert(
                        egui::TextStyle::Name("semibold".into()),
                        egui::FontId::new(17., family.clone()),
                    );
                });
            }
            ctx.set_fonts(fonts);
            break;
        }
    }
}
pub fn lens(ui: &Ui, c: egui::Pos2, color: Color) {
    let c = c - vec2(2., 2.);
    let stroke = Stroke::new(2_f32, color);
    ui.painter().circle_stroke(c, 7., stroke);
    ui.painter()
        .line_segment([c + vec2(5., 5.), c + vec2(11., 11.)], stroke);
}
pub fn search(ui: &mut Ui, q: &mut String, hint: &str, focus: bool, p: Palette) -> bool {
    let id = ui.make_persistent_id(hint);
    let active = ui.memory(|m| m.has_focus(id));
    let mut changed = false;
    let frame = egui::Frame::new()
        .fill(p.surface)
        .corner_radius(13)
        .stroke(Stroke::new(
            1.5_f32,
            if active { p.accent } else { p.border },
        ))
        .inner_margin(10);
    let area = frame.show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            let (icon, _) = ui.allocate_exact_size(vec2(28., 30.), egui::Sense::hover());
            lens(ui, icon.center(), if active { p.accent } else { p.muted });
            let input = ui.add_sized(
                [ui.available_width() - 46., 30.],
                egui::TextEdit::singleline(q)
                    .id(id)
                    .font(egui::FontId::proportional(18.))
                    .frame(false)
                    .hint_text(hint)
                    .vertical_align(egui::Align::Center),
            );
            if focus {
                input.request_focus();
            }
            changed = input.changed();
            if !q.is_empty()
                && ui
                    .add_sized(
                        [30., 30.],
                        egui::Button::new(egui::RichText::new("×").size(24.)).frame(false),
                    )
                    .on_hover_text("Clear search")
                    .clicked()
            {
                q.clear();
                changed = true;
                input.request_focus();
            }
        });
    });
    if area.response.contains_pointer() && ui.input(|i| i.pointer.primary_clicked()) {
        ui.memory_mut(|m| m.request_focus(id));
    }
    changed
}

// Analytic critically damped spring. Retarget from the current position.
pub fn ease(t: f32) -> f32 {
    if t >= 1. {
        return 1.;
    }
    1. - (1. + 8. * t) * (-8. * t).exp()
}
pub fn spring(ctx: &egui::Context, key: &str, target: f32, instant: bool) -> f32 {
    let id = egui::Id::new(("spring", key));
    let now = ctx.input(|i| i.time);
    let (from, to, start) = ctx
        .data(|d| d.get_temp::<(f32, f32, f64)>(id))
        .unwrap_or((target, target, now));
    let value = if instant {
        target
    } else {
        egui::lerp(from..=to, ease(((now - start) / 0.32) as f32))
    };
    if to != target || instant || from == to {
        ctx.data_mut(|d| d.insert_temp(id, (value, target, now)));
    }
    if value != target {
        ctx.request_repaint();
    }
    value
}
pub fn theme_icon(ui: &Ui, c: egui::Pos2, light: bool, color: Color) {
    let painter = ui.painter();
    let stroke = Stroke::new(1.7_f32, color);
    if light {
        let mut points = Vec::new();
        for i in 0..=30 {
            points.push(c + egui::Vec2::angled(-1.57 - i as f32 * 4.71 / 30.) * 9.);
        }
        painter.add(egui::Shape::line(points, stroke));
        let mut points = Vec::new();
        for i in 0..=16 {
            points
                .push(c + vec2(7., -7.) + egui::Vec2::angled(1.29 + i as f32 * 2.14 / 16.) * 7.28);
        }
        painter.add(egui::Shape::line(points, stroke));
    } else {
        painter.circle_stroke(c, 5., stroke);
        for i in 0..8 {
            let v = egui::Vec2::angled(i as f32 * std::f32::consts::FRAC_PI_4);
            painter.line_segment([c + v * 7., c + v * 10.], stroke);
        }
    }
}
pub fn logo(ui: &Ui, c: egui::Pos2, size: f32) {
    let rect = egui::Rect::from_center_size(c, vec2(size, size));
    ui.painter()
        .rect_filled(rect, (size * 0.28) as u8, Color::from_rgb(29, 121, 246));
    let pts = [
        (-0.36, 0.03),
        (-0.2, 0.03),
        (-0.09, -0.24),
        (0.06, 0.26),
        (0.18, -0.04),
        (0.36, -0.04),
    ]
    .map(|(x, y)| c + vec2(x, y) * size);
    ui.painter().add(egui::Shape::line(
        pts.to_vec(),
        Stroke::new(size * 0.07, Color::WHITE),
    ));
}

// Read the GNOME accessibility preference once before opening the first frame.
// Other desktops can use the in-app switch.
pub fn reduce_motion() -> bool {
    if std::env::var("XDG_CURRENT_DESKTOP").is_ok_and(|v| v.contains("GNOME")) {
        return std::process::Command::new("/usr/bin/gsettings")
            .args(["get", "org.gnome.desktop.interface", "enable-animations"])
            .output()
            .is_ok_and(|out| out.status.success() && out.stdout == b"false\n");
    }
    false
}

/// A short entrance for transient surfaces. Track consecutive passes so a menu
/// held open across sparse sample updates never restarts its animation.
pub fn reveal(ui: &mut Ui, reduced: bool) {
    if reduced {
        return;
    }
    let now = ui.input(|i| i.time);
    let pass = ui.ctx().cumulative_pass_nr();
    let key = ui.id().with("enter");
    let start = ui.data_mut(|m| {
        let start = m
            .get_temp::<(u64, f64)>(key)
            .filter(|(prev, _)| *prev + 1 >= pass)
            .map_or(now, |(_, t)| t);
        m.insert_temp(key, (pass, start));
        start
    });
    let t = ((now - start) / 0.16).clamp(0., 1.) as f32;
    if t < 1. {
        ui.multiply_opacity(0.5 + 0.5 * ease(t));
        ui.ctx().request_repaint();
    }
}

#[test]
fn spring_settles_without_overshoot() {
    let mut value = ease(0.);
    assert_eq!(value, 0.);
    for step in 1..=100 {
        let next = ease(step as f32 / 100.);
        assert!(next >= value && next <= 1.);
        value = next;
    }
    assert_eq!(value, 1.);
}
