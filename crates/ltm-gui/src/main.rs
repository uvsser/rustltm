#![forbid(unsafe_code)]
mod charts;
mod design;
mod icons;
mod overview;
mod pages;
mod processes;
mod startup;
mod state;
mod window;

use design::{Palette, bold};
use eframe::egui::{self, Align2, FontId, Frame, RichText, Stroke, Ui, vec2};
use state::{App, Page, Resource};

fn main() -> std::process::ExitCode {
    if let Err(reason) = startup::check_account() {
        eprintln!("RustLTM cannot start. {reason}");
        return std::process::ExitCode::FAILURE;
    }
    let mut viewport = egui::ViewportBuilder::default()
        .with_app_id("org.rustltm.RustLTM")
        .with_inner_size([1200., 800.])
        .with_min_inner_size([680., 480.])
        .with_resizable(true)
        .with_transparent(true)
        .with_decorations(false);
    if let Some(icon) = icons::window_icon() {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        viewport,
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };
    match eframe::run_native(
        "RustLTM",
        options,
        Box::new(|cc| {
            design::install_font(&cc.egui_ctx);
            design::apply(&cc.egui_ctx, false);
            let ctx = cc.egui_ctx.clone();
            let monitor = ltm_core::Monitor::start(move || ctx.request_repaint()).ok();
            Ok(Box::new(App {
                initial_error: monitor.is_none(),
                monitor,
                reduced_motion: design::reduce_motion(),
                icons: icons::Apps::load(&cc.egui_ctx),

                ..Default::default()
            }))
        }),
    ) {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(err) => {
            eprintln!(
                "RustLTM could not start. Check your Wayland or X11 session and OpenGL support. {err}"
            );
            std::process::ExitCode::FAILURE
        }
    }
}

impl eframe::App for App {
    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] {
        [0.; 4]
    }
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.receive();
        self.render(ctx);
    }
}

