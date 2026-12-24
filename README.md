# Gauge Lab (`gauge_tui`)

An interactive terminal user interface (TUI) that builds intuition for **Gauge
Theory** from the ground up—starting with discrete square symmetries (D₄) and
progressing through continuous U(1) phases, covariant derivatives,
Aharonov–Bohm wavepacket interference, and Non-Abelian SU(2) spinor doublets.

## Quick Start

~~~bash
cargo run
~~~

If installed via `.rpm`:

~~~bash
gauge_tui
man gauge_tui
~~~

## Curriculum Overview

Lesson packs are loaded automatically from `./lessons/*.yml` (or `/usr/share/gauge_tui/lessons/*.yml` when installed system-wide) in alphabetical order:

1. **Pack 1 — Discrete Symmetry: Dihedral D₄ Squares (`lessons/00_dihedral_symmetry.yml`)**
   * Introduces local reference frames using physical square tiles (4 rotations × 2 reflections = 8 symmetries).
   * Demonstrates discrete corner matching, local relabeling invariance, non-Abelian operation order (`flip * rotate != rotate * flip`), and trapped loop holonomy.
2. **Pack 2 — U(1) Gauge Theory From Scratch (`lessons/01_u1_ring.yml`)**
   * Transitions from discrete tiles to continuous clock phases on a 6-site ring.
   * Contrasts global vs. local symmetry, introduces link gauge fields (\(A_i\)) as parallel-transport bridges, and shows how closed-loop magnetic flux (Φ) refuses to vanish.
3. **Pack 3 — Pure Gauge vs. Real Magnetic Fields (`lessons/02_pure_gauge_vs_flux.yml`)**
   * Distinguishes zero-flux "pure gauge" coordinate illusions from real physical magnetic fields.
   * Explores Dirac 2π flux quantization and live **Aharonov–Bohm constructive vs. destructive interference** (Φ = 0 vs. Φ = π).
4. **Pack 4 — Non-Abelian SU(2): 2-Component Spinors (`lessons/03_su2_spinors.yml`)**
   * Upgrades sites to 2-component complex spinor doublets \((\uparrow, \downarrow)^T\) projected onto the Bloch sphere and links to 2× 2 unitary rotation matrices \(U_i \in SU(2)\).
   * Demonstrates local SU(2) basis invariance, non-commuting Pauli generators (\(\sigma_x, \sigma_y, \sigma_z\)), gauge-invariant Wilson loop traces \(\frac{1}{2}\mathrm{Tr}(W)\), and the 360° spin-1/2 sign flip (W = -I).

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
| `↑` / `↓` or `k` / `j` | Rotate the selected Site or Link (`+90°`/`-90°` in D₄, `±0.25 rad` in U(1), `±26°` around active Pauli axis in SU(2)) |
| `t` | **Parallel Transport**: glide a ghost copy of `S_i` across link `A_i` and watch the gauge field transform it to compare with `S_{i+1}` |
| `g` | **Local Gauge Transform**: transform the selected Site AND update its two neighboring Links together (leaving physical tension, interference & Wilson traces invariant) |
| `f` | **Axial Gauge-Fix**: gauge away links `A0..A4` to identity, concentrating any physical loop holonomy onto `A5` |

### Mode-Specific Controls
| Key | Mode | Action |
| :--- | :--- | :--- |
| `x` | D₄ | Flip (reflect) the selected square tile over (`Front` \(\leftrightarrow\) `Flipped`) |
| `x` | SU(2) | Cycle the active Pauli rotation generator (`σ_x (X)` → `σ_y (Y)` → `σ_z (Z)`) |
| `Space` | U(1) | Play / pause the **Aharonov–Bohm wavepacket pulse** animation from `S0` to detector `S3` |
| `1` | U(1) | Set uniform flux Φ = 0.00 rad (**Constructive interference**, `100%` at `S3`) |
| `2` | U(1) | Set uniform flux Φ = π rad (**Destructive interference**, `0%` at `S3`) |

