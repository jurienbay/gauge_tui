# Gauge Lab (`gauge_tui`)

An interactive terminal user interface (TUI) that builds intuition for **Gauge
Theory** from the ground up—starting with finite triangle symmetries (D₃) and
square tiles (D₄), and progressing through continuous U(1) phases, covariant
derivatives, Aharonov–Bohm wavepacket interference, and Non-Abelian SU(2)
spinor doublets.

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

1. **Pack 1 — Group Theory From Zero: Triangle Symmetries (D₃) (`lessons/00a_triangle_group.yml`)**
   * Starts on a single uncluttered equilateral triangle to teach **generators** (r = +120° rotation, s = flip), **closure**, **identity** (R0), and **inverses**.
   * Expands to two side-by-side triangles to prove r ⋅ s ≠ s ⋅ r (D₃ is the smallest non-Abelian group), then connects 6 triangles in a ring with group bridges.
2. **Pack 2 — Discrete Symmetry: Dihedral D₄ Squares (`lessons/00b_dihedral_symmetry.yml`)**
   * Explores the 8 symmetries of a square (4 rotations × 2 reflections), discrete corner matching, local relabeling invariance (`[g]`), and trapped closed-loop holonomy (`[f]`).
3. **Pack 3 — U(1) Gauge Theory From Scratch (`lessons/01_u1_ring.yml`)**
   * Transitions from discrete tiles to continuous clock phases on a 6-site ring.
   * Contrasts global vs. local symmetry, introduces link gauge fields (\(A_i\)) as parallel-transport bridges, and shows how closed-loop magnetic flux (Φ) refuses to vanish.
4. **Pack 4 — Pure Gauge vs. Real Magnetic Fields (`lessons/02_pure_gauge_vs_flux.yml`)**
   * Distinguishes zero-flux "pure gauge" coordinate illusions from real physical magnetic fields.
   * Explores Dirac 2π flux quantization and live **Aharonov–Bohm constructive vs. destructive interference** (Φ = 0 vs. Φ = π).
5. **Pack 5 — Non-Abelian SU(2): 2-Component Spinors (`lessons/03_su2_spinors.yml`)**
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

### Lab Bench Actions
| Key | Action |
| :--- | :--- |
| `↑` / `↓` or `k` / `j` | Apply rotation generator to selected Site or Link (`±120°` in D₃, `±90°` in D₄, `±0.25 rad` in U(1), `±26°` around active Pauli axis in SU(2)) |
| `t` | **Parallel Transport**: glide a ghost copy of `S_i` across link `A_i` and watch the gauge field transform it to compare with `S_{i+1}` |
| `g` | **Local Gauge Transform**: transform the selected Site AND update its two neighboring Links together (leaving physical tension, interference & Wilson traces invariant) |
| `f` | **Axial Gauge-Fix**: gauge away links `A0..A4` to identity, concentrating any physical loop holonomy onto `A5` |

### Mode-Specific Controls
| Key | Mode | Action |
| :--- | :--- | :--- |
| `x` | D₃ / D₄ | Apply reflection generator s (flip selected triangle or square between `Front` and `Flipped`) |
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
│   ├── 00a_triangle_group.yml     # Pack 1: Group theory basics with D3 triangles
│   ├── 00b_dihedral_symmetry.yml  # Pack 2: Finite D4 square gauge ring
│   ├── 01_u1_ring.yml             # Pack 3: Continuous U(1) phase ring
│   ├── 02_pure_gauge_vs_flux.yml  # Pack 4: Pure gauge, quantization & interference
│   └── 03_su2_spinors.yml         # Pack 5: Non-Abelian SU(2) spinor doublets
└── src/
    ├── main.rs                    # Terminal setup, 30 FPS event loop & keybindings
    ├── lesson.rs                  # Multi-pack YAML loader & `GaugeModel` factory
    ├── math.rs                    # Complex arithmetic & angle wrapping
    ├── models/
    │   ├── mod.rs                 # Unified `GaugeModel` trait & telemetry structs
    │   ├── d3.rs                  # Dihedral D3 triangle group (1-, 2-, and N-site views)
    │   ├── dihedral.rs            # Dihedral D4 square group math & holonomy
    │   ├── u1.rs                  # 1D U(1) ring physics, flux & wavepacket interference
    │   └── su2.rs                 # 2-component spinors, 2×2 SU(2) matrices & Wilson trace
    └── ui/
        ├── mod.rs                 # Ratatui split-pane layout, inspector & lesson menu
        └── ring_canvas.rs         # Shared Braille Canvas ring geometry & tension bars
~~~

## Authoring Custom Lessons

Drop any `.yml` file into `lessons/` (or `/usr/share/gauge_tui/lessons/`) and it will automatically appear in the `[m]` menu. Set `mode` to `d3`, `d4`, `u1` (default), or `su2`:

~~~yaml
mode: d3 # "d3", "d4", "u1", or "su2"
title: "Custom Gauge Pack"
steps:
  - id: "unique_step_id"
    title: "1. Step Title"
    analogy: "Everyday intuition for the concept."
    concept: "How it maps to the sites, links, and meters on screen."
    task: "Actionable goal for the learner."
    initial_sites: [0] # 1 site = solo sandbox, 2 = side-by-side, 3+ = closed ring
    initial_links: []
    goal:
      type: observe
~~~

### Supported `goal.type` Conditions (`src/lesson.rs`)
* **Shared:**
  * `observe` — Exploratory step (marked complete immediately).
* **Triangle Group D₃ (`mode: d3`):**
  * `d3_site_equals` (`site`, `code`) — Site `site` matches encoded D₃ state `code` (`0..=5`).
  * `d3_pair_distinct` — Sites `S0` and `S1` are both flipped and in distinct orientations (r⋅ s ≠ s⋅ r).
  * `d3_naive_mismatch_above` (`min`) — Naive vertex clashes reach at least `min`.
  * `d3_covariant_zero_with_naive_above` (`min_naive`) — Covariant clashes equal `0` while naive clashes reach at least `min_naive`.
  * `d3_holonomy_non_trivial` — Links `A0..A_{N-2}` are `R0` (`IDENTITY`) while closed-loop holonomy W ≠ R0.
* **Square Group D₄ (`mode: d4`):**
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
