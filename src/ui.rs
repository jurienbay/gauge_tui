use crate::{
    dihedral::DihedralRing,
    lattice::{Element, Lattice1D},
    lesson::{LatticeMode, LessonPack, LessonStep},
    math::Complex,
    su2::Su2Ring,
};
use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    symbols::Marker,
    text::{Line, Span},
    widgets::{
        canvas::{Canvas, Circle, Line as CanvasLine},
        Block, Borders, Clear, Gauge, List, ListItem, Paragraph, Wrap,
    },
    Frame,
};
use std::{collections::HashSet, f64::consts::PI};

#[derive(Clone, Copy)]
pub struct TransportAnim {
    pub from_site: usize,
    pub progress: f64, // 0.0 -> 1.0
}

pub struct UiState<'a> {
    pub packs: &'a [LessonPack],
    pub pack_idx: usize,
    pub step_index: usize,
    pub step: &'a LessonStep,
    pub d4_ring: &'a DihedralRing,
    pub lattice: &'a Lattice1D,
    pub su2_ring: &'a Su2Ring,
    pub cursor: usize,
    pub feedback: &'a str,
    pub menu_open: bool,
    pub menu_cursor: usize,
    pub completed_ids: &'a HashSet<String>,
    pub transport: Option<TransportAnim>,
}

pub fn render(f: &mut Frame, state: &UiState) {
    let pack = &state.packs[state.pack_idx];

    let root = Layout::default()
        .direction(Direction::Vertical)
        .margin(1)
        .constraints([
            Constraint::Length(3), // Top bar
            Constraint::Min(18),   // Main split: Lesson Guide (left) + Visual Canvas (right)
            Constraint::Length(3), // Bottom two-column footer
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

    // 2. Main Split (36% Lesson Guide | 64% Big Interactive Canvas + Telemetry)
    let main_cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(36), Constraint::Percentage(64)])
        .split(root[1]);

    render_lesson_pane(f, main_cols[0], state);
    match pack.mode {
        LatticeMode::U1 => render_u1_lab_pane(f, main_cols[1], state),
        LatticeMode::D4 => render_d4_lab_pane(f, main_cols[1], state),
        LatticeMode::Su2 => render_su2_lab_pane(f, main_cols[1], state),
    }

    // 3. Two-Column Feedback Footer: Selected Inspector (left) + Live Observation (right)
    render_footer(f, root[2], state);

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
        LatticeMode::Su2 => state.step.is_complete_su2(state.su2_ring),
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
            "←/→ Select | ↑/↓ Twist | [t] Transport | [g] Gauge Twist | [f] Fix | [Space] Pulse"
        }
        LatticeMode::D4 => {
            "←/→ Select | ↑/↓ Rotate 90° | [x] Flip | [t] Transport | [g] Gauge Transform | [f] Fix"
        }
        LatticeMode::Su2 => {
            "←/→ Select | ↑/↓ Rotate | [x] Switch Pauli Axis | [t] Transport | [g] Gauge | [f] Fix"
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
                .title(format!(" Step [{}] — Guide ", state.step.id))
                .borders(Borders::ALL),
        );
    f.render_widget(guide, area);
}

/// Site coordinates around a large ring centered at (0, 0), starting at top (S0) clockwise.
fn ring_site_pos(i: usize, n: usize, radius: f64) -> (f64, f64) {
    let angle = PI / 2.0 - (2.0 * PI * (i as f64) / (n as f64));
    (radius * angle.cos(), radius * angle.sin())
}

