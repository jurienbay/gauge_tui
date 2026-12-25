mod camera;
mod tab1_prism;
mod tab2_circle;
mod tab3_spinor;
mod tab4_beam;

use camera::Camera3D;
use eframe::egui;
use tab1_prism::PrismTab;
use tab2_circle::CircleTab;
use tab3_spinor::SpinorTab;
use tab4_beam::BeamTab;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1200.0, 760.0])
            .with_title("Gauge Lab 3D — From Basic Symmetries to Spinors & Forces"),
        ..Default::default()
    };
    eframe::run_native(
        "Gauge Lab 3D",
        options,
        Box::new(|_cc| Ok(Box::new(App3D::default()))),
    )
}

#[derive(PartialEq, Eq)]
enum ActiveTab {
    Tab1Prism,
    Tab2Circle,
    Tab3Spinor,
    Tab4Beam,
}

struct App3D {
    tab: ActiveTab,
    cam: Camera3D,
    t1: PrismTab,
    t2: CircleTab,
    t3: SpinorTab,
    t4: BeamTab,
}

impl Default for App3D {
    fn default() -> Self {
        Self {
            tab: ActiveTab::Tab1Prism,
            cam: Camera3D::default(),
            t1: PrismTab::default(),
            t2: CircleTab::default(),
            t3: SpinorTab::default(),
            t4: BeamTab::default(),
        }
    }
}

impl eframe::App for App3D {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::TopBottomPanel::top("global_tabs").show(ctx, |ui| {
            ui.add_space(5.0);
            ui.horizontal(|ui| {
                ui.heading("Gauge Lab 3D");
                ui.separator();
                ui.selectable_value(&mut self.tab, ActiveTab::Tab1Prism, "1. Basics: 3D Symmetries & Order (D₃)");
                ui.selectable_value(&mut self.tab, ActiveTab::Tab2Circle, "2. Continuous Circle & Connections (U(1))");
                ui.selectable_value(&mut self.tab, ActiveTab::Tab3Spinor, "3. Spinors & Dirac Belt (SU(2) → SO(3))");
                ui.selectable_value(&mut self.tab, ActiveTab::Tab4Beam, "4. 2D Wave-Beam Deflection (Lorentz Force)");
            });
            ui.add_space(4.0);
        });

        match self.tab {
            ActiveTab::Tab1Prism => self.t1.update(ctx, &mut self.cam),
            ActiveTab::Tab2Circle => self.t2.update(ctx, &mut self.cam),
            ActiveTab::Tab3Spinor => self.t3.update(ctx, &mut self.cam),
            ActiveTab::Tab4Beam => self.t4.update(ctx),
        }
    }
}
