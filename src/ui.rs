use crate::{
    lattice::{Element, Lattice1D},
    lesson::LessonStep,
    math::clock_glyph,
};
use ratatui::{
    layout::{Constraint, Direction, Layout},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Gauge, Paragraph, Wrap},
    Frame,
};

pub struct UiState<'a> {
    pub pack_title: &'a str,
    pub step_index: usize,
    pub total_steps: usize,
    pub step: &'a LessonStep,
    pub lattice: &'a Lattice1D,
    pub cursor: usize,
    pub feedback: &'a str,
}

pub fn render(f: &mut Frame, state: &UiState) {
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
            format!(" {} ", state.pack_title),
            Style::default().fg(Color::Black).bg(Color::Cyan).add_modifier(Modifier::BOLD),
        ),
        Span::raw(format!("  Lesson {}/{}  ", state.step_index + 1, state.total_steps)),
        Span::styled(
            "[n] Next Lesson  [p] Prev  [r] Reset Step  [q] Quit",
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
    render_lab_pane(f, main_cols[1], state);

    // 3. Feedback Footer
    let footer = Paragraph::new(format!(" {}", state.feedback))
        .block(Block::default().title(" Live Observation ").borders(Borders::ALL));
    f.render_widget(footer, root[2]);
}

fn render_lesson_pane(f: &mut Frame, area: ratatui::layout::Rect, state: &UiState) {
    let done = state.step.is_complete(state.lattice);
    let badge = if done {
        Span::styled(" ✓ GOAL MET (press [n]) ", Style::default().fg(Color::Black).bg(Color::Green).add_modifier(Modifier::BOLD))
    } else {
        Span::styled(" • IN PROGRESS ", Style::default().fg(Color::Black).bg(Color::Yellow))
    };

    let lines = vec![
        Line::from(vec![
            Span::styled(&state.step.title, Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
            Span::raw("  "),
            badge,
        ]),
        Line::from(""),
        Line::from(Span::styled("Everyday Analogy:", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD))),
        Line::from(state.step.analogy.as_str()),
        Line::from(""),
        Line::from(Span::styled("What You Are Seeing:", Style::default().fg(Color::Magenta).add_modifier(Modifier::BOLD))),
        Line::from(state.step.concept.as_str()),
        Line::from(""),
        Line::from(Span::styled("Your Task:", Style::default().fg(Color::Green).add_modifier(Modifier::BOLD))),
        Line::from(state.step.task.as_str()),
        Line::from(""),
        Line::from(Span::styled(
            "Controls: ←/→ Select Site or Link | ↑/↓ Twist | [g] Gauge Twist | [f] Gauge-Fix",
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

fn render_lab_pane(f: &mut Frame, area: ratatui::layout::Rect, state: &UiState) {
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(8), // Ring diagram
            Constraint::Length(4), // Naive bar
            Constraint::Length(4), // Covariant bar
            Constraint::Min(4),    // Flux readout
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
            Style::default().fg(Color::Black).bg(Color::Yellow).add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(Color::Yellow)
        };
        let l_style = if l_sel {
            Style::default().fg(Color::Black).bg(Color::Magenta).add_modifier(Modifier::BOLD)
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

        numbers.push(Span::styled(format!(" {:>5.2} ", state.lattice.site_phases[i]), s_style));
        numbers.push(Span::styled(format!(" {:>5.2} ", state.lattice.link_angles[i]), l_style));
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
        .block(Block::default().title(" 1. Naive Disagreement (Ignores Bridges — Fake Energy!) ").borders(Borders::ALL))
        .gauge_style(Style::default().fg(Color::Red))
        .ratio((naive / max_e).clamp(0.0, 1.0))
        .label(format!("{:.3}", naive));

    let cov_bar = Gauge::default()
        .block(Block::default().title(" 2. True Physical Tension (Uses Bridges — Gauge Invariant!) ").borders(Borders::ALL))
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
                Style::default().fg(Color::LightCyan).add_modifier(Modifier::BOLD),
            ),
        ]),
        Line::from(Span::styled(
            " Even if you zero out links one by one, the total twist around the closed ring cannot vanish.",
            Style::default().fg(Color::DarkGray),
        )),
    ])
    .block(Block::default().title(" 3. Closed-Loop Holonomy ").borders(Borders::ALL));
    f.render_widget(flux_box, rows[3]);
}
