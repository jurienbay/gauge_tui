mod dihedral;
mod lattice;
mod lesson;
mod math;
mod ui;

use crossterm::{
    event::{self, Event, KeyCode, KeyEventKind},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use dihedral::{DihedralRing, D4};
use lattice::{Element, Lattice1D};
use lesson::{load_all_packs, LatticeMode, LessonPack};
use ratatui::{backend::CrosstermBackend, Terminal};
use std::collections::HashSet;
use std::io;
use std::time::Duration;
use ui::{render, UiState};

struct App {
    packs: Vec<LessonPack>,
    pack_idx: usize,
    step_idx: usize,
    d4_ring: DihedralRing,
    lattice: Lattice1D,
    cursor: usize,
    feedback: String,
    menu_open: bool,
    menu_cursor: usize,
    completed_ids: HashSet<String>,
    transport: Option<ui::TransportAnim>,
}

impl App {
    fn new(packs: Vec<LessonPack>) -> Self {
        let first = &packs[0].steps[0];
        let lattice = Lattice1D::new(first.initial_sites.clone(), first.initial_links.clone());
        let d4_ring = Self::build_d4(first);
        Self {
            packs,
            pack_idx: 0,
            step_idx: 0,
            d4_ring,
            lattice,
            cursor: 0,
            feedback: "Read the guide on the left, or press [m] to browse all lessons.".into(),
            menu_open: false,
            menu_cursor: 0,
            completed_ids: HashSet::new(),
            transport: None,
        }
    }

    fn build_d4(step: &lesson::LessonStep) -> DihedralRing {
        let s_codes: Vec<u8> = step.initial_sites.iter().map(|&v| v as u8).collect();
        let l_codes: Vec<u8> = step.initial_links.iter().map(|&v| v as u8).collect();
        DihedralRing::from_codes(&s_codes, &l_codes)
    }

    fn current_mode(&self) -> LatticeMode {
        self.packs[self.pack_idx].mode
    }

    fn current_step(&self) -> &lesson::LessonStep {
        &self.packs[self.pack_idx].steps[self.step_idx]
    }

    fn record_completion(&mut self) {
        let mode = self.current_mode();
        let step = self.current_step();
        let done = match mode {
            LatticeMode::U1 => step.is_complete(&self.lattice),
            LatticeMode::D4 => step.is_complete_d4(&self.d4_ring),
        };
        if done {
            self.completed_ids.insert(step.id.clone());
        }
    }

    fn load_location(&mut self, pack_idx: usize, step_idx: usize) {
        self.pack_idx = pack_idx;
        self.step_idx = step_idx;
        let step = &self.packs[pack_idx].steps[step_idx];
        self.lattice = Lattice1D::new(step.initial_sites.clone(), step.initial_links.clone());
        self.d4_ring = Self::build_d4(step);
        self.cursor = 0;
        self.feedback = format!("Loaded [{}]: {}", self.packs[pack_idx].title, step.title);
        self.transport = None;
        self.record_completion();
    }

    /// Build a flat lookup table of (pack_idx, step_idx) for the lesson menu.
    fn all_locations(&self) -> Vec<(usize, usize)> {
        let mut out = Vec::new();
        for (p_idx, pack) in self.packs.iter().enumerate() {
            for s_idx in 0..pack.steps.len() {
                out.push((p_idx, s_idx));
            }
        }
        out
    }

    fn open_menu(&mut self) {
        self.menu_cursor = self
            .all_locations()
            .iter()
            .position(|&(p, s)| p == self.pack_idx && s == self.step_idx)
            .unwrap_or(0);
        self.menu_open = true;
    }

    fn next_step(&mut self) {
        let locs = self.all_locations();
        if let Some(pos) = locs
            .iter()
            .position(|&(p, s)| p == self.pack_idx && s == self.step_idx)
        {
            if pos + 1 < locs.len() {
                let (np, ns) = locs[pos + 1];
                self.load_location(np, ns);
            }
        }
    }

    fn prev_step(&mut self) {
        let locs = self.all_locations();
        if let Some(pos) = locs
            .iter()
            .position(|&(p, s)| p == self.pack_idx && s == self.step_idx)
        {
            if pos > 0 {
                let (pp, ps) = locs[pos - 1];
                self.load_location(pp, ps);
            }
        }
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
    let packs = load_all_packs("lessons")?;
    let mut app = App::new(packs);
    app.record_completion();

    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let mut terminal = Terminal::new(CrosstermBackend::new(stdout))?;

    let step_delta = 0.25;

    loop {
        terminal.draw(|f| {
            let state = UiState {
                packs: &app.packs,
                pack_idx: app.pack_idx,
                step_index: app.step_idx,
                step: app.current_step(),
                d4_ring: &app.d4_ring,
                lattice: &app.lattice,
                cursor: app.cursor,
                feedback: &app.feedback,
                menu_open: app.menu_open,
                menu_cursor: app.menu_cursor,
                completed_ids: &app.completed_ids,
                transport: app.transport,
            };
            render(f, &state);
        })?;

        if app.current_mode() == LatticeMode::U1 {
            app.lattice.tick_wave(0.05);
        }

        if let Some(ref mut anim) = app.transport {
            anim.progress += 0.025; // ~1.3 second smooth glide across the link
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

            // Modal input handling when Lesson Menu is open
            if app.menu_open {
                let locs = app.all_locations();
                match key.code {
                    KeyCode::Esc | KeyCode::Char('m') | KeyCode::Char('q') => {
                        app.menu_open = false;
                    }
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

            let len = match app.current_mode() {
                LatticeMode::U1 => app.lattice.len(),
                LatticeMode::D4 => app.d4_ring.len(),
            };
            let total_items = len * 2;

            // Normal Lab Bench input handling
            match key.code {
                KeyCode::Char('q') | KeyCode::Esc => break,
                KeyCode::Char('m') => app.open_menu(),
                KeyCode::Right | KeyCode::Char('l') => app.cursor = (app.cursor + 1) % total_items,
                KeyCode::Left | KeyCode::Char('h') => {
                    app.cursor = (app.cursor + total_items - 1) % total_items
                }
                KeyCode::Up | KeyCode::Char('k') => {
                    match app.current_mode() {
                        LatticeMode::U1 => {
                            let target = app.selected();
                            app.lattice.adjust(target, step_delta);
                            app.feedback =
                                "Adjusted selected value. Watch how tension and interference respond."
                                    .into();
                        }
                        LatticeMode::D4 => {
                            app.d4_ring.rotate_item(app.cursor, 1);
                            app.feedback =
                                "Rotated selected tile +90°. Watch corner labels rearrange!".into();
                        }
                    }
                    app.record_completion();
                }
                KeyCode::Down | KeyCode::Char('j') => {
                    match app.current_mode() {
                        LatticeMode::U1 => {
                            let target = app.selected();
                            app.lattice.adjust(target, -step_delta);
                            app.feedback =
                                "Adjusted selected value. Watch how tension and interference respond."
                                    .into();
                        }
                        LatticeMode::D4 => {
                            app.d4_ring.rotate_item(app.cursor, -1);
                            app.feedback =
                                "Rotated selected tile -90°. Watch corner labels rearrange!".into();
                        }
                    }
                    app.record_completion();
                }
                KeyCode::Char('x') if app.current_mode() == LatticeMode::D4 => {
                    app.d4_ring.flip_item(app.cursor);
                    app.record_completion();
                    app.feedback =
                        "Flipped tile over! Try rotating before vs. after flipping to see non-Abelian order."
                            .into();
                }
                KeyCode::Char('g') => {
                    let site = app.cursor / 2;
                    match app.current_mode() {
                        LatticeMode::U1 => {
                            app.lattice.local_gauge_twist(site, 0.5);
                            app.feedback = format!(
                                "Gauge-twisted Site {site}: Detector intensity |ψ|² stayed 100% UNCHANGED!"
                            );
                        }
                        LatticeMode::D4 => {
                            app.d4_ring.local_gauge_transform(site, D4::new(1, true));
                            app.feedback = format!(
                                "Applied local D4 transform (F90) at Site {site}: Red clashes jumped, Green stayed at 0!"
                            );
                        }
                    }
                    app.record_completion();
                }
                KeyCode::Char('f') => {
                    match app.current_mode() {
                        LatticeMode::U1 => {
                            app.lattice.axial_gauge_fix();
                            app.feedback =
                                "Gauge-fixed A0..A4 to 0! Notice detector intensity |ψ|² is completely unaffected."
                                    .into();
                        }
                        LatticeMode::D4 => {
                            app.d4_ring.axial_gauge_fix();
                            app.feedback =
                                "Gauge-fixed A0..A4 to R0 (identity)! Any loop holonomy is trapped in A5."
                                    .into();
                        }
                    }
                    app.record_completion();
                }
                KeyCode::Char('t') => {
                    let from_site = app.cursor / 2;
                    let n = match app.current_mode() {
                        LatticeMode::U1 => app.lattice.len(),
                        LatticeMode::D4 => app.d4_ring.len(),
                    };
                    let to_site = (from_site + 1) % n;
                    app.transport = Some(ui::TransportAnim {
                        from_site,
                        progress: 0.0,
                    });
                    app.feedback = format!(
                        "Parallel-transporting S{from_site} across link A{from_site} to compare with S{to_site}!"
                    );
                }
                KeyCode::Char(' ') if app.current_mode() == LatticeMode::U1 => {
                    app.lattice.toggle_wave();
                    app.feedback = if app.lattice.wave_playing {
                        "Wavepacket animation RUNNING — watch pulses split at S0 and interfere at S3!"
                            .into()
                    } else {
                        "Wavepacket animation PAUSED (showing steady interference pattern).".into()
                    };
                }
                KeyCode::Char('1') if app.current_mode() == LatticeMode::U1 => {
                    app.lattice.set_uniform_flux(0.0);
                    app.record_completion();
                    app.feedback =
                        "Set Φ = 0.00 rad -> Constructive interference (100% at S3)!".into();
                }
                KeyCode::Char('2') if app.current_mode() == LatticeMode::U1 => {
                    app.lattice.set_uniform_flux(std::f64::consts::PI);
                    app.record_completion();
                    app.feedback =
                        "Set Φ = π (3.14 rad) -> Complete destructive interference at S3 (0%)!"
                            .into();
                }
                KeyCode::Char('n') => app.next_step(),
                KeyCode::Char('p') => app.prev_step(),
                KeyCode::Char('r') => app.load_location(app.pack_idx, app.step_idx),
                _ => {}
            }
        }
    }

    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;
    Ok(())
}
