mod lesson;
mod math;
mod models;
mod ui;

use crossterm::{
    event::{self, Event, KeyCode, KeyEventKind},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use lesson::{load_all_packs, LessonPack};
use models::{GaugeModel, TransportAnim};
use ratatui::{backend::CrosstermBackend, Terminal};
use std::collections::HashSet;
use std::io;
use std::time::Duration;
use ui::{render, UiState};

struct App {
    packs: Vec<LessonPack>,
    pack_idx: usize,
    step_idx: usize,
    model: Box<dyn GaugeModel>,
    cursor: usize,
    feedback: String,
    menu_open: bool,
    menu_cursor: usize,
    completed_ids: HashSet<String>,
    transport: Option<TransportAnim>,
    math_open: bool,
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
            feedback: "Read the guide on the left, or press [m] to browse all lessons.".into(),
            menu_open: false,
            menu_cursor: 0,
            completed_ids: HashSet::new(),
            transport: None,
            math_open: false,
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

    fn load_location(&mut self, pack_idx: usize, step_idx: usize) {
        self.pack_idx = pack_idx;
        self.step_idx = step_idx;
        self.model = self.packs[pack_idx].build_model(step_idx);
        self.cursor = 0;
        self.transport = None;
        self.feedback = format!(
            "Loaded [{}]: {}",
            self.packs[pack_idx].title,
            self.current_step().title
        );
        self.record_completion();
    }

    fn all_locations(&self) -> Vec<(usize, usize)> {
        self.packs
            .iter()
            .enumerate()
            .flat_map(|(p, pack)| (0..pack.steps.len()).map(move |s| (p, s)))
            .collect()
    }

    fn open_menu(&mut self) {
        self.menu_cursor = self
            .all_locations()
            .iter()
            .position(|&(p, s)| p == self.pack_idx && s == self.step_idx)
            .unwrap_or(0);
        self.menu_open = true;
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
    let lessons_dir = if std::path::Path::new("lessons").is_dir() {
        "lessons"
    } else {
        "/usr/share/gauge_tui/lessons"
    };
    let packs = load_all_packs(lessons_dir)?;
    let mut app = App::new(packs);

    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let mut terminal = Terminal::new(CrosstermBackend::new(stdout))?;

    loop {
        terminal.draw(|f| {
            let state = UiState {
                packs: &app.packs,
                pack_idx: app.pack_idx,
                step_index: app.step_idx,
                step: app.current_step(),
                model: app.model.as_ref(),
                cursor: app.cursor,
                feedback: &app.feedback,
                menu_open: app.menu_open,
                menu_cursor: app.menu_cursor,
                completed_ids: &app.completed_ids,
                transport: app.transport,
                math_open: app.math_open,
            };
            render(f, &state);
        })?;

        app.model.tick(0.05);
        if let Some(ref mut anim) = app.transport {
            anim.progress += 0.025;
            if anim.progress >= 1.0 {
                app.transport = None;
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
                        app.menu_cursor = (app.menu_cursor + 1) % locs.len();
                    }
                    KeyCode::Up | KeyCode::Char('k') => {
                        app.menu_cursor = (app.menu_cursor + locs.len() - 1) % locs.len();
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

            let total_items = app.model.selectable_count();
            match key.code {
                KeyCode::Char('e') => app.math_open = !app.math_open,
                KeyCode::Char('q') | KeyCode::Esc => break,
                KeyCode::Char('m') => app.open_menu(),
                KeyCode::Right | KeyCode::Char('l') => app.cursor = (app.cursor + 1) % total_items,
                KeyCode::Left | KeyCode::Char('h') => {
                    app.cursor = (app.cursor + total_items - 1) % total_items
                }
                KeyCode::Up | KeyCode::Char('k') => {
                    app.feedback = app.model.adjust_selected(app.cursor, 1);
                    app.record_completion();
                }
                KeyCode::Down | KeyCode::Char('j') => {
                    app.feedback = app.model.adjust_selected(app.cursor, -1);
                    app.record_completion();
                }
                KeyCode::Char('x') => {
                    if let Some(msg) = app.model.secondary_action(app.cursor) {
                        app.feedback = msg;
                        app.record_completion();
                    }
                }
                KeyCode::Char('g') => {
                    let site = app.model.site_for_cursor(app.cursor);
                    app.feedback = app.model.local_gauge_transform(site);
                    app.record_completion();
                }
                KeyCode::Char('f') => {
                    app.feedback = app.model.axial_gauge_fix();
                    app.record_completion();
                }
                KeyCode::Char('t') => {
                    let from_site = app.model.site_for_cursor(app.cursor);
                    app.transport = Some(TransportAnim {
                        from_site,
                        progress: 0.0,
                    });
                    app.feedback = format!("Parallel-transporting around loop from S{from_site}!");
                }
                KeyCode::Char('n') => app.step_relative(1),
                KeyCode::Char('p') => app.step_relative(-1),
                KeyCode::Char('r') => app.load_location(app.pack_idx, app.step_idx),
                KeyCode::Char(c) => {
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
