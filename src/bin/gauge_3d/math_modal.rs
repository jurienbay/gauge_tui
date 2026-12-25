use crate::ActiveTab;
use eframe::egui::{self, Color32, RichText};
use serde::Deserialize;
use std::collections::HashMap;
use std::fs;
use std::path::Path;

#[derive(Deserialize, Clone, Default)]
pub struct MathGuideBook {
    #[serde(default)]
    pub tabs: HashMap<String, TabMathDoc>,
}

#[derive(Deserialize, Clone, Default)]
pub struct TabMathDoc {
    pub title: String,
    #[serde(default)]
    pub sections: Vec<MathSection>,
}

#[derive(Deserialize, Clone)]
pub struct MathSection {
    pub heading: String,
    pub body: String,
}

impl MathGuideBook {
    pub fn load() -> Self {
        let candidates = [
            "docs/3d_explanations.yml",
            "/usr/share/gauge_tui/3d_explanations.yml",
        ];
        for path in candidates {
            if Path::new(path).is_file() {
                if let Ok(raw) = fs::read_to_string(path) {
                    if let Ok(book) = serde_yaml::from_str::<MathGuideBook>(&raw) {
                        return book;
                    }
                }
            }
        }
        Self::default()
    }
}

pub fn render_math_window(
    ctx: &egui::Context,
    book: &MathGuideBook,
    tab: ActiveTab,
    open: &mut bool,
) {
    if !*open {
        return;
    }

    let key = match tab {
        ActiveTab::Tab1Prism => "prism",
        ActiveTab::Tab2Circle => "circle",
        ActiveTab::TabBundle => "bundle",
        ActiveTab::Tab3Spinor => "spinor",
        ActiveTab::Tab4Beam => "beam",
    };

    let fallback = TabMathDoc {
        title: "Mathematical Explanation".into(),
        sections: vec![MathSection {
            heading: "Missing YAML Resource".into(),
            body: "Could not find lessons/3d_guide/explanations.yml (or /usr/share/gauge_tui/lessons/3d_guide/explanations.yml).".into(),
        }],
    };
    let doc = book.tabs.get(key).unwrap_or(&fallback);

    egui::Window::new(format!("📖 {}", doc.title))
        .open(open)
        .resizable(true)
        .default_width(740.0)
        .default_height(560.0)
        .show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                for sec in &doc.sections {
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(&sec.heading)
                            .strong()
                            .size(16.0)
                            .color(Color32::LIGHT_BLUE),
                    );
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(sec.body.trim_end())
                            .size(14.0)
                            .color(Color32::WHITE),
                    );
                    ui.add_space(8.0);
                    ui.separator();
                }
                ui.add_space(4.0);
                ui.colored_label(
                    Color32::GRAY,
                    "Press [E] or [Esc] anytime to toggle this window.",
                );
            });
        });
}
