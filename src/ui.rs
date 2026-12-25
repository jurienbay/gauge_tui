use crate::{
    lesson::{LessonPack, LessonStep},
    scene::{NodeShape, Scene},
};
use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    symbols::Marker,
    text::{Line, Span},
    widgets::{
        canvas::{Canvas, Circle, Context, Line as CanvasLine},
        Block, Borders, Clear, Gauge, List, ListItem, Paragraph, Wrap,
    },
    Frame,
};
use std::{collections::HashSet, f64::consts::PI};

pub struct UiView<'a> {
    pub packs: &'a [LessonPack],
    pub pack_idx: usize,
    pub step_idx: usize,
    pub step: &'a LessonStep,
    pub goal_met: bool,
    pub scene: &'a Scene,
    pub feedback: &'a str,
    pub menu_open: bool,
    pub menu_cursor: usize,
    pub math_open: bool,
    pub completed_ids: &'a HashSet<String>,
}

pub fn render(f: &mut Frame, view: &UiView) {
    let pack = &view.packs[view.pack_idx];
    let root = Layout::default()
        .direction(Direction::Vertical)
        .margin(1)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(18),
            Constraint::Length(3),
        ])
        .split(f.area());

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
            view.step_idx + 1,
            pack.steps.len()
        )),
        Span::styled(
            "[e] Math Proof  [m] Lessons  [n] Next  [p] Prev  [r] Reset  [q] Quit",
            Style::default().fg(Color::DarkGray),
        ),
    ]))
    .block(Block::default().borders(Borders::ALL));
    f.render_widget(header, root[0]);

    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(38), Constraint::Percentage(62)])
        .split(root[1]);

    render_guide(f, cols[0], view);
    render_lab(f, cols[1], view.scene);
    render_footer(f, root[2], view.scene, view.feedback);

    if view.menu_open {
        render_menu(f, view);
    } else if view.math_open {
        render_math_drawer(f, view);
    }
}