impl App {
    fn render(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        if self.latest_sample {
            self.latest_sample = false;
            self.sample_at = Some(now);
        }
        let t = if self.reduced_motion {
            if self.light { 1. } else { 0. }
        } else {
            ctx.animate_bool_with_time("appearance".into(), self.light, 0.24)
        };
        let p = Palette::new(t);
        if ctx.style().animation_time != if self.reduced_motion { 0. } else { 0.16 } {
            ctx.style_mut(|style| {
                style.animation_time = if self.reduced_motion { 0. } else { 0.16 }
            });
        }
        ctx.input_mut(|i| {
            if self.quick.is_some() || self.prompt.is_some() || self.process_menu.is_some() {
                return;
            }
            if i.consume_key(egui::Modifiers::CTRL, egui::Key::P) {
                self.frozen = !self.frozen;
            }
            if i.consume_key(egui::Modifiers::CTRL, egui::Key::K) {
                self.quick = Some(String::new());
                self.search_index = 0;
            }
            if self.page == Page::Processes && i.consume_key(egui::Modifiers::CTRL, egui::Key::F) {
                self.focus_search = true;
            }
            let alt = egui::Modifiers::ALT;
            for (page, key) in Page::ALL.into_iter().zip([
                egui::Key::Num1,
                egui::Key::Num2,
                egui::Key::Num3,
                egui::Key::Num4,
                egui::Key::Num5,
                egui::Key::Num6,
                egui::Key::Num7,
                egui::Key::Num8,
            ]) {
                if i.consume_key(alt, key) {
                    self.page = page;
                }
            }
            if i.consume_key(egui::Modifiers::CTRL, egui::Key::Comma) {
                self.page = Page::Settings;
            }
            if i.consume_key(alt, egui::Key::Num9) {
                self.page = Page::Services;
            }
            if i.consume_key(alt, egui::Key::B) {
                self.collapsed = !self.collapsed;
            }
        });
        if self.page == Page::Processes
            && self.quick.is_none()
            && self.prompt.is_none()
            && self.process_menu.is_none()
            && !egui::Popup::is_any_open(ctx)
            && ctx.input(|i| i.key_pressed(egui::Key::Escape))
        {
            self.selection = None;
            self.preview = None;
        }
        if self.page != Page::Processes {
            self.preview = None;
        }
        let window = window::Window::read(ctx);
        if self.prompt.is_none() && self.quick.is_none() && self.process_menu.is_none() {
            window.input(ctx);
        }
        egui::CentralPanel::default()
            .frame(window.frame(p))
            .show(ctx, |outer| {
                let target = if self.collapsed || ctx.content_rect().width() < 830. {
                    92.
                } else {
                    256.
                };
                let width = design::spring(ctx, "rail", target, self.reduced_motion);
                let toggle = egui::SidePanel::left("navigation")
                    .resizable(false)
                    .exact_width(width)
                    .show_separator_line(false)
                    .frame(Frame::new().inner_margin(19))
                    .show_inside(outer, |ui| {
                        ui.set_clip_rect(ui.max_rect().expand(5.));
                        self.sidebar(ui, p)
                    })
                    .inner;
                let r = Resource::ALL.into_iter().find(|r| r.page() == self.page);
                if let Some(r) = r {
                    self.resource = r;
                }
                let title = egui::TopBottomPanel::top("title")
                    .show_separator_line(false)
                    .frame(Frame::new().inner_margin(egui::Margin::symmetric(
                        if ctx.content_rect().width() > 900. {
                            19
                        } else {
                            15
                        },
                        18,
                    )))
                    .show_inside(outer, |ui| {
                        ui.horizontal(|ui| {
                            ui.style_mut().interaction.selectable_labels = false;
                            let w = ui.available_width();
                            if w > 540. || self.page.title().len() < 15 {
                                ui.label(
                                    RichText::new(self.page.title())
                                        .font(bold(ui, if w > 650. { 30. } else { 23. }))
                                        .color(p.text),
                                );
                            } else {
                                ui.heading("System");
                            }
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                window.buttons(ui, p);
                                ui.separator();
                                if w > 470. || self.frozen {
                                    let button = ui.add_sized(
                                        [38., 40.],
                                        egui::Button::new("")
                                            .fill(if self.frozen { p.selected } else { p.surface })
                                            .corner_radius(12),
                                    );
                                    let c = button.rect.center();
                                    if self.frozen {
                                        ui.painter().add(egui::Shape::convex_polygon(
                                            vec![
                                                c + vec2(-5., -8.),
                                                c + vec2(8., 0.),
                                                c + vec2(-5., 8.),
                                            ],
                                            p.accent,
                                            Stroke::NONE,
                                        ));
                                    } else {
                                        for dx in [-3.5, 3.5] {
                                            ui.painter().rect_filled(
                                                egui::Rect::from_center_size(
                                                    c + vec2(dx, 0.),
                                                    vec2(3., 14.),
                                                ),
                                                1.,
                                                p.muted,
                                            );
                                        }
                                    }
                                    if button
                                        .on_hover_text(if self.frozen {
                                            "Return to live readings   Ctrl+P"
                                        } else {
                                            "Freeze readings   Ctrl+P"
                                        })
                                        .clicked()
                                    {
                                        self.frozen = !self.frozen;
                                    }
                                }
                                if w > 680. {
                                    let theme = ui.add_sized(
                                        [42., 42.],
                                        egui::Button::new("").fill(p.surface).corner_radius(13),
                                    );
                                    design::theme_icon(ui, theme.rect.center(), self.light, p.text);
                                    if theme.on_hover_text("Switch appearance").clicked() {
                                        self.light = !self.light;
                                        design::apply(ctx, self.light);
                                    }
                                }
                                let field = ui.add_sized(
                                    [
                                        if self.page == Page::Processes || w < 695. {
                                            42.
                                        } else {
                                            (ui.available_width() - 45.).clamp(42., 285.)
                                        },
                                        42.,
                                    ],
                                    egui::Button::new("")
                                        .fill(p.surface)
                                        .corner_radius(13)
                                        .stroke(Stroke::new(1_f32, p.border)),
                                );
                                design::lens(ui, field.rect.left_center() + vec2(21., 0.), p.muted);
                                if field.rect.width() > 118. {
                                    ui.painter().text(
                                        field.rect.left_center() + vec2(40., 0.),
                                        Align2::LEFT_CENTER,
                                        if field.rect.width() > 250. {
                                            "Search everything"
                                        } else {
                                            "Search"
                                        },
                                        FontId::proportional(16.),
                                        p.muted,
                                    );
                                    if field.rect.width() > 204. {
                                        ui.painter().text(
                                            field.rect.right_center() - vec2(13., 0.),
                                            Align2::RIGHT_CENTER,
                                            "Ctrl K",
                                            FontId::proportional(14.),
                                            p.muted,
                                        );
                                    }
                                }
                                let controls = egui::Rect::from_min_max(
                                    field.rect.min,
                                    egui::pos2(ui.max_rect().right(), field.rect.bottom()),
                                );
                                if field
                                    .on_hover_text("Search pages, processes and PIDs")
                                    .clicked()
                                {
                                    self.quick = Some(String::new());
                                    self.search_index = 0;
                                }
                                controls
                            })
                            .inner
                        })
                        .inner
                    });
                if self.quick.is_none() && self.prompt.is_none() && self.process_menu.is_none() {
                    window.title(ctx, title.response.rect.bottom(), title.inner, toggle);
                }
                let view = (self.page, self.resource);
                if self.last_view != Some(view) {
                    self.changed_at = if self.last_view.is_some() {
                        now
                    } else {
                        now - 1.
                    };
                    self.last_view = Some(view);
                }
                let t = if self.reduced_motion {
                    1.
                } else {
                    ((now - self.changed_at) / 0.19).clamp(0., 1.) as f32
                };
                if t < 1. {
                    ctx.request_repaint();
                }
                let eased = design::ease(t);
                egui::CentralPanel::default()
                    .frame(
                        Frame::new().inner_margin(if ctx.content_rect().width() < 850. {
                            14
                        } else {
                            19
                        }),
                    )
                    .show_inside(outer, |ui| {
                        ui.set_opacity(0.4 + 0.6 * eased);
                        ui.add_space(14. * (1. - eased));
                        if self.frozen {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("Readings frozen").color(p.accent));
                                if ui.button("Go live").clicked() {
                                    self.frozen = false;
                                }
                            });
                        }
                        if self.initial_error {
                            ui.colored_label(
                                p.accent,
                                "Monitoring failed to start. Reopen RustLTM to retry.",
                            );
                        }
                        if self.page == Page::Processes {
                            self.processes(ui, p);
                            return;
                        }
                        egui::ScrollArea::vertical()
                            .id_salt(view.0.title())
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                self.content(ui, p);
                            });
                    });
            });
        if self.process_menu.is_some() && (self.page != Page::Processes || self.quick.is_some()) {
            self.dismiss_menu();
        }
        self.find(ctx, p);
        self.action_dialog(ctx, p);
    }
}
#[test]
fn render_all_layouts() {
    let ctx = egui::Context::default();
    let mut app = App {
        reduced_motion: true,
        ..Default::default()
    };
    for light in [false, true] {
        app.light = light;
        design::apply(&ctx, light);
        for page in Page::ALL {
            app.page = page;
            for size in [egui::vec2(680., 480.), egui::vec2(1200., 800.)] {
                for collapsed in [false, true] {
                    app.collapsed = collapsed;
                    let input = egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                        ..Default::default()
                    };
                    let output = ctx.run(input, |ctx| app.render(ctx));
                    assert!(!output.shapes.is_empty());
                }
            }
        }
    }
}

