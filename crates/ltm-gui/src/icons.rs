use eframe::egui::{self, Color32, Pos2, Rect, Ui, vec2};
use std::collections::HashMap;

/// System artwork is optional. Only fixed desktop icon names are read at startup.
#[derive(Default)]
pub struct Apps(HashMap<String, egui::TextureHandle>);
impl Apps {
    pub fn load(ctx: &egui::Context) -> Self {
        let mut icons = HashMap::new();
        if let Some(icon) = window_icon() {
            let pixels = egui::ColorImage::from_rgba_unmultiplied(
                [icon.width as usize, icon.height as usize],
                &icon.rgba,
            );
            icons.insert(
                "ltm-gui".into(),
                ctx.load_texture("RustLTM", pixels, Default::default()),
            );
        }
        for name in [
            "firefox",
            "brave-browser",
            "code",
            "utilities-terminal",
            "preferences-system",
            "system-file-manager",
            "gnome-system-monitor",
            "preferences-desktop",
            "google-chrome",
            "thunderbird",
            "discord",
            "spotify",
            "org.gnome.Nautilus",
            "vlc",
            "bash",
        ] {
            for theme in ["hicolor", "Yaru", "Adwaita"] {
                let path = format!("/usr/share/icons/{theme}/48x48/apps/{name}.png");
                let Ok(img) = image::open(path) else { continue };
                let img = img.into_rgba8();
                let pixels = egui::ColorImage::from_rgba_unmultiplied(
                    [img.width() as usize, img.height() as usize],
                    img.as_raw(),
                );
                icons.insert(
                    name.into(),
                    ctx.load_texture(name, pixels, Default::default()),
                );
                break;
            }
        }
        Self(icons)
    }
    pub fn draw(&self, ui: &Ui, center: Pos2, name: &str, size: f32) {
        if name == "ltm-gui" && !self.0.contains_key(name) {
            crate::design::logo(ui, center, size);
            return;
        }
        let key = match name {
            "gnome-shell" | "Xwayland" | "Xorg" => "preferences-desktop",
            "systemd" | "systemd-journal" => "preferences-system",
            "brave" => "brave-browser",
            "chrome" => "google-chrome",
            "nautilus" => "system-file-manager",
            "zsh" | "gnome-terminal-" | "ptyxis" => "utilities-terminal",
            _ => name,
        };
        let rect = Rect::from_center_size(center, vec2(size, size));
        if let Some(tex) = self.0.get(key) {
            ui.painter().image(
                tex.id(),
                rect,
                Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.)),
                Color32::WHITE,
            );
        } else {
            let colors = [
                (63, 124, 194),
                (78, 143, 139),
                (133, 111, 186),
                (100, 122, 150),
                (182, 116, 82),
            ];
            let (r, g, b) = colors[name.bytes().map(usize::from).sum::<usize>() % colors.len()];
            ui.painter()
                .rect_filled(rect, (size * 0.26) as u8, Color32::from_rgb(r, g, b));
            ui.painter().text(
                center,
                egui::Align2::CENTER_CENTER,
                name.chars().next().unwrap_or('?').to_ascii_uppercase(),
                crate::design::bold(ui, size * 0.59),
                Color32::WHITE,
            );
        }
    }
}

pub fn window_icon() -> Option<egui::IconData> {
    let rgba = image::load_from_memory(include_bytes!("../../../assets/rustltm.png"))
        .ok()?
        .into_rgba8();
    Some(egui::IconData {
        width: rgba.width(),
        height: rgba.height(),
        rgba: rgba.into_raw(),
    })
}

#[test]
fn embedded_icon_has_transparent_corners() {
    let image = window_icon().unwrap();
    assert_eq!((image.width, image.height), (256, 256));
    assert_eq!(image.rgba[3], 0);
}
