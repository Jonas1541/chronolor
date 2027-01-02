# Chronolor

Native GNOME habit-tracking calendar and minimalist task manager built in Rust with **Relm4**, **GTK4**, **Libadwaita**, and **SQLite**.

## Features

- **4-Category Daily Scoring**
  - **Physical** (green), **Intellectual** (blue), **Mild Negative** (yellow), and **Severe Negative** (red).
  - Click any card to add `+1` or use the corner `-1` button to adjust.
- **Progressive Quadrant Calendar (Day → Month → Year)**
  - Day tiles dynamically divide into 1 full block, 2 vertical columns, 2 top quadrants + bottom bar, or a 2×2 grid based on active categories.
  - Responsive 1:1 square scaling across window sizes with native `AdwNavigationView` zoom transitions.
  - Leap-year aware calendar engine powered by `jiff`.
- **Task Manager Integrated with Daily Scores**
  - Supports **one-time** and **recurring monthly** tasks with optional deadlines (automatically clamping day 29–31 on shorter months).
  - Completing a task atomically awards `+1` to its positive category (**Physical** or **Intellectual**) on the completion date and hides pending calendar markers.
  - Overdue tracking, LIFO monthly undo history, and temporary toast undo for both completions and deletions.
- **Local-First Persistence**
  - Embedded SQLite database (WAL mode, foreign keys, schema-level `CHECK` constraints) stored at `~/.local/share/chronolor/chronolor.db`.

## Keyboard & Mouse Shortcuts

| Shortcut             | Action                                                           |
| :------------------- | :--------------------------------------------------------------- |
| `Ctrl` + `←` / `→`   | Switch between **Calendar** and **Tasks** tabs                   |
| `Ctrl` + `↑` / `↓`   | Zoom in (`Year → Month → Day`) / Zoom out (`Day → Month → Year`) |
| `Ctrl` + Scroll      | Zoom in / out on the Calendar tab                                |
| `Alt` + `←` or `Esc` | Navigate back (zoom out)                                         |

## Architecture

Chronolor separates pure domain logic and SQLite persistence from the GTK4/Relm4 presentation layer using feature-based vertical slices:

```text
src/
├── main.rs        # Thin entry point: opens SQLite in XDG data dir and launches UI
├── lib.rs         # Library root (enables headless integration tests)
├── db.rs          # SQLite connection setup, WAL mode, and schema invariants
├── error.rs       # Typed application errors (thiserror)
├── shared.rs      # Shared domain primitives (Category, PositiveCategory, ScoreCount)
├── scores/        # Pure calendar grid, quadrant geometry, and day_scores repository
├── tasks/         # Task scheduling, overdue logic, calendar markers, and atomic completions
└── ui/            # Relm4 + Libadwaita views (Day, Month, Year, Tasks) and Cairo day tiles

```

## Building & Installing (Fedora Workstation)

### Prerequisites

```bash
sudo dnf install gtk4-devel libadwaita-devel pkg-config

```

### Run & Test

```bash
cargo test
cargo clippy --all-targets -- -D warnings
cargo run

```

### Local Installation (GNOME Shell Integration)

```bash
cargo build --release
install -Dm755 target/release/chronolor ~/.local/bin/chronolor
install -Dm644 data/icons/io.github.jonas1541.Chronolor.svg ~/.local/share/icons/hicolor/scalable/apps/io.github.jonas1541.Chronolor.svg
install -Dm644 data/io.github.jonas1541.Chronolor.desktop ~/.local/share/applications/io.github.jonas1541.Chronolor.desktop
gtk-update-icon-cache -f -t ~/.local/share/icons/hicolor
update-desktop-database ~/.local/share/applications

```

## License

Distributed under the [MIT License](LICENSE).
