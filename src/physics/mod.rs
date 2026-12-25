pub mod d3;
pub mod grid2d;
pub mod su2;
pub mod u1;

use crate::{lesson::GoalCondition, scene::Scene};

#[derive(Debug, Clone, Copy)]
pub enum AnimState {
    Transport { from_site: usize, progress: f64 },
    Gauge { site: usize, progress: f64 },
    FixSweep { link_idx: usize, progress: f64 },
}

pub trait PhysicsModel {
    fn site_count(&self) -> usize;
    fn selectable_count(&self) -> usize {
        self.site_count() * 2
    }
    fn site_for_cursor(&self, cursor: usize) -> usize {
        cursor / 2
    }

    fn adjust(&mut self, cursor: usize, dir: i8) -> String;
    fn secondary(&mut self, _cursor: usize) -> Option<String> {
        None
    }
    fn step_gauge(&mut self, site: usize, delta_frac: f64);
    fn fix_link(&mut self, link_idx: usize);
    fn fix_sweep_len(&self) -> usize {
        self.site_count().saturating_sub(1)
    }
    fn on_key(&mut self, _ch: char) -> Option<String> {
        None
    }
    fn tick(&mut self, _dt: f64) {}

    fn check_goal(&self, goal: &GoalCondition) -> bool;
    fn build_scene(&self, cursor: usize, anim: Option<AnimState>) -> Scene;
}