// ============================================================================
// U(1) FULL-CANVAS VISUALIZER (Clocks, Solenoid Flux & Wavepacket Pulses)
// ============================================================================
fn render_u1_lab_pane(f: &mut Frame, area: Rect, state: &UiState) {
    let sections = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Min(14),   // Large Braille Canvas
            Constraint::Length(3), // Side-by-side Naive vs Covariant bars
            Constraint::Length(3), // Compact Flux & Detector telemetry
        ])
        .split(area);

    let n = state.lattice.len();
    let selected = if state.cursor % 2 == 0 {
        Element::Site(state.cursor / 2)
    } else {
        Element::Link(state.cursor / 2)
    };
    let flux = state.lattice.net_flux();
    let det = state.lattice.detector_visibility();
    let probs = state.lattice.wave_probabilities();

    let anim_tag = if state.lattice.wave_playing {
        "▶ PULSING ([Space] Pause)"
    } else {
        "❚❚ STEADY ([Space] Animate Wavepacket)"
    };

    let canvas = Canvas::default()
        .block(
            Block::default()
                .title(format!(" U(1) Ring Visualizer — {anim_tag} "))
                .borders(Borders::ALL),
        )
        .marker(Marker::Braille)
        .x_bounds([-115.0, 115.0])
        .y_bounds([-105.0, 105.0])
        .paint(|ctx| {
            let ring_r = 68.0;
            let site_r = 16.0;

            // 1. Central Magnetic Solenoid Core (glows & adds rings proportional to |Φ|)
            let flux_strength = (flux.abs() / PI).clamp(0.0, 1.0);
            let core_color = if flux_strength < 0.05 {
                Color::DarkGray
            } else if flux_strength < 0.65 {
                Color::Cyan
            } else {
                Color::LightRed
            };
            ctx.draw(&Circle {
                x: 0.0,
                y: 0.0,
                radius: 14.0,
                color: core_color,
            });
            if flux_strength > 0.15 {
                ctx.draw(&Circle {
                    x: 0.0,
                    y: 0.0,
                    radius: 14.0 + 14.0 * flux_strength,
                    color: core_color,
                });
            }
            if flux_strength > 0.65 {
                ctx.draw(&Circle {
                    x: 0.0,
                    y: 0.0,
                    radius: 34.0,
                    color: Color::Magenta,
                });
            }
            ctx.print(
                -14.0,
                -2.0,
                Span::styled(
                    format!("Φ={:+.2}", flux),
                    Style::default()
                        .fg(core_color)
                        .add_modifier(Modifier::BOLD),
                ),
            );

            // 2. Link Bridges (A0..A5) connecting neighboring sites + Link Twist Needles
            for i in 0..n {
                let next = (i + 1) % n;
                let (x0, y0) = ring_site_pos(i, n, ring_r);
                let (x1, y1) = ring_site_pos(next, n, ring_r);

                let dx = x1 - x0;
                let dy = y1 - y0;
                let dist = (dx * dx + dy * dy).sqrt().max(1.0);
                let ux = dx / dist;
                let uy = dy / dist;

                // Trim endpoints to circle perimeters
                let sx = x0 + ux * (site_r + 2.0);
                let sy = y0 + uy * (site_r + 2.0);
                let ex = x1 - ux * (site_r + 2.0);
                let ey = y1 - uy * (site_r + 2.0);

                let is_sel = selected == Element::Link(i);
                let link_color = if is_sel {
                    Color::LightMagenta
                } else {
                    Color::Magenta
                };

                ctx.draw(&CanvasLine {
                    x1: sx,
                    y1: sy,
                    x2: ex,
                    y2: ey,
                    color: link_color,
                });

                // Draw midpoint gauge-connection dial showing A_i twist
                let mx = (x0 + x1) * 0.5;
                let my = (y0 + y1) * 0.5;
                let link_ang = state.lattice.link_angles[i];
                let dial_r = if is_sel { 8.5 } else { 6.0 };

                ctx.draw(&Circle {
                    x: mx,
                    y: my,
                    radius: dial_r,
                    color: link_color,
                });
                ctx.draw(&CanvasLine {
                    x1: mx,
                    y1: my,
                    x2: mx + dial_r * link_ang.cos(),
                    y2: my + dial_r * link_ang.sin(),
                    color: if is_sel { Color::White } else { Color::Cyan },
                });

                // Push label slightly outward from ring center
                let out_len = (mx * mx + my * my).sqrt().max(1.0);
                let lx = mx + (mx / out_len) * 14.0 - 10.0;
                let ly = my + (my / out_len) * 11.0;
                let tag = if is_sel {
                    format!(">A{i}:{:+.2}<", link_ang)
                } else {
                    format!("A{i}:{:+.2}", link_ang)
                };
                ctx.print(
                    lx,
                    ly,
                    Span::styled(
                        tag,
                        Style::default().fg(if is_sel {
                            Color::LightMagenta
                        } else {
                            Color::Magenta
                        }),
                    ),
                );
            }

            // 3. Animated Traveling Wavepacket Pulses (Clockwise & Counter-Clockwise arms)
            if state.lattice.wave_playing {
                let half = (n as f64) / 2.0;
                let progress = (state.lattice.wave_time * 1.1) % (half + 0.6);
                let arm_pos = progress.min(half);
                let seg = arm_pos.floor() as usize;
                let frac = arm_pos - (seg as f64);

                if seg < n / 2 {
                    // Clockwise pulse: 0 -> 1 -> 2 -> 3
                    let (ax0, ay0) = ring_site_pos(seg, n, ring_r);
                    let (ax1, ay1) = ring_site_pos((seg + 1) % n, n, ring_r);
                    ctx.draw(&Circle {
                        x: ax0 + (ax1 - ax0) * frac,
                        y: ay0 + (ay1 - ay0) * frac,
                        radius: 4.5,
                        color: Color::LightCyan,
                    });

                    // Counter-clockwise pulse: 0 -> 5 -> 4 -> 3
                    let ccw_from = (n - seg) % n;
                    let ccw_to = (n - seg - 1) % n;
                    let (bx0, by0) = ring_site_pos(ccw_from, n, ring_r);
                    let (bx1, by1) = ring_site_pos(ccw_to, n, ring_r);
                    ctx.draw(&Circle {
                        x: bx0 + (bx1 - bx0) * frac,
                        y: by0 + (by1 - by0) * frac,
                        radius: 4.5,
                        color: Color::LightCyan,
                    });
                }
            }

            // 3b. Parallel Transport Ghost Hand ([t] key)
            if let Some(anim) = state.transport {
                let i = anim.from_site % n;
                let next = (i + 1) % n;
                let (x0, y0) = ring_site_pos(i, n, ring_r);
                let (x1, y1) = ring_site_pos(next, n, ring_r);

                // Smooth ease-in-out position along the bridge
                let t = anim.progress.clamp(0.0, 1.0);
                let ease = t * t * (3.0 - 2.0 * t);
                let gx = x0 + (x1 - x0) * ease;
                let gy = y0 + (y1 - y0) * ease;

                // Apply link twist A_i smoothly as the ghost crosses the midpoint (t in 0.35..0.70)
                let twist_blend = ((t - 0.35) / 0.35).clamp(0.0, 1.0);
                let start_phase = state.lattice.site_phases[i];
                let link_twist = state.lattice.link_angles[i];
                // U_{i->i+1} transports psi_i forward by +A_i to compare with psi_{i+1}
                let ghost_angle = start_phase + twist_blend * link_twist;

                // Ghost circle + transported vector hand
                ctx.draw(&Circle {
                    x: gx,
                    y: gy,
                    radius: site_r - 3.0,
                    color: Color::LightCyan,
                });
                let hand_len = site_r - 3.5;
                ctx.draw(&CanvasLine {
                    x1: gx,
                    y1: gy,
                    x2: gx + hand_len * ghost_angle.cos(),
                    y2: gy + hand_len * ghost_angle.sin(),
                    color: Color::LightCyan,
                });

                // Upon arrival (t >= 0.75), show Green MATCH or Red MISMATCH ring at target site
                if t >= 0.75 {
                    let transported = Complex::from_polar(1.0, start_phase + link_twist);
                    let target = Complex::from_polar(1.0, state.lattice.site_phases[next]);
                    let err = transported.sub(target).norm_sq();
                    let (verdict_text, verdict_color) = if err < 0.02 {
                        ("MATCH!", Color::LightGreen)
                    } else {
                        ("MISMATCH!", Color::LightRed)
                    };

                    ctx.draw(&Circle {
                        x: x1,
                        y: y1,
                        radius: site_r + 5.0,
                        color: verdict_color,
                    });
                    ctx.print(
                        x1 - 12.0,
                        y1 + site_r + 12.0,
                        Span::styled(
                            verdict_text,
                            Style::default()
                                .fg(verdict_color)
                                .add_modifier(Modifier::BOLD),
                        ),
                    );
                }
            }

            // 4. Sites (S0..S5): Big Clock Faces + Wave Intensity Halos
            for i in 0..n {
                let (cx, cy) = ring_site_pos(i, n, ring_r);
                let is_sel = selected == Element::Site(i);
                let phase = state.lattice.site_phases[i];
                let intensity = probs[i];

                // Wave intensity halo around site (shows constructive vs destructive arrival!)
                if intensity > 0.08 {
                    let halo_color = if i == n / 2 {
                        if det > 0.65 {
                            Color::Green
                        } else if det < 0.2 {
                            Color::Red
                        } else {
                            Color::Yellow
                        }
                    } else {
                        Color::Cyan
                    };
                    ctx.draw(&Circle {
                        x: cx,
                        y: cy,
                        radius: site_r + 3.0 + 5.0 * intensity,
                        color: halo_color,
                    });
                }

                // Site circle border
                let site_color = if is_sel {
                    Color::LightYellow
                } else {
                    Color::Yellow
                };
                ctx.draw(&Circle {
                    x: cx,
                    y: cy,
                    radius: site_r,
                    color: site_color,
                });
                if is_sel {
                    ctx.draw(&Circle {
                        x: cx,
                        y: cy,
                        radius: site_r - 2.0,
                        color: Color::White,
                    });
                }

                // Clock hand vector inside the circle
                let hand_len = site_r - 2.5;
                ctx.draw(&CanvasLine {
                    x1: cx,
                    y1: cy,
                    x2: cx + hand_len * phase.cos(),
                    y2: cy + hand_len * phase.sin(),
                    color: if is_sel { Color::White } else { Color::LightYellow },
                });

                // Site label + wave intensity %
                let role = if i == 0 {
                    " IN"
                } else if i == n / 2 {
                    " DET"
                } else {
                    ""
                };
                let label = if is_sel {
                    format!(">[S{i}{role}] {:+.2}<", phase)
                } else {
                    format!("S{i}{role} {:+.2}", phase)
                };
                let lx = cx - 14.0;
                let ly = if cy >= 0.0 {
                    cy + site_r + 6.0
                } else {
                    cy - site_r - 9.0
                };
                ctx.print(
                    lx,
                    ly,
                    Span::styled(
                        label,
                        Style::default()
                            .fg(site_color)
                            .add_modifier(if is_sel {
                                Modifier::BOLD
                            } else {
                                Modifier::empty()
                            }),
                    ),
                );
            }
        });

    f.render_widget(canvas, sections[0]);

    // 5. Compact Side-by-Side Tension Bars
    let bar_cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
        .split(sections[1]);

    let max_e = 4.0 * n as f64;
    let naive = state.lattice.naive_tension();
    let cov = state.lattice.covariant_tension();

    let naive_bar = Gauge::default()
        .block(
            Block::default()
                .title(" Naive Tension (Fooled!) ")
                .borders(Borders::ALL),
        )
        .gauge_style(Style::default().fg(Color::Red))
        .ratio((naive / max_e).clamp(0.0, 1.0))
        .label(format!("{:.3}", naive));

    let cov_bar = Gauge::default()
        .block(
            Block::default()
                .title(" True Covariant Tension (Invariant!) ")
                .borders(Borders::ALL),
        )
        .gauge_style(Style::default().fg(Color::Green))
        .ratio((cov / max_e).clamp(0.0, 1.0))
        .label(format!("{:.3}", cov));

    f.render_widget(naive_bar, bar_cols[0]);
    f.render_widget(cov_bar, bar_cols[1]);

    // 6. Compact Flux & Detector Readout
    let regime_span = if det > 0.75 {
        Span::styled(
            "CONSTRUCTIVE (100% arrival)",
            Style::default()
                .fg(Color::Green)
                .add_modifier(Modifier::BOLD),
        )
    } else if det < 0.15 {
        Span::styled(
            "DESTRUCTIVE (Waves cancel at S3!)",
            Style::default()
                .fg(Color::Red)
                .add_modifier(Modifier::BOLD),
        )
    } else {
        Span::styled(
            "PARTIAL INTERFERENCE",
            Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
        )
    };

    let telemetry = Paragraph::new(Line::from(vec![
        Span::raw(" Flux Φ: "),
        Span::styled(
            format!("{:+.3} rad ({:.0}°)", flux, flux.to_degrees()),
            Style::default()
                .fg(Color::LightCyan)
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw("   |   Detector S3 = cos²(Φ/2): "),
        Span::styled(
            format!("{:>3.0}% ", det * 100.0),
            Style::default()
                .fg(Color::LightCyan)
                .add_modifier(Modifier::BOLD),
        ),
        regime_span,
    ]))
    .block(Block::default().borders(Borders::ALL));
    f.render_widget(telemetry, sections[2]);
}

