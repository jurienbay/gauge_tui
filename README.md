# Gauge Lab (Interactive Rust TUI)

A terminal-based interactive lab that builds intuition for **Gauge Theory** from the ground up—using rotating clocks, bridge connections, and YAML-guided experiments.

## Quick Start

~~~bash
cargo run
~~~

## Controls

| Key | Action |
| :--- | :--- |
| `←` / `→` or `h` / `l` | Move cursor between **Sites** (`S_i`, yellow) and **Links** (`A_i`, magenta) |
| `↑` / `↓` or `k` / `j` | Rotate the selected Site clock or Link bridge angle |
| `g` | **Local Gauge Twist**: rotate the selected Site AND update its two neighboring Links together |
| `f` | **Axial Gauge-Fix**: zero out links `A0..A4` using local gauge twists (trapping net flux in `A5`) |
| `n` / `p` | Next / Previous lesson step |
| `r` | Reset the current lesson step |
| `q` or `Esc` | Quit |

## Project Structure

~~~text
├── Cargo.toml
├── README.md
├── lessons/
│   └── 01_u1_ring.yml   # YAML-defined analogies, concepts, tasks, and goal checks
└── src/
    ├── main.rs          # Terminal setup, event loop, and keyboard handling
    ├── lattice.rs       # 1D U(1) ring physics (covariant tension & Wilson loop flux)
    ├── lesson.rs        # Serde YAML loader and goal condition evaluators
    ├── math.rs          # Complex arithmetic, angle wrapping, and clock glyphs
    └── ui.rs            # Ratatui split-pane renderer (Lesson Guide + Lab Bench)
~~~

## Adding or Editing Lessons

Lessons live in `lessons/01_u1_ring.yml` and are loaded at startup. Each step follows this schema:

~~~yaml
title: "1D U(1) Lattice Gauge Theory"
steps:
  - id: "01"
    title: "Local Clocks"
    analogy: "Every town sets its own compass North."
    concept: "Sites hold matter phases; links translate angles between neighbors."
    task: "Select a site and press Up/Down to rotate its clock."
    initial_sites: [0.0, 0.0, 0.0, 0.0, 0.0, 0.0]
    initial_links: [0.0, 0.0, 0.0, 0.0, 0.0, 0.0]
    goal:
      type: observe
~~~

Supported `goal.type` conditions in `src/lesson.rs`:

* `observe` — Always marked complete for exploratory steps.
* `covariant_tension_below` (`max`) — Complete when true physical tension is at or below `max`.
* `naive_breaks_covariant` (`min_diff`) — Complete when naive and covariant tensions diverge by at least `min_diff`.
* `flux_trapped_in_last_link` (`min_flux`) — Complete when `A0..A_{N-2}` are near zero while net loop flux remains at least `min_flux`.