fn render_guide(f: &mut Frame, area: Rect, view: &UiView) {
    let badge = if view.goal_met {
        Span::styled(
            " ✓ GOAL MET ([n]) ",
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

    let obj = if !view.step.object.is_empty() {
        &view.step.object
    } else {
        &view.step.analogy
    };
    let law = if !view.step.law.is_empty() {
        &view.step.law
    } else {
        &view.step.concept
    };

    let mut lines = vec![
        Line::from(vec![
            Span::styled(
                &view.step.title,
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw("  "),
            badge,
        ]),
        Line::from(""),
        Line::from(Span::styled(
            "1. Mathematical Object & Space:",
            Style::default()
                .fg(Color::LightCyan)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(obj.as_str()),
        Line::from(""),
        Line::from(Span::styled(
            "2. Transformation Law:",
            Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(law.as_str()),
        Line::from(""),
    ];

    if !view.step.invariant.is_empty() {
        lines.extend([
            Line::from(Span::styled(
                "3. Gauge-Invariant Quantity:",
                Style::default()
                    .fg(Color::LightGreen)
                    .add_modifier(Modifier::BOLD),
            )),
            Line::from(Span::styled(
                view.step.invariant.as_str(),
                Style::default().fg(Color::LightGreen),
            )),
            Line::from(""),
        ]);
    }

    lines.extend([
        Line::from(Span::styled(
            "4. Experiment & Verification:",
            Style::default()
                .fg(Color::Green)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(view.step.task.as_str()),
        Line::from(""),
        Line::from(Span::styled(
            view.scene.controls_hint,
            Style::default().fg(Color::DarkGray),
        )),
    ]);

    let p = Paragraph::new(lines).wrap(Wrap { trim: true }).block(
        Block::default()
            .title(" Formalism & Task (Press [e] for Proof) ")
            .borders(Borders::ALL),
    );
    f.render_widget(p, area);
}

fn render_lab(f: &mut Frame, area: Rect, scene: &Scene) {
    let constraints = if scene.show_tension_bars {
        vec![
            Constraint::Length(3),
            Constraint::Min(11),
            Constraint::Length(4),
            Constraint::Length(3),
            Constraint::Length(3),
        ]
    } else {
        vec![
            Constraint::Length(3),
            Constraint::Min(14),
            Constraint::Length(4),
            Constraint::Length(3),
        ]
    };
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints(constraints)
        .split(area);

    let nar_col = if scene.narration_active {
        Color::LightCyan
    } else {
        Color::DarkGray
    };
    let nar = Paragraph::new(Line::from(Span::styled(
        format!(" {}", scene.narration),
        Style::default()
            .fg(nar_col)
            .add_modifier(if scene.narration_active {
                Modifier::BOLD
            } else {
                Modifier::empty()
            }),
    )))
    .block(
        Block::default()
            .title(" Live Step-by-Step Narration ")
            .borders(Borders::ALL)
            .border_style(Style::default().fg(nar_col)),
    );
    f.render_widget(nar, rows[0]);

    let canvas = Canvas::default()
        .block(
            Block::default()
                .title(format!(" {} ", scene.title))
                .borders(Borders::ALL),
        )
        .marker(Marker::Braille)
        .x_bounds([-115.0, 115.0])
        .y_bounds([-105.0, 105.0])
        .paint(|ctx| paint_scene(ctx, scene));
    f.render_widget(canvas, rows[1]);

    let eq = Paragraph::new(vec![
        Line::from(Span::styled(
            format!(" {}", scene.naive_eq),
            Style::default().fg(Color::LightRed),
        )),
        Line::from(Span::styled(
            format!(" {}", scene.covariant_eq),
            Style::default().fg(Color::LightGreen),
        )),
    ])
    .block(
        Block::default()
            .title(" Live Algebra ")
            .borders(Borders::ALL),
    );
    f.render_widget(eq, rows[2]);

    let hol = Paragraph::new(Line::from(Span::styled(
        format!(" {}", scene.holonomy_line),
        Style::default().fg(Color::LightCyan),
    )))
    .block(Block::default().borders(Borders::ALL));

    if scene.show_tension_bars {
        let bar_cols = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
            .split(rows[3]);
        f.render_widget(
            Gauge::default()
                .block(
                    Block::default()
                        .title(" Naive Tension (Non-Invariant) ")
                        .borders(Borders::ALL),
                )
                .gauge_style(Style::default().fg(Color::Red))
                .ratio(scene.naive_ratio.clamp(0.0, 1.0))
                .label(scene.naive_label.clone()),
            bar_cols[0],
        );
        f.render_widget(
            Gauge::default()
                .block(
                    Block::default()
                        .title(" Covariant Tension (Invariant!) ")
                        .borders(Borders::ALL),
                )
                .gauge_style(Style::default().fg(Color::Green))
                .ratio(scene.covariant_ratio.clamp(0.0, 1.0))
                .label(scene.covariant_label.clone()),
            bar_cols[1],
        );
        f.render_widget(hol, rows[4]);
    } else {
        f.render_widget(hol, rows[3]);
    }
}

fn paint_scene(ctx: &mut Context, scene: &Scene) {
    for p in &scene.plaquettes {
        let strength = (p.curl.abs() / PI).clamp(0.0, 1.0);
        let col = if strength < 0.05 {
            Color::DarkGray
        } else if p.curl > 0.0 {
            Color::LightCyan
        } else {
            Color::LightRed
        };
        ctx.draw(&Circle {
            x: p.x,
            y: p.y,
            radius: 11.0 + 7.0 * strength,
            color: col,
        });
        ctx.print(
            p.x - 11.0,
            p.y + 2.0,
            Span::styled(
                p.label.clone(),
                Style::default().fg(col).add_modifier(Modifier::BOLD),
            ),
        );
        ctx.print(
            p.x - 11.0,
            p.y - 5.0,
            Span::styled(format!("{:+.2}", p.curl), Style::default().fg(col)),
        );
    }

    for e in &scene.edges {
        let col = if e.highlighted {
            Color::LightCyan
        } else if e.selected {
            Color::LightMagenta
        } else {
            Color::Magenta
        };
        ctx.draw(&CanvasLine {
            x1: e.from.0,
            y1: e.from.1,
            x2: e.to.0,
            y2: e.to.1,
            color: col,
        });
        let (mx, my) = ((e.from.0 + e.to.0) * 0.5, (e.from.1 + e.to.1) * 0.5);
        if let Some(ang) = e.dial_angle {
            ctx.draw(&Circle {
                x: mx,
                y: my,
                radius: 6.0,
                color: col,
            });
            ctx.draw(&CanvasLine {
                x1: mx,
                y1: my,
                x2: mx + 6.0 * ang.cos(),
                y2: my + 6.0 * ang.sin(),
                color: Color::Cyan,
            });
        }
        ctx.print(
            mx - 10.0,
            my + 8.0,
            Span::styled(e.label.clone(), Style::default().fg(col)),
        );
    }

    let r_node = if scene.nodes.len() == 1 {
        46.0
    } else if scene.nodes.len() == 2 {
        32.0
    } else {
        14.0
    };
    for n in &scene.nodes {
        let col = if n.highlighted {
            Color::LightCyan
        } else if n.selected {
            Color::LightYellow
        } else {
            Color::Yellow
        };
        draw_shape(ctx, n.x, n.y, r_node, n.shape, col);
        ctx.print(
            n.x - 12.0,
            n.y + r_node + 5.0,
            Span::styled(n.label.clone(), Style::default().fg(col)),
        );
    }

    if let Some(g) = &scene.ghost {
        draw_shape(ctx, g.x, g.y, r_node - 3.0, g.shape, Color::LightCyan);
        if let Some((msg, col, (vx, vy))) = g.verdict {
            ctx.draw(&Circle {
                x: vx,
                y: vy,
                radius: r_node + 4.0,
                color: col,
            });
            ctx.print(
                vx - 12.0,
                vy + r_node + 12.0,
                Span::styled(msg, Style::default().fg(col).add_modifier(Modifier::BOLD)),
            );
        }
    }
}

fn draw_shape(ctx: &mut Context, cx: f64, cy: f64, r: f64, shape: NodeShape, col: Color) {
    match shape {
        NodeShape::Vector { vx, vy, halo } => {
            if halo > 0.08 {
                ctx.draw(&Circle {
                    x: cx,
                    y: cy,
                    radius: r + 3.0 + 4.0 * halo,
                    color: Color::Cyan,
                });
            }
            ctx.draw(&Circle {
                x: cx,
                y: cy,
                radius: r,
                color: col,
            });
            ctx.draw(&CanvasLine {
                x1: cx,
                y1: cy,
                x2: cx + (r - 2.0) * vx,
                y2: cy + (r - 2.0) * vy,
                color: Color::White,
            });
        }
        NodeShape::Triangle { vertices, flipped } => {
            let angs = [
                PI / 2.0,
                PI / 2.0 + 2.0 * PI / 3.0,
                PI / 2.0 + 4.0 * PI / 3.0,
            ];
            let pts: [(f64, f64); 3] = [
                (cx + r * angs[0].cos(), cy + r * angs[0].sin()),
                (cx + r * angs[1].cos(), cy + r * angs[1].sin()),
                (cx + r * angs[2].cos(), cy + r * angs[2].sin()),
            ];
            ctx.draw(&CanvasLine {
                x1: pts[0].0,
                y1: pts[0].1,
                x2: pts[1].0,
                y2: pts[1].1,
                color: col,
            });
            ctx.draw(&CanvasLine {
                x1: pts[1].0,
                y1: pts[1].1,
                x2: pts[2].0,
                y2: pts[2].1,
                color: col,
            });
            ctx.draw(&CanvasLine {
                x1: pts[2].0,
                y1: pts[2].1,
                x2: pts[0].0,
                y2: pts[0].1,
                color: col,
            });
            if flipped {
                ctx.draw(&CanvasLine {
                    x1: pts[0].0,
                    y1: pts[0].1,
                    x2: cx,
                    y2: (pts[1].1 + pts[2].1) * 0.5,
                    color: Color::DarkGray,
                });
            }
            let st = Style::default()
                .fg(Color::White)
                .add_modifier(Modifier::BOLD);
            ctx.print(
                pts[0].0 - 1.5,
                pts[0].1 + 2.0,
                Span::styled(format!("{}", vertices[0]), st),
            );
            ctx.print(
                pts[1].0 - 6.0,
                pts[1].1 - 4.0,
                Span::styled(format!("{}", vertices[1]), st),
            );
            ctx.print(
                pts[2].0 + 3.0,
                pts[2].1 - 4.0,
                Span::styled(format!("{}", vertices[2]), st),
            );
        }
    }
}

fn render_math_drawer(f: &mut Frame, view: &UiView) {
    let popup = Rect::new(
        f.area().width / 8,
        f.area().height / 8,
        f.area().width * 3 / 4,
        f.area().height * 3 / 4,
    );
    f.render_widget(Clear, popup);

    let mut lines: Vec<Line> = Vec::new();

    if !view.step.proof.is_empty() {
        for (idx, raw_line) in view.step.proof.lines().enumerate() {
            let style = if idx == 0 {
                Style::default()
                    .fg(Color::LightCyan)
                    .add_modifier(Modifier::BOLD)
            } else if raw_line
                .trim_start()
                .starts_with(|c: char| c.is_ascii_digit())
            {
                Style::default()
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(Color::White)
            };
            lines.push(Line::from(Span::styled(format!(" {raw_line}"), style)));
        }
        lines.push(Line::from(""));
    }

    if !view.scene.proof_lines.is_empty() {
        lines.push(Line::from(Span::styled(
            " LIVE NUMERICAL VERIFICATION (Current Canvas State):",
            Style::default()
                .fg(Color::LightGreen)
                .add_modifier(Modifier::BOLD),
        )));
        for text in &view.scene.proof_lines {
            lines.push(Line::from(Span::styled(
                format!(" {text}"),
                Style::default().fg(Color::Cyan),
            )));
        }
    }

    let drawer = Paragraph::new(lines).wrap(Wrap { trim: false }).block(
        Block::default()
            .title(format!(
                " Mathematical Proof: {} ([e] or Esc to Close) ",
                view.step.title
            ))
            .borders(Borders::ALL)
            .border_style(Style::default().fg(Color::LightCyan)),
    );
    f.render_widget(drawer, popup);
}

fn render_footer(f: &mut Frame, area: Rect, scene: &Scene, feedback: &str) {
    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(42), Constraint::Percentage(58)])
        .split(area);
    let bg = if scene.inspector_is_site {
        Color::Yellow
    } else {
        Color::Magenta
    };
    let ins = Paragraph::new(Line::from(vec![
        Span::styled(
            format!(" {} ", scene.inspector_badge),
            Style::default()
                .fg(Color::Black)
                .bg(bg)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            format!(" {} ", scene.inspector_primary),
            Style::default()
                .fg(Color::White)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            &scene.inspector_secondary,
            Style::default().fg(Color::DarkGray),
        ),
    ]))
    .block(Block::default().title(" Inspector ").borders(Borders::ALL));
    let obs = Paragraph::new(format!(" {feedback}")).block(
        Block::default()
            .title(" Observation ")
            .borders(Borders::ALL),
    );
    f.render_widget(ins, cols[0]);
    f.render_widget(obs, cols[1]);
}

fn render_menu(f: &mut Frame, view: &UiView) {
    let popup = Rect::new(
        f.area().width / 6,
        f.area().height / 7,
        f.area().width * 2 / 3,
        f.area().height * 5 / 7,
    );
    f.render_widget(Clear, popup);
    let mut items = Vec::new();
    let mut idx = 0;
    for (p_i, pack) in view.packs.iter().enumerate() {
        items.push(ListItem::new(Line::from(Span::styled(
            format!("▸ Pack {}: {}", p_i + 1, pack.title),
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        ))));
        for (s_i, step) in pack.steps.iter().enumerate() {
            let check = if view.completed_ids.contains(&step.id) {
                "✓"
            } else {
                " "
            };
            let st = if idx == view.menu_cursor {
                Style::default()
                    .fg(Color::Black)
                    .bg(Color::Yellow)
                    .add_modifier(Modifier::BOLD)
            } else if p_i == view.pack_idx && s_i == view.step_idx {
                Style::default().fg(Color::Green)
            } else {
                Style::default().fg(Color::White)
            };
            items.push(ListItem::new(Line::from(Span::styled(
                format!("   [{check}] {}", step.title),
                st,
            ))));
            idx += 1;
        }
    }
    f.render_widget(
        List::new(items).block(
            Block::default()
                .title(" Lessons (↑/↓ • Enter • [m]/Esc) ")
                .borders(Borders::ALL),
        ),
        popup,
    );
}
