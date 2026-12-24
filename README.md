# Gauge Lab (Interactive Rust TUI)

A terminal-based interactive lab that builds intuition for **Gauge Theory**
from the ground up—starting with discrete square symmetries (D₄) and
progressing to continuous U(1) phases, covariant derivatives, magnetic flux
holonomy, and Aharonov–Bohm wavepacket interference.

## Quick Start

~~~bash
cargo run
~~~

## Curriculum Overview

Lesson packs are loaded automatically from `lessons/*.yml` in alphabetical order:

1. **Pack 1 — Discrete Symmetry: Dihedral D₄ Squares (`lessons/00_dihedral_symmetry.yml`)**
   * Introduces local reference frames using physical square tiles (4 rotations × 2 reflections = 8 symmetries).
   * Demonstrates discrete corner matching, local relabeling invariance, non-Abelian operation order (`flip * rotate != rotate * flip`), and trapped loop holonomy.
2. **Pack 2 — U(1) Gauge Theory From Scratch (`lessons/01_u1_ring.yml`)**
   * Transitions from discrete tiles to continuous clock phases on a 6-site ring.
   * Contrasts global vs. local symmetry, introduces link gauge fields (\(A_i\)) as parallel-transport bridges, and shows how closed-loop magnetic flux (Φ) refuses to vanish.
3. **Pack 3 — Pure Gauge vs. Real Magnetic Fields (`lessons/02_pure_gauge_vs_flux.yml`)**
   * Distinguishes zero-flux "pure gauge" coordinate illusions from real physical magnetic fields.
   * Explores Dirac 2π flux quantization and live **Aharonov–Bohm constructive vs. destructive interference** (Φ = 0 vs. Φ = π).

## Controls

### Navigation & Lesson Menu
| Key | Action |
| :--- | :--- |
| `m` | Open / close the **Lesson Selector Menu** (tracks completed `[✓]` steps) |
| `n` / `p` | Next / Previous lesson step (automatically advances across packs) |
| `r` | Reset the current lesson step |
| `←` / `→` or `h` / `l` | Move cursor between **Sites** (`S_i`, yellow) and **Links** (`A_i`, magenta) |
| `q` or `Esc` | Quit |

### Lab Bench Actions (All Modes)
| Key | Action |
| :--- | :--- |
| `↑` / `↓` or `k` / `j` | Rotate the selected Site or Link (`+0.25`/`-0.25 rad` in U(1), `+90°`/`-90°` in D₄) |
| `t` | **Parallel Transport**: glide a ghost copy of `S_i` across link `A_i` and watch the gauge field twist it to compare with `S_{i+1}` |
| `g` | **Local Gauge Transform**: transform the selected Site AND update its two neighboring Links together (leaving physical tension & interference invariant) |
| `f` | **Axial Gauge-Fix**: gauge away links `A0..A4` to identity, concentrating any physical loop holonomy onto `A5` |

### Mode-Specific Controls
| Key | Mode | Action |
| :--- | :--- | :--- |
| `x` | D₄ | Flip (reflect) the selected square tile over (`Front` \(\leftrightarrow\) `Flipped`) |
| `Space` | U(1) | Play / pause the **Aharonov–Bohm wavepacket pulse** animation from `S0` to detector `S3` |
| `1` | U(1) | Set uniform flux Φ = 0.00 rad (**Constructive interference**, `100%` at `S3`) |
| `2` | U(1) | Set uniform flux Φ = π rad (**Destructive interference**, `0%` at `S3`) |

## Project Structure

~~~text
├── Cargo.toml
├── README.md
├── lessons/
│   ├── 00_dihedral_symmetry.yml   # Pack 1: Finite D4 square group lessons
│   ├── 01_u1_ring.yml             # Pack 2: Continuous U(1) ring lessons
│   └── 02_pure_gauge_vs_flux.yml  # Pack 3: Pure gauge, quantization & interference
└── src/
    ├── main.rs                    # Terminal setup, 30 FPS event loop & keybindings
    ├── dihedral.rs                # Dihedral D4 group math, corner tracking & holonomy
    ├── lattice.rs                 # 1D U(1) ring physics, flux & wavepacket interference
    ├── lesson.rs                  # Multi-pack YAML loader & goal condition evaluators
    ├── math.rs                    # Complex arithmetic & angle wrapping
    └── ui.rs                      # Ratatui Braille Canvas renderer, inspector & menu
~~~

## Authoring Custom Lessons

Drop any `.yml` file into `lessons/` and it will automatically appear in the `[m]` menu. Set `mode: d4` for discrete square tiles or omit `mode` (defaults to `u1`) for continuous phase clocks:

~~~yaml
mode: u1 # or "d4"
title: "Custom Gauge Pack"
steps:
  - id: "unique_step_id"
    title: "1. Step Title"
    analogy: "Everyday intuition for the concept."
    concept: "How it maps to the sites, links, and meters on screen."
    task: "Actionable goal for the learner."
    initial_sites: [0.0, 0.0, 0.0, 0.0, 0.0, 0.0]
    initial_links: [0.0, 0.0, 0.0, 0.0, 0.0, 0.0]
    goal:
      type: observe
~~~

Supported `goal.type` conditions in `src/lesson.rs`:
* `observe` — Exploratory step (marked complete immediately).
* `naive_tension_above` (`min`) — U(1) naive tension reaches at least `min`.
* `covariant_tension_below` (`max`) — U(1) covariant tension drops to at most `max`.
* `naive_breaks_covariant` (`min_diff`) — U(1) naive and covariant tensions diverge by at least `min_diff`.
* `flux_trapped_in_last_link` (`min_flux`) — Links `A0..A_{N-2}` are near zero while net flux Φ ≥ min\_flux.
* `destructive_interference` (`max_detector`) — Detector `S3` intensity \(\cos^2(\Phi/2) \le \text{max\_detector}\).
* `d4_naive_mismatch_above` (`min`) — D₄ naive corner clashes reach at least `min`.
* `d4_covariant_zero_with_naive_above` (`min_naive`) — D₄ covariant clashes equal `0` while naive clashes reach at least `min_naive`.
* `d4_holonomy_non_trivial` — D₄ links `A0..A_{N-2}` are `R0` (`IDENTITY`) while closed-loop holonomy W ≠ R0.
