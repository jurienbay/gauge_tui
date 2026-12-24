use crate::{
    dihedral::DihedralRing,
    lattice::{Element, Lattice1D},
    lesson::{LatticeMode, LessonPack, LessonStep},
    math::clock_glyph,
};
use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Clear, Gauge, List, ListItem, Paragraph, Wrap},
    Frame,
};
use std::collections::HashSet;

pub struct UiState<'a> {
    pub packs: &'a [LessonPack],
    pub pack_idx: usize,
    pub step_index: usize,
    pub step: &'a LessonStep,
    pub d4_ring: &'a DihedralRing,
    pub lattice: &'a Lattice1D,
    pub cursor: usize,
    pub feedback: &'a str,
    pub menu_open: bool,
    pub menu_cursor: usize,
    pub completed_ids: &'a HashSet<String>,
}

pub fn render(f: &mut Frame, state: &UiState) {
    let pack = &state.packs[state.pack_idx];

    let root = Layout::default()
        .direction(Direction::Vertical)
        .margin(1)
        .constraints([
            Constraint::Length(3), // Top bar
            Constraint::Min(14),   // Main split: Lesson Guide (left) + Lab Bench (right)
            Constraint::Length(3), // Bottom feedback bar
        ])
        .split(f.area());

    // 1. Top Header
    let header = Paragraph::new(Line::from(vec![
        Span::styled(
            format!(" {} ", pack.title),
            Style::default()
                .fg(Color::Black)
                .bg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw(format!(
            "  Step {}/{}  ",
            state.step_index + 1,
            pack.steps.len()
        )),
        Span::styled(
            "[m] Lessons Menu  [n] Next  [p] Prev  [r] Reset  [q] Quit",
            Style::default().fg(Color::DarkGray),
        ),
    ]))
    .block(Block::default().borders(Borders::ALL));
    f.render_widget(header, root[0]);

    // 2. Main Split
    let main_cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(44), Constraint::Percentage(56)])
        .split(root[1]);

    render_lesson_pane(f, main_cols[0], state);
    match pack.mode {
        LatticeMode::U1 => render_u1_lab_pane(f, main_cols[1], state),
        LatticeMode::D4 => render_d4_lab_pane(f, main_cols[1], state),
    }

    // 3. Feedback Footer
    let footer = Paragraph::new(format!(" {}", state.feedback))
        .block(Block::default().title(" Live Observation ").borders(Borders::ALL));
    f.render_widget(footer, root[2]);

    // 4. Optional Lesson Selector Overlay ([m])
    if state.menu_open {
        render_lesson_menu(f, state);
    }
}

