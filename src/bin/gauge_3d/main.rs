mod camera;
mod math_modal;
mod tab1_prism;
mod tab2_circle;
mod tab3_spinor;
mod tab4_beam;
mod tab_bundle;

use camera::Camera3D;
use eframe::egui;
use tab1_prism::PrismTab;
use tab2_circle::CircleTab;
use tab3_spinor::SpinorTab;
use tab4_beam::BeamTab;
use tab_bundle::BundleTab;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1240.0, 760.0])
            .with_title("Gauge Lab 3D — From Basic Symmetries to Fiber Bundles & Spinors"),
        ..Default::default()
    };
    eframe::run_native(
        "Gauge Lab 3D",
        options,
        Box::new(|_cc| Ok(Box::new(App3D::default()))),
    )
}

#[derive(PartialEq, Eq, Clone, Copy)]
pub enum ActiveTab {
    Tab1Prism,
    Tab2Circle,
    TabBundle,
    Tab3Spinor,
    Tab4Beam,
}

struct App3D {
    tab: ActiveTab,
    cam: Camera3D,
    math_open: bool,
    guide: math_modal::MathGuideBook,
    t1: PrismTab,
    t2: CircleTab,
    tb: BundleTab,
    t3: SpinorTab,
    t4: BeamTab,
}

impl Default for App3D {
    fn default() -> Self {
        Self {
            tab: ActiveTab::Tab1Prism,
            cam: Camera3D::default(),
            math_open: false,
            guide: math_modal::MathGuideBook::load(),
            t1: PrismTab::default(),
            t2: CircleTab::default(),
            tb: BundleTab::default(),
            t3: SpinorTab::default(),
            t4: BeamTab::default(),
        }
    }
}

impl eframe::App for App3D {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if ctx.input(|i| i.key_pressed(egui::Key::E)) {
            self.math_open = !self.math_open;
        }
        if self.math_open && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.math_open = false;
        }

        egui::TopBottomPanel::top("global_tabs").show(ctx, |ui| {
            ui.add_space(5.0);
            ui.horizontal_wrapped(|ui| {
                ui.heading("Gauge Lab 3D");
                ui.separator();
                ui.selectable_value(&mut self.tab, ActiveTab::Tab1Prism, "1. Symmetries (D₃)");
                ui.selectable_value(&mut self.tab, ActiveTab::Tab2Circle, "2. Curvature Loop (U(1))");
                ui.selectable_value(&mut self.tab, ActiveTab::TabBundle, "3. 3D Fiber Bundle Cylinder");
                ui.selectable_value(&mut self.tab, ActiveTab::Tab3Spinor, "4. Spinors & Dirac Belt (SU(2))");
                ui.selectable_value(&mut self.tab, ActiveTab::Tab4Beam, "5. 2D Wave-Beam Deflection");
                ui.separator();
                if ui.toggle_value(&mut self.math_open, "📖 Math Explanation [E]").clicked() {}
            });
            ui.add_space(4.0);
        });

        match self.tab {
            ActiveTab::Tab1Prism => self.t1.update(ctx, &mut self.cam),
            ActiveTab::Tab2Circle => self.t2.update(ctx, &mut self.cam),
            ActiveTab::TabBundle => self.tb.update(ctx, &mut self.cam),
            ActiveTab::Tab3Spinor => self.t3.update(ctx, &mut self.cam),
            ActiveTab::Tab4Beam => self.t4.update(ctx),
        }

        math_modal::render_math_window(ctx, &self.guide, self.tab, &mut self.math_open);
    }
}