// ============================================================================
// DIHEDRAL D4 FULL-CANVAS VISUALIZER (2D Square Tiles & Corner Tracking)
// ============================================================================
fn render_d4_lab_pane(f: &mut Frame, area: Rect, state: &UiState) {
    let sections = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Min(14),   // Large Braille Canvas
            Constraint::Length(3), // Side-by-side Naive vs Covariant mismatch bars
            Constraint::Length(3), // Holonomy readout
        ])
        .split(area);

    let ring = state.d4_ring;
    let n = ring.len();
    let selected = if state.cursor % 2 == 0 {
        Element::Site(state.cursor / 2)
    } else {
        Element::Link(state.cursor / 2)
    };

    let canvas = Canvas::default()
        .block(
            Block::default()
                .title(" Discrete D4 Square Ring — Watch Square Corners Rotate & Flip ")
                .borders(Borders::ALL),
        )
        .marker(Marker::Braille)
        .x_bounds([-115.0, 115.0])
        .y_bounds([-105.0, 105.0])
        .paint(|ctx| {
            let ring_r = 68.0;
            let half_box = 15.0;

            // 1. Links connecting squares around the circle
            for i in 0..n {
                let next = (i + 1) % n;
                let (x0, y0) = ring_site_pos(i, n, ring_r);
                let (x1, y1) = ring_site_pos(next, n, ring_r);
                let is_sel = selected == Element::Link(i);
                let color = if is_sel {
                    Color::LightMagenta
                } else {
                    Color::Magenta
                };

                ctx.draw(&CanvasLine {
                    x1: x0,
                    y1: y0,
                    x2: x1,
                    y2: y1,
                    color,
                });

                let mx = (x0 + x1) * 0.5;
                let my = (y0 + y1) * 0.5;
                let out_len = (mx * mx + my * my).sqrt().max(1.0);
                let lx = mx + (mx / out_len) * 14.0 - 11.0;
                let ly = my + (my / out_len) * 10.0;
                let u = ring.links[i];
                let lbl = if is_sel {
                    format!(">A{i}:{}<", u.label().trim())
                } else {
                    format!("A{i}:{}", u.label().trim())
                };
                ctx.print(
                    lx,
                    ly,
                    Span::styled(
                        lbl,
                        Style::default().fg(color).add_modifier(if is_sel {
                            Modifier::BOLD
                        } else {
                            Modifier::empty()
                        }),
                    ),
                );
            }

            // 2. Physical 2D Squares with Labeled Corners at Each Site
            for i in 0..n {
                let (cx, cy) = ring_site_pos(i, n, ring_r);
                let is_sel = selected == Element::Site(i);
                let s = ring.sites[i];
                let c = s.corners(); // [TL, TR, BL, BR]

                let border_color = if is_sel {
                    Color::LightYellow
                } else if s.flipped {
                    Color::LightCyan
                } else {
                    Color::Yellow
                };

                let l = cx - half_box;
                let r = cx + half_box;
                let t = cy + half_box;
                let b = cy - half_box;

                // Square outline
                ctx.draw(&CanvasLine { x1: l, y1: t, x2: r, y2: t, color: border_color });
                ctx.draw(&CanvasLine { x1: r, y1: t, x2: r, y2: b, color: border_color });
                ctx.draw(&CanvasLine { x1: r, y1: b, x2: l, y2: b, color: border_color });
                ctx.draw(&CanvasLine { x1: l, y1: b, x2: l, y2: t, color: border_color });

                // Diagonal slash when flipped so Front vs Flip is instantly obvious visually
                if s.flipped {
                    ctx.draw(&CanvasLine {
                        x1: l,
                        y1: b,
                        x2: r,
                        y2: t,
                        color: Color::DarkGray,
                    });
                }

                // Corner numbers [TL, TR, BL, BR]
                let num_style = Style::default()
                    .fg(Color::White)
                    .add_modifier(Modifier::BOLD);
                ctx.print(l + 3.0, t - 6.0, Span::styled(format!("{}", c[0]), num_style));
                ctx.print(r - 6.0, t - 6.0, Span::styled(format!("{}", c[1]), num_style));
                ctx.print(l + 3.0, b + 2.0, Span::styled(format!("{}", c[2]), num_style));
                ctx.print(r - 6.0, b + 2.0, Span::styled(format!("{}", c[3]), num_style));

                let tag = if is_sel {
                    format!(">[S{i}:{}]<", s.label().trim())
                } else {
                    format!("S{i}:{}", s.label().trim())
                };
                let ly = if cy >= 0.0 { t + 5.0 } else { b - 8.0 };
                ctx.print(
                    cx - 13.0,
                    ly,
                    Span::styled(
                        tag,
                        Style::default().fg(border_color).add_modifier(if is_sel {
                            Modifier::BOLD
                        } else {
                            Modifier::empty()
                        }),
                    ),
                );
            }

            // 3. Parallel Transport Ghost Square ([t] key)
            if let Some(anim) = state.transport {
                let i = anim.from_site % n;
                let next = (i + 1) % n;
                let (x0, y0) = ring_site_pos(i, n, ring_r);
                let (x1, y1) = ring_site_pos(next, n, ring_r);

                let t = anim.progress.clamp(0.0, 1.0);
                let ease = t * t * (3.0 - 2.0 * t);
                let gx = x0 + (x1 - x0) * ease;
                let gy = y0 + (y1 - y0) * ease;

                let shown_tile = if t < 0.5 {
                    ring.sites[i]
                } else {
                    ring.links[i].mul(ring.sites[i])
                };
                let gc = shown_tile.corners();
                let r_box = half_box - 2.5;

                let gl = gx - r_box;
                let gr = gx + r_box;
                let gt = gy + r_box;
                let gb = gy - r_box;

                ctx.draw(&CanvasLine { x1: gl, y1: gt, x2: gr, y2: gt, color: Color::LightCyan });
                ctx.draw(&CanvasLine { x1: gr, y1: gt, x2: gr, y2: gb, color: Color::LightCyan });
                ctx.draw(&CanvasLine { x1: gr, y1: gb, x2: gl, y2: gb, color: Color::LightCyan });
                ctx.draw(&CanvasLine { x1: gl, y1: gb, x2: gl, y2: gt, color: Color::LightCyan });

                let g_style = Style::default()
                    .fg(Color::LightCyan)
                    .add_modifier(Modifier::BOLD);
                ctx.print(gl + 2.0, gt - 5.0, Span::styled(format!("{}", gc[0]), g_style));
                ctx.print(gr - 5.0, gt - 5.0, Span::styled(format!("{}", gc[1]), g_style));
                ctx.print(gl + 2.0, gb + 1.0, Span::styled(format!("{}", gc[2]), g_style));
                ctx.print(gr - 5.0, gb + 1.0, Span::styled(format!("{}", gc[3]), g_style));

                if t >= 0.75 {
                    let mismatches = ring.links[i]
                        .mul(ring.sites[i])
                        .corner_mismatch(ring.sites[next]);
                    let (msg, col) = if mismatches == 0 {
                        ("0 CLASHES!", Color::LightGreen)
                    } else {
                        ("CLASH!", Color::LightRed)
                    };
                    ctx.print(
                        x1 - 14.0,
                        y1 + half_box + 12.0,
                        Span::styled(msg, Style::default().fg(col).add_modifier(Modifier::BOLD)),
                    );
                }
            }
        });

    f.render_widget(canvas, sections[0]);

    // 3. Compact Naive vs Covariant Corner Mismatch Bars
    let bar_cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
        .split(sections[1]);

    let max_m = (4 * n) as f64;
    let naive = ring.naive_mismatch();
    let cov = ring.covariant_mismatch();

    let naive_bar = Gauge::default()
        .block(
            Block::default()
                .title(" Naive Corner Clashes ")
                .borders(Borders::ALL),
        )
        .gauge_style(Style::default().fg(Color::Red))
        .ratio((naive as f64 / max_m).clamp(0.0, 1.0))
        .label(format!("{naive} / {}", 4 * n));

    let cov_bar = Gauge::default()
        .block(
            Block::default()
                .title(" True Covariant Clashes (Invariant!) ")
                .borders(Borders::ALL),
        )
        .gauge_style(Style::default().fg(Color::Green))
        .ratio((cov as f64 / max_m).clamp(0.0, 1.0))
        .label(format!("{cov} / {}", 4 * n));

    f.render_widget(naive_bar, bar_cols[0]);
    f.render_widget(cov_bar, bar_cols[1]);

    // 4. Compact Holonomy Readout
    let hol = ring.loop_holonomy();
    let hc = hol.corners();
    let hol_box = Paragraph::new(Line::from(vec![
        Span::raw(" Closed-Loop Holonomy W = A5·A4·A3·A2·A1·A0 = "),
        Span::styled(
            format!(
                "{}  (corners [{}{} / {}{}])",
                hol.label().trim(),
                hc[0],
                hc[1],
                hc[2],
                hc[3]
            ),
            Style::default()
                .fg(Color::LightCyan)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            "   |   R=Front, F=Flipped (diagonal slash)",
            Style::default().fg(Color::DarkGray),
        ),
    ]))
    .block(Block::default().borders(Borders::ALL));
    f.render_widget(hol_box, sections[2]);
}