fn render_lesson_pane(f: &mut Frame, area: Rect, state: &UiState) {
    let pack = &state.packs[state.pack_idx];
    let done = match pack.mode {
        LatticeMode::U1 => state.step.is_complete(state.lattice),
        LatticeMode::D4 => state.step.is_complete_d4(state.d4_ring),
    };

    let badge = if done {
        Span::styled(
            " ✓ GOAL MET (press [n]) ",
            Style::default()
                .fg(Color::Black)
                .bg(Color::Green)
                .add_modifier(Modifier::BOLD),
        )
    } else {
        Span::styled(
            " • IN PROGRESS ",
            Style::default().fg(Color::Black).bg(Color::Yellow),
        )
    };

    let controls_hint = match pack.mode {
        LatticeMode::U1 => {
            "Controls: ←/→ Select | ↑/↓ Twist | [g] Gauge Twist | [f] Gauge-Fix | [Space] Wave"
        }
        LatticeMode::D4 => {
            "Controls: ←/→ Select | ↑/↓ Rotate 90° | [x] Flip | [g] Gauge Transform | [f] Fix"
        }
    };

    let lines = vec![
        Line::from(vec![
            Span::styled(
                &state.step.title,
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw("  "),
            badge,
        ]),
        Line::from(""),
        Line::from(Span::styled(
            "Everyday Analogy:",
            Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(state.step.analogy.as_str()),
        Line::from(""),
        Line::from(Span::styled(
            "What You Are Seeing:",
            Style::default()
                .fg(Color::Magenta)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(state.step.concept.as_str()),
        Line::from(""),
        Line::from(Span::styled(
            "Your Task:",
            Style::default()
                .fg(Color::Green)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(state.step.task.as_str()),
        Line::from(""),
        Line::from(Span::styled(
            controls_hint,
            Style::default().fg(Color::DarkGray),
        )),
    ];

    let guide = Paragraph::new(lines)
        .wrap(Wrap { trim: true })
        .block(
            Block::default()
                .title(format!(" Step [{}] — Step-by-Step Guide ", state.step.id))
                .borders(Borders::ALL),
        );
    f.render_widget(guide, area);
}

fn render_d4_lab_pane(f: &mut Frame, area: Rect, state: &UiState) {
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(9), // Square tiles + links
            Constraint::Length(4), // Naive corner mismatch bar
            Constraint::Length(4), // Covariant corner mismatch bar
            Constraint::Min(5),    // Holonomy readout
        ])
        .split(area);

    let ring = state.d4_ring;
    let n = ring.len();
    let selected = if state.cursor % 2 == 0 {
        Element::Site(state.cursor / 2)
    } else {
        Element::Link(state.cursor / 2)
    };

    let mut header_row = vec![Span::raw(" ")];
    let mut top_corners = vec![Span::raw(" ")];
    let mut bot_corners = vec![Span::raw(" ")];

    for i in 0..n {
        let s_sel = selected == Element::Site(i);
        let l_sel = selected == Element::Link(i);

        let s_style = if s_sel {
            Style::default()
                .fg(Color::Black)
                .bg(Color::Yellow)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(Color::Yellow)
        };
        let l_style = if l_sel {
            Style::default()
                .fg(Color::Black)
                .bg(Color::Magenta)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(Color::Magenta)
        };

        let s = ring.sites[i];
        let u = ring.links[i];
        let c = s.corners();

        header_row.push(Span::styled(format!("S{i}:{}", s.label()), s_style));
        header_row.push(Span::styled(format!(" ─A{i}─ "), l_style));

        top_corners.push(Span::styled(format!(" [{}{}] ", c[0], c[1]), s_style));
        top_corners.push(Span::styled(format!(" {} ", u.label()), l_style));

        bot_corners.push(Span::styled(format!(" [{}{}] ", c[2], c[3]), s_style));
        bot_corners.push(Span::styled(" ──── ", l_style));
    }
    top_corners.push(Span::styled("↻ S0", Style::default().fg(Color::DarkGray)));

    let tiles_widget = Paragraph::new(vec![
        Line::from(vec![
            Span::styled(" [12/43] ", Style::default().fg(Color::Yellow)),
            Span::raw("= Square corners (R=Front, F=Flipped)   "),
            Span::styled(" ─A_i─ ", Style::default().fg(Color::Magenta)),
            Span::raw("= Transition rule"),
        ]),
        Line::from(""),
        Line::from(header_row),
        Line::from(top_corners),
        Line::from(bot_corners),
    ])
    .block(
        Block::default()
            .title(" Discrete D4 Square Ring ")
            .borders(Borders::ALL),
    );
    f.render_widget(tiles_widget, rows[0]);

    let max_mismatches = (4 * n) as f64;
    let naive = ring.naive_mismatch();
    let cov = ring.covariant_mismatch();

    let naive_bar = Gauge::default()
        .block(
            Block::default()
                .title(" 1. Naive Corner Clashes (Ignores Link Rules) ")
                .borders(Borders::ALL),
        )
        .gauge_style(Style::default().fg(Color::Red))
        .ratio((naive as f64 / max_mismatches).clamp(0.0, 1.0))
        .label(format!("{naive} / {} corners", 4 * n));

    let cov_bar = Gauge::default()
        .block(
            Block::default()
                .title(" 2. True Covariant Corner Clashes (Uses Link Rules — Gauge Invariant!) ")
                .borders(Borders::ALL),
        )
        .gauge_style(Style::default().fg(Color::Green))
        .ratio((cov as f64 / max_mismatches).clamp(0.0, 1.0))
        .label(format!("{cov} / {} corners", 4 * n));

    f.render_widget(naive_bar, rows[1]);
    f.render_widget(cov_bar, rows[2]);

    let hol = ring.loop_holonomy();
    let hc = hol.corners();
    let hol_box = Paragraph::new(vec![
        Line::from(vec![
            Span::raw(" Closed-Loop Holonomy W = A5·A4·A3·A2·A1·A0 = "),
            Span::styled(
                format!("{}  (corners [{}{} / {}{}])", hol.label().trim(), hc[0], hc[1], hc[2], hc[3]),
                Style::default()
                    .fg(Color::LightCyan)
                    .add_modifier(Modifier::BOLD),
            ),
        ]),
        Line::from(Span::styled(
            " Notice: D4 is non-Abelian (flip * rotate != rotate * flip), yet [g] and [f] preserve True Clashes!",
            Style::default().fg(Color::DarkGray),
        )),
    ])
    .block(
        Block::default()
            .title(" 3. Non-Abelian Loop Holonomy ")
            .borders(Borders::ALL),
    );
    f.render_widget(hol_box, rows[3]);
}

fn render_u1_lab_pane(f: &mut Frame, area: Rect, state: &UiState) {
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(7),
            Constraint::Length(3),
            Constraint::Length(3),
            Constraint::Length(4),
            Constraint::Min(6),
        ])
        .split(area);

    let n = state.lattice.len();
    let selected = if state.cursor % 2 == 0 {
        Element::Site(state.cursor / 2)
    } else {
        Element::Link(state.cursor / 2)
    };

    let mut diagram = vec![Span::raw(" ")];
    let mut numbers = vec![Span::raw(" ")];

    for i in 0..n {
        let s_sel = selected == Element::Site(i);
        let l_sel = selected == Element::Link(i);

        let s_style = if s_sel {
            Style::default()
                .fg(Color::Black)
                .bg(Color::Yellow)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(Color::Yellow)
        };
        let l_style = if l_sel {
            Style::default()
                .fg(Color::Black)
                .bg(Color::Magenta)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(Color::Magenta)
        };

        diagram.push(Span::styled(
            format!("[S{}:{}]", i, clock_glyph(state.lattice.site_phases[i])),
            s_style,
        ));
        diagram.push(Span::styled(
            format!("─A{}:{}─", i, clock_glyph(state.lattice.link_angles[i])),
            l_style,
        ));

        numbers.push(Span::styled(
            format!(" {:>5.2} ", state.lattice.site_phases[i]),
            s_style,
        ));
        numbers.push(Span::styled(
            format!(" {:>5.2} ", state.lattice.link_angles[i]),
            l_style,
        ));
    }
    diagram.push(Span::styled("↻ S0", Style::default().fg(Color::DarkGray)));

    let ring_widget = Paragraph::new(vec![
        Line::from(vec![
            Span::styled(" [S_i:↑] ", Style::default().fg(Color::Yellow)),
            Span::raw("= Matter clock at site i   "),
            Span::styled(" ─A_i:→─ ", Style::default().fg(Color::Magenta)),
            Span::raw("= Bridge (gauge field) between sites"),
        ]),
        Line::from(""),
        Line::from(diagram),
        Line::from(numbers),
    ])
    .block(Block::default().title(" Interactive Ring ").borders(Borders::ALL));
    f.render_widget(ring_widget, rows[0]);

    let max_e = 4.0 * n as f64;
    let naive = state.lattice.naive_tension();
    let cov = state.lattice.covariant_tension();

    let naive_bar = Gauge::default()
        .block(
            Block::default()
                .title(" 1. Naive Disagreement (Ignores Bridges — Fake Energy!) ")
                .borders(Borders::ALL),
        )
        .gauge_style(Style::default().fg(Color::Red))
        .ratio((naive / max_e).clamp(0.0, 1.0))
        .label(format!("{:.3}", naive));

    let cov_bar = Gauge::default()
        .block(
            Block::default()
                .title(" 2. True Physical Tension (Uses Bridges — Gauge Invariant!) ")
                .borders(Borders::ALL),
        )
        .gauge_style(Style::default().fg(Color::Green))
        .ratio((cov / max_e).clamp(0.0, 1.0))
        .label(format!("{:.3}", cov));

    f.render_widget(naive_bar, rows[1]);
    f.render_widget(cov_bar, rows[2]);

    let flux = state.lattice.net_flux();
    let flux_box = Paragraph::new(vec![
        Line::from(vec![
            Span::raw(" Net Trapped Loop Twist (Magnetic Flux Φ): "),
            Span::styled(
                format!("{:+.3} rad ({:.1}°)", flux, flux.to_degrees()),
                Style::default()
                    .fg(Color::LightCyan)
                    .add_modifier(Modifier::BOLD),
            ),
        ]),
        Line::from(Span::styled(
            " Even if you zero out links one by one, the total twist around the closed ring cannot vanish.",
            Style::default().fg(Color::DarkGray),
        )),
    ])
    .block(
        Block::default()
            .title(" 3. Closed-Loop Holonomy ")
            .borders(Borders::ALL),
    );
    f.render_widget(flux_box, rows[3]);

    let probs = state.lattice.wave_probabilities();
    let det = state.lattice.detector_visibility();
    let mode_label = if state.lattice.wave_playing {
        Span::styled(
            " ▶ ANIMATING ",
            Style::default()
                .fg(Color::Black)
                .bg(Color::Green)
                .add_modifier(Modifier::BOLD),
        )
    } else {
        Span::styled(
            " ❚❚ STEADY (press [Space] to pulse) ",
            Style::default().fg(Color::Black).bg(Color::Yellow),
        )
    };

    let regime = if det > 0.75 {
        Span::styled(
            "CONSTRUCTIVE (Waves in phase)",
            Style::default()
                .fg(Color::Green)
                .add_modifier(Modifier::BOLD),
        )
    } else if det < 0.15 {
        Span::styled(
            "DESTRUCTIVE (Waves cancel at S3!)",
            Style::default().fg(Color::Red).add_modifier(Modifier::BOLD),
        )
    } else {
        Span::styled(
            "PARTIAL INTERFERENCE",
            Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
        )
    };

    let mut wave_spans = vec![Span::raw(" Site Intensity |ψ|²:  ")];
    for (i, &p) in probs.iter().enumerate() {
        let tag = if i == 0 {
            "S0(in)"
        } else if i == n / 2 {
            "S3(det)"
        } else {
            ""
        };
        let bar = prob_bar_glyph(p);
        let color = if i == n / 2 {
            Color::LightCyan
        } else {
            Color::White
        };
        wave_spans.push(Span::styled(
            format!("S{i}{tag}:[{bar}{bar}] {:>3.0}%   ", p * 100.0),
            Style::default().fg(color),
        ));
    }

    let wave_box = Paragraph::new(vec![
        Line::from(vec![
            Span::raw(" "),
            mode_label,
            Span::raw("   Detector S3 = cos²(Φ/2): "),
            Span::styled(
                format!("{:>3.0}%  ", det * 100.0),
                Style::default()
                    .fg(Color::LightCyan)
                    .add_modifier(Modifier::BOLD),
            ),
            regime,
        ]),
        Line::from(""),
        Line::from(wave_spans),
        Line::from(Span::styled(
            " Tip: Press [1] for Φ=0 (Constructive) or [2] for Φ=π (Destructive), then press [g] to prove |ψ|² is gauge-invariant!",
            Style::default().fg(Color::DarkGray),
        )),
    ])
    .wrap(Wrap { trim: false })
    .block(
        Block::default()
            .title(" 4. Aharonov–Bohm Wavepacket Interferometer ([Space] Animate) ")
            .borders(Borders::ALL),
    );
    f.render_widget(wave_box, rows[4]);
}

fn prob_bar_glyph(p: f64) -> &'static str {
    let idx = ((p.clamp(0.0, 1.0) * 8.0).round() as usize).min(8);
    match idx {
        0 => " ",
        1 => "▁",
        2 => "▂",
        3 => "▃",
        4 => "▄",
        5 => "▅",
        6 => "▆",
        7 => "▇",
        _ => "█",
    }
}

fn render_lesson_menu(f: &mut Frame, state: &UiState) {
    let popup = centered_rect(68, 72, f.area());
    f.render_widget(Clear, popup);

    let mut items = Vec::new();
    let mut flat_idx = 0usize;

    for (p_idx, pack) in state.packs.iter().enumerate() {
        items.push(ListItem::new(Line::from(Span::styled(
            format!("▸ Pack {}: {}", p_idx + 1, pack.title),
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        ))));

        for (s_idx, step) in pack.steps.iter().enumerate() {
            let is_selected = flat_idx == state.menu_cursor;
            let is_active = p_idx == state.pack_idx && s_idx == state.step_index;
            let is_done = state.completed_ids.contains(&step.id);

            let check = if is_done { "✓" } else { " " };
            let marker = if is_active { " (current)" } else { "" };

            let style = if is_selected {
                Style::default()
                    .fg(Color::Black)
                    .bg(Color::Yellow)
                    .add_modifier(Modifier::BOLD)
            } else if is_done {
                Style::default().fg(Color::Green)
            } else {
                Style::default().fg(Color::White)
            };

            items.push(ListItem::new(Line::from(Span::styled(
                format!("   [{check}] {}{marker}", step.title),
                style,
            ))));
            flat_idx += 1;
        }
    }

    let menu = List::new(items).block(
        Block::default()
            .title(" Select Lesson (↑/↓ Move • Enter Jump • [m]/Esc Close) ")
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::Cyan)),
    );
    f.render_widget(menu, popup);
}

fn centered_rect(percent_x: u16, percent_y: u16, r: Rect) -> Rect {
    let vertical = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage((100 - percent_y) / 2),
            Constraint::Percentage(percent_y),
            Constraint::Percentage((100 - percent_y) / 2),
        ])
        .split(r);

    Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage((100 - percent_x) / 2),
            Constraint::Percentage(percent_x),
            Constraint::Percentage((100 - percent_x) / 2),
        ])
        .split(vertical[1])[1]
}
