mod lesson;
mod physics;
mod scene;
mod ui;

use crossterm::{
    event::{self, Event, KeyCode, KeyEventKind},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use lesson::{load_all_packs, LessonPack};
use physics::{AnimState, PhysicsModel};
use ratatui::{backend::CrosstermBackend, Terminal};
use std::collections::HashSet;
use std::io;
use std::time::Duration;
use ui::{render, UiView};

struct App {
    packs: Vec<LessonPack>,
    pack_idx: usize,
    step_idx: usize,
    model: Box<dyn PhysicsModel>,
    cursor: usize,
    feedback: String,
    menu_open: bool,
    menu_cursor: usize,
    math_open: bool,
    completed_ids: HashSet<String>,
    anim: Option<AnimState>,
}

impl App {
    fn new(packs: Vec<LessonPack>) -> Self {
        let model = packs[0].build_model(0);
        let mut app = Self {
            packs,
            pack_idx: 0,
            step_idx: 0,
            model,
            cursor: 0,
            feedback: "Press [e] Math Proof, [t] Transport, [g] Gauge Transform, [f] Gauge-Fix, or [m] Lessons.".into(),
            menu_open: false,
            menu_cursor: 0,
            math_open: false,
            completed_ids: HashSet::new(),
            anim: None,
        };
        app.record_completion();
        app
    }

    fn current_step(&self) -> &lesson::LessonStep {
        &self.packs[self.pack_idx].steps[self.step_idx]
    }

    fn record_completion(&mut self) {
        let step = self.current_step();
        if self.model.check_goal(&step.goal) {
            self.completed_ids.insert(step.id.clone());
        }
    }

    fn flush_anim(&mut self) {
        if let Some(active) = self.anim.take() {
            match active {
                AnimState::Gauge { site, progress } => {
                    let rem = (1.0 - progress).max(0.0);
                    if rem > 0.0 {
                        self.model.step_gauge(site, rem);
                    }
                }
                AnimState::FixSweep { link_idx, .. } => {
                    for i in link_idx..self.model.fix_sweep_len() {
                        self.model.fix_link(i);
                    }
                }
                AnimState::Transport { .. } => {}
            }
            self.record_completion();
        }
    }

    fn load_location(&mut self, pack_idx: usize, step_idx: usize) {
        self.pack_idx = pack_idx;
        self.step_idx = step_idx;
        self.model = self.packs[pack_idx].build_model(step_idx);
        self.cursor = 0;
        self.anim = None;
        self.math_open = false;
        self.feedback = format!("Loaded: {}", self.current_step().title);
        self.record_completion();
    }

    fn all_locations(&self) -> Vec<(usize, usize)> {
        self.packs
            .iter()
            .enumerate()
            .flat_map(|(p, pack)| (0..pack.steps.len()).map(move |s| (p, s)))
            .collect()
    }

    fn step_relative(&mut self, delta: isize) {
        let locs = self.all_locations();
        if let Some(pos) = locs
            .iter()
            .position(|&(p, s)| p == self.pack_idx && s == self.step_idx)
        {
            let next = pos as isize + delta;
            if next >= 0 && (next as usize) < locs.len() {
                let (np, ns) = locs[next as usize];
                self.load_location(np, ns);
            }
        }
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dir = if std::path::Path::new("lessons").is_dir() {
        "lessons"
    } else {
        "/usr/share/gauge_tui/lessons"
    };
    let mut app = App::new(load_all_packs(dir)?);

    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let mut terminal = Terminal::new(CrosstermBackend::new(stdout))?;

    loop {
        let step = app.current_step();
        let goal_met = app.model.check_goal(&step.goal);
        let scene = app.model.build_scene(app.cursor, app.anim);

        terminal.draw(|f| {
            let view = UiView {
                packs: &app.packs,
                pack_idx: app.pack_idx,
                step_idx: app.step_idx,
                step,
                goal_met,
                scene: &scene,
                feedback: &app.feedback,
                menu_open: app.menu_open,
                menu_cursor: app.menu_cursor,
                math_open: app.math_open,
                completed_ids: &app.completed_ids,
            };
            render(f, &view);
        })?;

        app.model.tick(0.05);

        if let Some(current) = app.anim {
            match current {
                AnimState::Transport {
                    from_site,
                    progress,
                } => {
                    let next_p = progress + 0.022;
                    app.anim = if next_p >= 1.0 {
                        None
                    } else {
                        Some(AnimState::Transport {
                            from_site,
                            progress: next_p,
                        })
                    };
                }
                AnimState::Gauge { site, progress } => {
                    let delta = 0.04_f64.min((1.0 - progress).max(0.0));
                    app.model.step_gauge(site, delta);
                    let next_p = progress + delta;
                    app.record_completion();
                    app.anim = if next_p >= 1.0 {
                        None
                    } else {
                        Some(AnimState::Gauge {
                            site,
                            progress: next_p,
                        })
                    };
                }
                AnimState::FixSweep { link_idx, progress } => {
                    let next_p = progress + 0.08;
                    if next_p >= 1.0 {
                        app.model.fix_link(link_idx);
                        app.record_completion();
                        if link_idx + 1 < app.model.fix_sweep_len() {
                            app.anim = Some(AnimState::FixSweep {
                                link_idx: link_idx + 1,
                                progress: 0.0,
                            });
                        } else {
                            app.anim = None;
                            app.feedback = "Gauge-fixing sweep complete!".into();
                        }
                    } else {
                        app.anim = Some(AnimState::FixSweep {
                            link_idx,
                            progress: next_p,
                        });
                    }
                }
            }
        }

        if !event::poll(Duration::from_millis(33))? {
            continue;
        }

        if let Event::Key(key) = event::read()? {
            if key.kind != KeyEventKind::Press {
                continue;
            }

            if app.menu_open {
                let locs = app.all_locations();
                match key.code {
                    KeyCode::Esc | KeyCode::Char('m') | KeyCode::Char('q') => app.menu_open = false,
                    KeyCode::Down | KeyCode::Char('j') => {
                        app.menu_cursor = (app.menu_cursor + 1) % locs.len()
                    }
                    KeyCode::Up | KeyCode::Char('k') => {
                        app.menu_cursor = (app.menu_cursor + locs.len() - 1) % locs.len()
                    }
                    KeyCode::Enter => {
                        let (p, s) = locs[app.menu_cursor];
                        app.menu_open = false;
                        app.load_location(p, s);
                    }
                    _ => {}
                }
                continue;
            }

            if app.math_open {
                match key.code {
                    KeyCode::Esc | KeyCode::Char('e') | KeyCode::Char('q') => app.math_open = false,
                    _ => {}
                }
                continue;
            }

            let total = app.model.selectable_count();
            match key.code {
                KeyCode::Char('q') | KeyCode::Esc => break,
                KeyCode::Char('e') => app.math_open = true,
                KeyCode::Char('m') => {
                    app.menu_cursor = app
                        .all_locations()
                        .iter()
                        .position(|&(p, s)| p == app.pack_idx && s == app.step_idx)
                        .unwrap_or(0);
                    app.menu_open = true;
                }
                KeyCode::Right | KeyCode::Char('l') => app.cursor = (app.cursor + 1) % total,
                KeyCode::Left | KeyCode::Char('h') => app.cursor = (app.cursor + total - 1) % total,
                KeyCode::Up | KeyCode::Char('k') => {
                    app.flush_anim();
                    app.feedback = app.model.adjust(app.cursor, 1);
                    app.record_completion();
                }
                KeyCode::Down | KeyCode::Char('j') => {
                    app.flush_anim();
                    app.feedback = app.model.adjust(app.cursor, -1);
                    app.record_completion();
                }
                KeyCode::Char('x') => {
                    app.flush_anim();
                    if let Some(msg) = app.model.secondary(app.cursor) {
                        app.feedback = msg;
                        app.record_completion();
                    }
                }
                KeyCode::Char('g') => {
                    app.flush_anim();
                    let site = app.model.site_for_cursor(app.cursor);
                    app.anim = Some(AnimState::Gauge {
                        site,
                        progress: 0.0,
                    });
                }
                KeyCode::Char('f') => {
                    app.flush_anim();
                    if app.model.fix_sweep_len() > 0 {
                        app.anim = Some(AnimState::FixSweep {
                            link_idx: 0,
                            progress: 0.0,
                        });
                    }
                }
                KeyCode::Char('t') => {
                    app.flush_anim();
                    let from_site = app.model.site_for_cursor(app.cursor);
                    app.anim = Some(AnimState::Transport {
                        from_site,
                        progress: 0.0,
                    });
                }
                KeyCode::Char('n') => app.step_relative(1),
                KeyCode::Char('p') => app.step_relative(-1),
                KeyCode::Char('r') => app.load_location(app.pack_idx, app.step_idx),
                KeyCode::Char(c) => {
                    app.flush_anim();
                    if let Some(msg) = app.model.on_key(c) {
                        app.feedback = msg;
                        app.record_completion();
                    }
                }
                _ => {}
            }
        }
    }

    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;
    Ok(())
}
