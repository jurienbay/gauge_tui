mod lattice;
mod lesson;
mod math;
mod ui;

use crossterm::{
    event::{self, Event, KeyCode, KeyEventKind},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use lattice::{Element, Lattice1D};
use lesson::{load_lessons, LessonPack};
use ratatui::{backend::CrosstermBackend, Terminal};
use std::io;
use ui::{render, UiState};

struct App {
    pack: LessonPack,
    step_idx: usize,
    lattice: Lattice1D,
    cursor: usize,
    feedback: String,
}

impl App {
    fn new(pack: LessonPack) -> Self {
        let first = &pack.steps[0];
        let lattice = Lattice1D::new(first.initial_sites.clone(), first.initial_links.clone());
        Self {
            pack,
            step_idx: 0,
            lattice,
            cursor: 0,
            feedback: "Read the guide on the left, then use ←/→ and ↑/↓ to experiment.".into(),
        }
    }

    fn load_step(&mut self, idx: usize) {
        self.step_idx = idx;
        let step = &self.pack.steps[idx];
        self.lattice = Lattice1D::new(step.initial_sites.clone(), step.initial_links.clone());
        self.cursor = 0;
        self.feedback = format!("Loaded: {}", step.title);
    }

    fn selected(&self) -> Element {
        if self.cursor % 2 == 0 {
            Element::Site(self.cursor / 2)
        } else {
            Element::Link(self.cursor / 2)
        }
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let pack = load_lessons("lessons/01_u1_ring.yml")?;
    let mut app = App::new(pack);

    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let mut terminal = Terminal::new(CrosstermBackend::new(stdout))?;

    let step_delta = 0.25;

    loop {
        terminal.draw(|f| {
            let state = UiState {
                pack_title: &app.pack.title,
                step_index: app.step_idx,
                total_steps: app.pack.steps.len(),
                step: &app.pack.steps[app.step_idx],
                lattice: &app.lattice,
                cursor: app.cursor,
                feedback: &app.feedback,
            };
            render(f, &state);
        })?;

        if let Event::Key(key) = event::read()? {
            if key.kind != KeyEventKind::Press {
                continue;
            }
            let total_items = app.lattice.len() * 2;
            match key.code {
                KeyCode::Char('q') | KeyCode::Esc => break,
                KeyCode::Right | KeyCode::Char('l') => app.cursor = (app.cursor + 1) % total_items,
                KeyCode::Left | KeyCode::Char('h') => {
                    app.cursor = (app.cursor + total_items - 1) % total_items
                }
                KeyCode::Up | KeyCode::Char('k') => {
                    let target = app.selected();
                    app.lattice.adjust(target, step_delta);
                    app.feedback = "Adjusted selected value. Watch how the tension bars respond.".into();
                }
                KeyCode::Down | KeyCode::Char('j') => {
                    let target = app.selected();
                    app.lattice.adjust(target, -step_delta);
                    app.feedback = "Adjusted selected value. Watch how the tension bars respond.".into();
                }
                KeyCode::Char('g') => {
                    let site = app.cursor / 2;
                    app.lattice.local_gauge_twist(site, 0.5);
                    app.feedback = format!(
                        "Gauge-twisted Site {site}: Red Naive bar moved, Green True Tension & Flux stayed locked!"
                    );
                }
                KeyCode::Char('f') => {
                    app.lattice.axial_gauge_fix();
                    app.feedback =
                        "Gauge-fixed A0..A4 to 0! Notice how all net flux piled onto the last link A5.".into();
                }
                KeyCode::Char('n') => {
                    if app.step_idx + 1 < app.pack.steps.len() {
                        app.load_step(app.step_idx + 1);
                    }
                }
                KeyCode::Char('p') => {
                    if app.step_idx > 0 {
                        app.load_step(app.step_idx - 1);
                    }
                }
                KeyCode::Char('r') => app.load_step(app.step_idx),
                _ => {}
            }
        }
    }

    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;
    Ok(())
}
