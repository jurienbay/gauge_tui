pub mod ring_canvas;

use crate::{
    lesson::{LessonPack, LessonStep},
    models::{GaugeModel, TransportAnim},
};
use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    symbols::Marker,
    text::{Line, Span},
    widgets::{canvas::Canvas, Block, Borders, Clear, List, ListItem, Paragraph, Wrap},
    Frame,
};
use std::collections::HashSet;

pub struct UiState<'a> {
    pub packs: &'a [LessonPack],
    pub pack_idx: usize,
    pub step_index: usize,
    pub step: &'a LessonStep,
    pub model: &'a dyn GaugeModel,
    pub cursor: usize,
    pub feedback: &'a str,
    pub menu_open: bool,
    pub menu_cursor: usize,
    pub completed_ids: &'a HashSet<String>,
    pub transport: Option<TransportAnim>,
    pub math_open: bool,
}

pub fn render(f: &mut Frame, state: &UiState) {
    let pack = &state.packs[state.pack_idx];
    let tel = state.model.telemetry();

    let root = Layout::default()
        .direction(Direction::Vertical)
        .margin(1)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(18),
            Constraint::Length(3),
        ])
        .split(f.area());

    // 1. Header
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
            "[m] Lessons  [e] Math Proof  [n] Next  [p] Prev  [r] Reset  [q] Quit",
            Style::default().fg(Color::DarkGray),
        ),
    ]))
    .block(Block::default().borders(Borders::ALL));
    f.render_widget(header, root[0]);

    // 2. Main Split
    let main_cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(36), Constraint::Percentage(64)])
        .split(root[1]);

    render_lesson_pane(f, main_cols[0], state, tel.controls_hint);
    render_lab_pane(f, main_cols[1], state, &tel);

    // 3. Footer (Selected Inspector + Live Observation)
    render_footer(f, root[2], state);

    // 4. Optional Overlays ([m] Lesson Menu or [e] Math Deep-Dive)
    if state.menu_open {
        render_lesson_menu(f, state);
    } else if state.math_open {
        render_math_modal(f, state);
    }
}

fn render_lesson_pane(f: &mut Frame, area: Rect, state: &UiState, controls_hint: &str) {
    let done = state.model.check_goal(&state.step.goal);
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
                .title(format!(" Step [{}] — Guide ", state.step.id))
                .borders(Borders::ALL),
        );
    f.render_widget(guide, area);
}

fn render_lab_pane(
    f: &mut Frame,
    area: Rect,
    state: &UiState,
    tel: &crate::models::ModelTelemetry,
) {
    let constraints = if tel.show_tension_bars {
        vec![
            Constraint::Min(12),   // Visual Canvas
            Constraint::Length(4), // Live Algebra Strip (Naive vs Covariant equations)
            Constraint::Length(3), // Tension Bars
            Constraint::Length(3), // Holonomy Readout
        ]
    } else {
        vec![
            Constraint::Min(15),   // Large Solo/Pair Canvas
            Constraint::Length(4), // Live Algebra Strip
            Constraint::Length(3), // State Summary
        ]
    };

    let sections = Layout::default()
        .direction(Direction::Vertical)
        .constraints(constraints)
        .split(area);

    let canvas = Canvas::default()
        .block(
            Block::default()
                .title(format!(" {} ", tel.canvas_title))
                .borders(Borders::ALL),
        )
        .marker(Marker::Braille)
        .x_bounds([-115.0, 115.0])
        .y_bounds([-105.0, 105.0])
        .paint(|ctx| {
            state.model.paint_canvas(ctx, state.cursor, state.transport);
        });

    f.render_widget(canvas, sections[0]);

    // Live Algebra Strip (explicit plugged-in formulas)
    let eq = state.model.live_equations(state.cursor);
    let eq_box = Paragraph::new(vec![
        Line::from(Span::styled(
            format!(" {}", eq.naive_line),
            Style::default().fg(Color::LightRed),
        )),
        Line::from(Span::styled(
            format!(" {}", eq.covariant_line),
            Style::default().fg(Color::LightGreen),
        )),
    ])
    .block(
        Block::default()
            .title(" Live Mathematics (Press [e] for Full Proof & Tables) ")
            .borders(Borders::ALL),
    );
    f.render_widget(eq_box, sections[1]);

    let hol_box = Paragraph::new(Line::from(Span::styled(
        format!(" {}", tel.holonomy_summary),
        Style::default().fg(Color::LightCyan),
    )))
    .block(Block::default().borders(Borders::ALL));

    if tel.show_tension_bars {
        ring_canvas::render_tension_bars(f, sections[2], tel);
        f.render_widget(hol_box, sections[3]);
    } else {
        f.render_widget(hol_box, sections[2]);
    }
}

fn render_math_modal(f: &mut Frame, state: &UiState) {
    let popup = centered_rect(76, 74, f.area());
    f.render_widget(Clear, popup);

    let lines: Vec<Line> = state
        .model
        .math_deep_dive(state.cursor)
        .into_iter()
        .enumerate()
        .map(|(idx, text)| {
            let style = if idx == 0 {
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD)
            } else if text.starts_with('>') {
                Style::default()
                    .fg(Color::Black)
                    .bg(Color::Yellow)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(Color::White)
            };
            Line::from(Span::styled(format!(" {text}"), style))
        })
        .collect();

    let modal = Paragraph::new(lines)
        .wrap(Wrap { trim: false })
        .block(
            Block::default()
                .title(" Mathematical Deep-Dive (Press [e] or Esc to Close) ")
                .borders(Borders::ALL)
                .border_style(Style::default().fg(Color::LightCyan)),
        );
    f.render_widget(modal, popup);
}

fn render_footer(f: &mut Frame, area: Rect, state: &UiState) {
    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(42), Constraint::Percentage(58)])
        .split(area);

    let info = state.model.inspect(state.cursor);
    let (bg, fg_accent) = if info.is_site {
        (Color::Yellow, Color::LightYellow)
    } else {
        (Color::Magenta, Color::LightMagenta)
    };

    let inspector_line = Line::from(vec![
        Span::styled(
            format!(" {} ", info.badge),
            Style::default()
                .fg(Color::Black)
                .bg(bg)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            format!(" {} ", info.primary),
            Style::default()
                .fg(fg_accent)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(info.secondary, Style::default().fg(Color::DarkGray)),
    ]);

    let inspector = Paragraph::new(inspector_line)
        .block(Block::default().title(" Selected Inspector ").borders(Borders::ALL));
    let observation = Paragraph::new(format!(" {}", state.feedback))
        .block(Block::default().title(" Live Observation ").borders(Borders::ALL));

    f.render_widget(inspector, cols[0]);
    f.render_widget(observation, cols[1]);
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