// ============================================================================
// NON-ABELIAN SU(2) SPINOR FULL-CANVAS VISUALIZER (Bloch Vectors & 2x2 Links)
// ============================================================================
fn render_su2_lab_pane(f: &mut Frame, area: Rect, state: &UiState) {
    let sections = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Min(14),
            Constraint::Length(3),
            Constraint::Length(3),
        ])
        .split(area);

    let ring = state.su2_ring;
    let n = ring.len();
    let selected = if state.cursor % 2 == 0 {
        Element::Site(state.cursor / 2)
    } else {
        Element::Link(state.cursor / 2)
    };
    let hol = ring.loop_holonomy();
    let half_tr = hol.half_trace();

    let canvas = Canvas::default()
        .block(
            Block::default()
                .title(format!(
                    " SU(2) Spinor Ring — Active Generator: {} ([x] Switch Axis) ",
                    ring.axis_name()
                ))
                .borders(Borders::ALL),
        )
        .marker(Marker::Braille)
        .x_bounds([-115.0, 115.0])
        .y_bounds([-105.0, 105.0])
        .paint(|ctx| {
            let ring_r = 68.0;
            let site_r = 16.0;

            // 1. Central Non-Abelian Wilson Loop Core: (1/2) Tr(W) in [-1, +1]
            let tr_color = if half_tr > 0.85 {
                Color::Cyan
            } else if half_tr > -0.2 {
                Color::Yellow
            } else {
                Color::LightRed
            };
            ctx.draw(&Circle {
                x: 0.0,
                y: 0.0,
                radius: 17.0,
                color: tr_color,
            });
            ctx.print(
                -15.0,
                2.0,
                Span::styled(
                    "½Tr(W)",
                    Style::default()
                        .fg(tr_color)
                        .add_modifier(Modifier::BOLD),
                ),
            );
            ctx.print(
                -12.0,
                -6.0,
                Span::styled(
                    format!("{:+.2}", half_tr),
                    Style::default()
                        .fg(tr_color)
                        .add_modifier(Modifier::BOLD),
                ),
            );

            // 2. 2x2 Unitary Link Matrices (A0..A5)
            for i in 0..n {
                let next = (i + 1) % n;
                let (x0, y0) = ring_site_pos(i, n, ring_r);
                let (x1, y1) = ring_site_pos(next, n, ring_r);

                let dx = x1 - x0;
                let dy = y1 - y0;
                let dist = (dx * dx + dy * dy).sqrt().max(1.0);
                let ux = dx / dist;
                let uy = dy / dist;

                let is_sel = selected == Element::Link(i);
                let link_color = if is_sel {
                    Color::LightMagenta
                } else {
                    Color::Magenta
                };

                ctx.draw(&CanvasLine {
                    x1: x0 + ux * (site_r + 2.0),
                    y1: y0 + uy * (site_r + 2.0),
                    x2: x1 - ux * (site_r + 2.0),
                    y2: y1 - uy * (site_r + 2.0),
                    color: link_color,
                });

                let mx = (x0 + x1) * 0.5;
                let my = (y0 + y1) * 0.5;
                let (ax_lbl, ang) = ring.links[i].summary();
                let out_len = (mx * mx + my * my).sqrt().max(1.0);
                let lx = mx + (mx / out_len) * 14.0 - 13.0;
                let ly = my + (my / out_len) * 10.0;
                let tag = if is_sel {
                    format!(">A{i}:{} {:.0}°<", ax_lbl.trim(), ang.to_degrees())
                } else {
                    format!("A{i}:{} {:.0}°", ax_lbl.trim(), ang.to_degrees())
                };
                ctx.print(
                    lx,
                    ly,
                    Span::styled(
                        tag,
                        Style::default().fg(link_color).add_modifier(if is_sel {
                            Modifier::BOLD
                        } else {
                            Modifier::empty()
                        }),
                    ),
                );
            }

            // 3. Parallel Transport Ghost Spinor ([t] key)
            if let Some(anim) = state.transport {
                let i = anim.from_site % n;
                let next = (i + 1) % n;
                let (x0, y0) = ring_site_pos(i, n, ring_r);
                let (x1, y1) = ring_site_pos(next, n, ring_r);

                let t = anim.progress.clamp(0.0, 1.0);
                let ease = t * t * (3.0 - 2.0 * t);
                let gx = x0 + (x1 - x0) * ease;
                let gy = y0 + (y1 - y0) * ease;

                let shown_spinor = if t < 0.5 {
                    ring.sites[i]
                } else {
                    ring.links[i].act(ring.sites[i])
                };
                let (bx, _by, bz) = shown_spinor.bloch_vector();
                let hand_len = site_r - 3.5;

                ctx.draw(&Circle {
                    x: gx,
                    y: gy,
                    radius: site_r - 3.0,
                    color: Color::LightCyan,
                });
                ctx.draw(&CanvasLine {
                    x1: gx,
                    y1: gy,
                    x2: gx + hand_len * bx,
                    y2: gy + hand_len * bz,
                    color: Color::LightCyan,
                });

                if t >= 0.75 {
                    let transported = ring.links[i].act(ring.sites[i]);
                    let err = ring.sites[next].dist_sq(transported);
                    let (msg, col) = if err < 0.03 {
                        ("MATCH!", Color::LightGreen)
                    } else {
                        ("MISMATCH!", Color::LightRed)
                    };
                    ctx.draw(&Circle {
                        x: x1,
                        y: y1,
                        radius: site_r + 5.0,
                        color: col,
                    });
                    ctx.print(
                        x1 - 12.0,
                        y1 + site_r + 12.0,
                        Span::styled(msg, Style::default().fg(col).add_modifier(Modifier::BOLD)),
                    );
                }
            }

            // 4. Sites (S0..S5): 2-Component Spinor Bloch Projections (bx = <σ_x>, bz = <σ_z>)
            for i in 0..n {
                let (cx, cy) = ring_site_pos(i, n, ring_r);
                let is_sel = selected == Element::Site(i);
                let spinor = ring.sites[i];
                let (bx, by, bz) = spinor.bloch_vector();
                let p_up = spinor.up.norm_sq();

                let site_color = if is_sel {
                    Color::LightYellow
                } else {
                    Color::Yellow
                };
                ctx.draw(&Circle {
                    x: cx,
                    y: cy,
                    radius: site_r,
                    color: site_color,
                });
                if is_sel {
                    ctx.draw(&Circle {
                        x: cx,
                        y: cy,
                        radius: site_r - 2.0,
                        color: Color::White,
                    });
                }

                // Bloch arrow in (X, Z) plane; if arrow points mostly along ±Y, draw inner ring
                let hand_len = site_r - 2.5;
                let proj_len = (bx * bx + bz * bz).sqrt();
                if proj_len > 0.15 {
                    ctx.draw(&CanvasLine {
                        x1: cx,
                        y1: cy,
                        x2: cx + hand_len * bx,
                        y2: cy + hand_len * bz,
                        color: if is_sel { Color::White } else { Color::LightYellow },
                    });
                } else {
                    ctx.draw(&Circle {
                        x: cx,
                        y: cy,
                        radius: 4.5,
                        color: if by >= 0.0 { Color::Cyan } else { Color::Magenta },
                    });
                }

                let label = if is_sel {
                    format!(">[S{i}] ↑{:.0}%<", p_up * 100.0)
                } else {
                    format!("S{i} ↑{:.0}%", p_up * 100.0)
                };
                let lx = cx - 14.0;
                let ly = if cy >= 0.0 {
                    cy + site_r + 6.0
                } else {
                    cy - site_r - 9.0
                };
                ctx.print(
                    lx,
                    ly,
                    Span::styled(
                        label,
                        Style::default()
                            .fg(site_color)
                            .add_modifier(if is_sel {
                                Modifier::BOLD
                            } else {
                                Modifier::empty()
                            }),
                    ),
                );
            }
        });

    f.render_widget(canvas, sections[0]);

    // 5. Naive vs Covariant Spinor Tension Bars
    let bar_cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
        .split(sections[1]);

    let max_e = 4.0 * n as f64;
    let naive = ring.naive_tension();
    let cov = ring.covariant_tension();

    let naive_bar = Gauge::default()
        .block(
            Block::default()
                .title(" Naive Spinor Tension (Fooled!) ")
                .borders(Borders::ALL),
        )
        .gauge_style(Style::default().fg(Color::Red))
        .ratio((naive / max_e).clamp(0.0, 1.0))
        .label(format!("{:.3}", naive));

    let cov_bar = Gauge::default()
        .block(
            Block::default()
                .title(" True Covariant Tension (SU(2) Invariant!) ")
                .borders(Borders::ALL),
        )
        .gauge_style(Style::default().fg(Color::Green))
        .ratio((cov / max_e).clamp(0.0, 1.0))
        .label(format!("{:.3}", cov));

    f.render_widget(naive_bar, bar_cols[0]);
    f.render_widget(cov_bar, bar_cols[1]);

    // 6. Non-Abelian Wilson Loop Telemetry
    let (hol_lbl, hol_ang) = hol.summary();
    let telemetry = Paragraph::new(Line::from(vec![
        Span::raw(" Wilson Loop W = A5·A4·A3·A2·A1·A0 ≈ "),
        Span::styled(
            format!("{} ({:.0}°)", hol_lbl.trim(), hol_ang.to_degrees()),
            Style::default()
                .fg(Color::LightCyan)
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw("   |   Gauge-Invariant ½Tr(W) = "),
        Span::styled(
            format!("{:+.3}", half_tr),
            Style::default()
                .fg(Color::LightCyan)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            "  (+1 = I, -1 = -I spinor flip)",
            Style::default().fg(Color::DarkGray),
        ),
    ]))
    .block(Block::default().borders(Borders::ALL));
    f.render_widget(telemetry, sections[2]);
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

fn render_footer(f: &mut Frame, area: Rect, state: &UiState) {
    let pack = &state.packs[state.pack_idx];
    let footer_cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(40), Constraint::Percentage(60)])
        .split(area);

    let idx = state.cursor / 2;
    let is_site = state.cursor % 2 == 0;

    let inspector_line = match pack.mode {
        LatticeMode::U1 => {
            let n = state.lattice.len();
            let next = (idx + 1) % n;
            if is_site {
                let rad = state.lattice.site_phases[idx];
                let deg = rad.to_degrees();
                Line::from(vec![
                    Span::styled(
                        format!(" Site S{idx} "),
                        Style::default()
                            .fg(Color::Black)
                            .bg(Color::Yellow)
                            .add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(
                        format!(" {:+.2} rad ({:.0}°) ", rad, deg),
                        Style::default()
                            .fg(Color::LightYellow)
                            .add_modifier(Modifier::BOLD),
                    ),
                    Span::styled("• Matter phase", Style::default().fg(Color::DarkGray)),
                ])
            } else {
                let rad = state.lattice.link_angles[idx];
                let deg = rad.to_degrees();
                Line::from(vec![
                    Span::styled(
                        format!(" Link A{idx} "),
                        Style::default()
                            .fg(Color::Black)
                            .bg(Color::Magenta)
                            .add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(
                        format!(" {:+.2} rad ({:.0}°) ", rad, deg),
                        Style::default()
                            .fg(Color::LightMagenta)
                            .add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(
                        format!("• S{idx}→S{next} bridge"),
                        Style::default().fg(Color::DarkGray),
                    ),
                ])
            }
        }
        LatticeMode::D4 => {
            let n = state.d4_ring.len();
            let next = (idx + 1) % n;
            if is_site {
                let tile = state.d4_ring.sites[idx];
                let c = tile.corners();
                let face = if tile.flipped { "Flipped" } else { "Front" };
                Line::from(vec![
                    Span::styled(
                        format!(" Site S{idx} "),
                        Style::default()
                            .fg(Color::Black)
                            .bg(Color::Yellow)
                            .add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(
                        format!(" {} ({face}) ", tile.label().trim()),
                        Style::default()
                            .fg(Color::LightYellow)
                            .add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(
                        format!("• [{}{}/{}{}]", c[0], c[1], c[2], c[3]),
                        Style::default().fg(Color::DarkGray),
                    ),
                ])
            } else {
                let rule = state.d4_ring.links[idx];
                let face = if rule.flipped { "Rot+Flip" } else { "Pure Rot" };
                Line::from(vec![
                    Span::styled(
                        format!(" Link A{idx} "),
                        Style::default()
                            .fg(Color::Black)
                            .bg(Color::Magenta)
                            .add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(
                        format!(" {} ({face}) ", rule.label().trim()),
                        Style::default()
                            .fg(Color::LightMagenta)
                            .add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(
                        format!("• S{idx}→S{next} rule"),
                        Style::default().fg(Color::DarkGray),
                    ),
                ])
            }
        }
        LatticeMode::Su2 => {
            let n = state.su2_ring.len();
            let next = (idx + 1) % n;
            if is_site {
                let sp = state.su2_ring.sites[idx];
                let (bx, by, bz) = sp.bloch_vector();
                Line::from(vec![
                    Span::styled(
                        format!(" Site S{idx} "),
                        Style::default()
                            .fg(Color::Black)
                            .bg(Color::Yellow)
                            .add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(
                        format!(" ↑{:.0}% ↓{:.0}% ", sp.up.norm_sq() * 100.0, sp.down.norm_sq() * 100.0),
                        Style::default()
                            .fg(Color::LightYellow)
                            .add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(
                        format!("• Bloch ({:+.1},{:+.1},{:+.1})", bx, by, bz),
                        Style::default().fg(Color::DarkGray),
                    ),
                ])
            } else {
                let (lbl, ang) = state.su2_ring.links[idx].summary();
                Line::from(vec![
                    Span::styled(
                        format!(" Link A{idx} "),
                        Style::default()
                            .fg(Color::Black)
                            .bg(Color::Magenta)
                            .add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(
                        format!(" {} {:.0}° ", lbl.trim(), ang.to_degrees()),
                        Style::default()
                            .fg(Color::LightMagenta)
                            .add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(
                        format!("• S{idx}→S{next} 2×2 SU(2)"),
                        Style::default().fg(Color::DarkGray),
                    ),
                ])
            }
        }
    };

    let inspector = Paragraph::new(inspector_line)
        .block(Block::default().title(" Selected Inspector ").borders(Borders::ALL));
    let observation = Paragraph::new(format!(" {}", state.feedback))
        .block(Block::default().title(" Live Observation ").borders(Borders::ALL));

    f.render_widget(inspector, footer_cols[0]);
    f.render_widget(observation, footer_cols[1]);
}