impl App {
    fn sidebar(&mut self, ui: &mut Ui, p: Palette) -> egui::Rect {
        let wide = ui.available_width() > 182.;
        let w = ui.available_width();
        let (head, _) = ui.allocate_exact_size(vec2(w, 58.), egui::Sense::hover());
        let button = if wide {
            egui::Rect::from_center_size(head.right_center() - vec2(19., 0.), vec2(38., 42.))
        } else {
            head
        };
        let toggle = ui.interact(button, ui.id().with("sidebar-toggle"), egui::Sense::click());
        if toggle.hovered() || toggle.has_focus() {
            ui.painter().rect_filled(button, 10., p.rail);
        }
        let c = head.left_center() + vec2(27., 0.);
        self.icons.draw(ui, c, "ltm-gui", 38.);
        if wide {
            ui.painter().text(
                c + vec2(29., 0.),
                Align2::LEFT_CENTER,
                "RustLTM",
                bold(ui, 21.),
                p.text,
            );
            let right = head.right_center() - vec2(19., 0.);
            ui.painter().rect_stroke(
                egui::Rect::from_center_size(right, vec2(20., 16.)),
                4.,
                Stroke::new(1.5_f32, p.muted),
                egui::StrokeKind::Inside,
            );
            ui.painter().line_segment(
                [right - vec2(3., 7.), right + vec2(-3., 7.)],
                Stroke::new(1.4_f32, p.muted),
            );
        }
        if toggle.on_hover_text("Toggle sidebar    Alt+B").clicked() {
            self.collapsed = !self.collapsed;
        }
        ui.add_space(5.);
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.;
            let h = if ui.ctx().content_rect().height() > 720. {
                44.
            } else {
                38.
            };
            let layers = [0, 1, 2, 3].map(|_| ui.painter().add(egui::Shape::Noop));
            let mut start = 0.;
            let marker = ui.painter().add(egui::Shape::Noop);
            for (index, page) in Page::ALL.into_iter().enumerate() {
                if index == 3 || index == 8 {
                    ui.add_space(15.);
                    if wide {
                        ui.horizontal(|ui| {
                            ui.add_space(13.);
                            ui.label(
                                RichText::new(if index == 3 { "Resources" } else { "System" })
                                    .font(bold(ui, 14.))
                                    .color(p.muted),
                            );
                        });
                        ui.add_space(9.);
                    } else {
                        ui.add_space(6.);
                    }
                }
                if page == Page::Settings {
                    ui.add_space((ui.available_height() - h - 10.).max(10.));
                }
                let (r, res) = ui.allocate_exact_size(vec2(w, h), egui::Sense::click());
                if matches!(index, 0 | 3 | 8 | 10) {
                    start = r.top();
                }
                if let Some(group) = match index {
                    2 => Some(0),
                    7 => Some(1),
                    9 => Some(2),
                    10 => Some(3),
                    _ => None,
                } {
                    let band = egui::Rect::from_min_max(
                        egui::pos2(r.left() - 5., start - 5.),
                        r.right_bottom() + vec2(5., 5.),
                    );
                    ui.painter()
                        .set(layers[group], egui::Shape::rect_filled(band, 14., p.rail));
                }
                let active =
                    page == self.page || page == Page::System && self.page == Page::Security;
                let c = r.left_center() + vec2(26., 0.);
                let hover = ui.ctx().animate_bool_with_time(
                    res.id.with("nav"),
                    res.hovered() || res.has_focus(),
                    if self.reduced_motion { 0. } else { 0.13 },
                );
                if active {
                    let y = design::spring(
                        ui.ctx(),
                        "selection",
                        r.center().y - ui.min_rect().top(),
                        self.reduced_motion,
                    ) + ui.min_rect().top();
                    ui.painter().set(
                        marker,
                        egui::Shape::rect_filled(
                            r.translate(vec2(0., y - r.center().y)),
                            11.,
                            p.selected,
                        ),
                    );
                } else {
                    ui.painter()
                        .rect_filled(r, 11., p.muted.gamma_multiply(hover * 0.10));
                }
                if res.has_focus() {
                    ui.painter().rect_stroke(
                        r,
                        11.,
                        Stroke::new(1.4_f32, p.accent),
                        egui::StrokeKind::Inside,
                    );
                }
                let color = if active { p.accent } else { p.text };
                design::icon(ui, c, page, if active { p.accent } else { p.muted });
                if wide {
                    ui.painter().text(
                        c + vec2(23., 0.),
                        Align2::LEFT_CENTER,
                        page.title(),
                        if active {
                            bold(ui, 17.)
                        } else {
                            FontId::proportional(17.)
                        },
                        color,
                    );
                }
                if res.on_hover_text(page.title()).clicked() {
                    self.page = page;
                }
            }
        });
        button
    }
    fn find(&mut self, ctx: &egui::Context, p: Palette) {
        let Some(q) = &mut self.quick else { return };
        let mut target = None;
        let response = egui::Modal::new("quick".into())
            .frame(p.card().inner_margin(12))
            .show(ctx, |ui| {
                design::reveal(ui, self.reduced_motion);
                ui.set_width((ctx.content_rect().width() - 56.).min(550.));
                if design::search(ui, q, "Find a page, process or PID", true, p) {
                    self.search_index = 0;
                }
                let query = q.trim().to_lowercase();
                let mut results: Vec<_> = Page::ALL
                    .into_iter()
                    .chain([Page::Security])
                    .filter(|page| page.title().to_lowercase().contains(&query))
                    .map(|page| (page, None, page.title().to_string()))
                    .collect();
                if !query.is_empty()
                    && let Some(rows) = &self.snapshot.processes
                {
                    results.extend(
                        rows.iter()
                            .filter(|r| {
                                r.name.to_lowercase().contains(&query)
                                    || r.pid.to_string().contains(&query)
                            })
                            .take(20)
                            .map(|r| {
                                (
                                    Page::Processes,
                                    Some((r.pid, r.start)),
                                    format!("{}     PID {}", r.name, r.pid),
                                )
                            }),
                    );
                }
                if results.is_empty() {
                    ui.label("No results. Try a different name or PID.");
                    return;
                }
                let prev = self.search_index;
                if ui.input(|i| i.key_pressed(egui::Key::ArrowDown)) {
                    self.search_index += 1;
                }
                if ui.input(|i| i.key_pressed(egui::Key::ArrowUp)) {
                    self.search_index = self.search_index.saturating_sub(1);
                }
                self.search_index = self.search_index.min(results.len() - 1);
                egui::ScrollArea::vertical()
                    .max_height((ctx.content_rect().height() - 165.).clamp(90., 390.))
                    .show(ui, |ui| {
                        for (i, (page, identity, label)) in results.into_iter().enumerate() {
                            let active = self.search_index == i;
                            let (rect, res) = ui.allocate_exact_size(
                                vec2(ui.available_width(), 41.),
                                egui::Sense::click(),
                            );
                            if active || res.hovered() {
                                ui.painter().rect_filled(
                                    rect,
                                    9.,
                                    if active { p.selected } else { p.base },
                                );
                            }
                            design::icon(
                                ui,
                                rect.left_center() + vec2(22., 0.),
                                page,
                                if active { p.accent } else { p.muted },
                            );
                            ui.painter_at(rect).text(
                                rect.left_center() + vec2(45., 0.),
                                Align2::LEFT_CENTER,
                                label,
                                FontId::proportional(17.),
                                p.text,
                            );
                            if active && prev != self.search_index {
                                res.scroll_to_me(None);
                            }
                            if res.clicked()
                                || active && ui.input(|i| i.key_pressed(egui::Key::Enter))
                            {
                                target = Some((page, identity));
                            }
                        }
                    });
            });
        if let Some((page, id)) = target {
            self.page = page;
            if let Some((pid, _)) = id {
                self.preview = None;
                self.status_filter = Default::default();
                self.grouped = false;
                self.query = pid.to_string();
                self.selection = id;
                self.filter();
            }
            self.quick = None;
        } else if response.should_close() {
            self.quick = None;
        }
    }
}