## Project Structure

~~~text
├── Cargo.toml
├── README.md
├── man/
│   └── gauge_tui.1                # Troff man page (installed to /usr/share/man/man1/)
├── lessons/
│   ├── 00_dihedral_symmetry.yml   # Pack 1: Finite D4 square group lessons
│   ├── 01_u1_ring.yml             # Pack 2: Continuous U(1) ring lessons
│   ├── 02_pure_gauge_vs_flux.yml  # Pack 3: Pure gauge, quantization & interference
│   └── 03_su2_spinors.yml         # Pack 4: Non-Abelian SU(2) spinor doublets
└── src/
    ├── main.rs                    # Terminal setup, 30 FPS event loop & keybindings
    ├── lesson.rs                  # Multi-pack YAML loader & `GaugeModel` factory
    ├── math.rs                    # Complex arithmetic & angle wrapping
    ├── models/
    │   ├── mod.rs                 # Unified `GaugeModel` trait & telemetry structs
    │   ├── dihedral.rs            # Dihedral D4 group math, corner tracking & holonomy
    │   ├── u1.rs                  # 1D U(1) ring physics, flux & wavepacket interference
    │   └── su2.rs                 # 2-component spinors, 2×2 SU(2) matrices & Wilson trace
    └── ui/
        ├── mod.rs                 # Ratatui split-pane layout, inspector & lesson menu
        └── ring_canvas.rs         # Shared Braille Canvas ring geometry & tension bars
~~~

## Authoring Custom Lessons

Drop any `.yml` file into `lessons/` (or `/usr/share/gauge_tui/lessons/`) and it will automatically appear in the `[m]` menu. Set `mode` to `d4`, `u1` (default), or `su2`:

~~~yaml
mode: su2 # "d4", "u1", or "su2"
title: "Custom Gauge Pack"
steps:
  - id: "unique_step_id"
    title: "1. Step Title"
    analogy: "Everyday intuition for the concept."
    concept: "How it maps to the sites, links, and meters on screen."
    task: "Actionable goal for the learner."
    initial_sites: [0, 0, 0, 0, 0, 0]
    initial_links: [0, 0, 0, 0, 0, 0]
    goal:
      type: observe
~~~

### Supported `goal.type` Conditions (`src/lesson.rs`)
* **Shared:**
  * `observe` — Exploratory step (marked complete immediately).
* **Dihedral D₄ (`mode: d4`):**
  * `d4_naive_mismatch_above` (`min`) — Naive corner clashes reach at least `min`.
  * `d4_covariant_zero_with_naive_above` (`min_naive`) — Covariant clashes equal `0` while naive clashes reach at least `min_naive`.
  * `d4_holonomy_non_trivial` — Links `A0..A_{N-2}` are `R0` (`IDENTITY`) while closed-loop holonomy W ≠ R0.
* **Abelian U(1) (`mode: u1`):**
  * `naive_tension_above` (`min`) — Naive tension reaches at least `min`.
  * `covariant_tension_below` (`max`) — Covariant tension drops to at most `max`.
  * `naive_breaks_covariant` (`min_diff`) — Naive and covariant tensions diverge by at least `min_diff`.
  * `flux_trapped_in_last_link` (`min_flux`) — Links `A0..A_{N-2}` are near zero while net flux Φ ≥ min\_flux.
  * `destructive_interference` (`max_detector`) — Detector `S3` intensity \(\cos^2(\Phi/2) \le \text{max\_detector}\).
* **Non-Abelian SU(2) (`mode: su2`):**
  * `su2_naive_breaks_covariant` (`min_diff`) — Naive and covariant spinor tensions diverge by at least `min_diff`.
  * `su2_covariant_below` (`max`) — Covariant spinor tension drops to at most `max`.
  * `su2_wilson_trace_below` (`max_half_trace`) — Gauge-invariant Wilson loop trace \(\frac{1}{2}\mathrm{Tr}(W) \le \text{max\_half\_trace}\).
