//! # imi-tui — Terminal UI for imi-core
//!
//! Interactive browser for discovered modules with doctor and scan actions.

use anyhow::Result;
use clap::Parser;
use crossterm::event::{self, Event, KeyCode, KeyEventKind};
use crossterm::execute;
use crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};
use imi_kernel::discover_modules;
use ratatui::backend::CrosstermBackend;
use ratatui::layout::{Constraint, Direction, Layout};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, List, ListItem, Paragraph, Wrap};
use ratatui::Terminal;
use std::io::{self, stdout};
use std::path::PathBuf;
use std::time::Duration;

#[derive(Parser)]
#[command(name = "imi-tui", about = "Terminal UI for imi-core")]
struct Args {
    #[arg(long, default_value = "modules")]
    modules_dir: PathBuf,
    #[arg(long, default_value = "profiles/desktop-baseline.toml")]
    profile: PathBuf,
}

struct ModuleRow {
    id: String,
    kind: String,
    language: String,
    description: String,
    path: PathBuf,
}

struct App {
    rows: Vec<ModuleRow>,
    selected: usize,
    message: String,
    modules_dir: PathBuf,
    profile: PathBuf,
    running: bool,
}

impl App {
    fn new(args: &Args) -> Result<Self> {
        let rows = load_rows(&args.modules_dir)?;
        Ok(Self {
            rows,
            selected: 0,
            message: "Ready. ↑/↓ select, Enter doctor, s scan, r refresh, q quit".into(),
            modules_dir: args.modules_dir.clone(),
            profile: args.profile.clone(),
            running: true,
        })
    }

    fn refresh(&mut self) {
        match load_rows(&self.modules_dir) {
            Ok(rows) => {
                self.rows = rows;
                self.selected = self.selected.min(self.rows.len().saturating_sub(1));
                self.message = format!("Refreshed: {} module(s)", self.rows.len());
            }
            Err(e) => self.message = format!("Refresh failed: {e}"),
        }
    }

    fn doctor_selected(&mut self) {
        if let Some(row) = self.rows.get(self.selected) {
            match imi_doctor::DoctorResult::by_id(&self.modules_dir, &row.id) {
                Ok(result) => {
                    let passed = result.checks.iter().filter(|c| c.passed).count();
                    self.message = format!(
                        "Doctor {}: {}/{} checks passed — {}",
                        row.id,
                        passed,
                        result.checks.len(),
                        if result.overall_passed {
                            "HEALTHY"
                        } else {
                            "ISSUES"
                        }
                    );
                }
                Err(e) => self.message = format!("Doctor failed: {e}"),
            }
        }
    }

    fn scan(&mut self) {
        let opts = imi_kernel::ScanOptions {
            profile_path: &self.profile,
            modules_dir: &self.modules_dir,
            target: None,
            flag_regex: None,
            audit_log_path: None,
        };
        match imi_kernel::run_scan(opts) {
            Ok(report) => {
                self.message = format!(
                    "Scan done: {} modules, {} findings ({} errors)",
                    report.summary.total_modules,
                    report.summary.findings_total,
                    report.summary.error
                );
            }
            Err(e) => self.message = format!("Scan failed: {e}"),
        }
    }
}

fn load_rows(modules_dir: &PathBuf) -> Result<Vec<ModuleRow>> {
    let modules = discover_modules(modules_dir)?;
    Ok(modules
        .into_iter()
        .map(|m| ModuleRow {
            id: m.manifest.id.clone(),
            kind: format!("{:?}", m.manifest.module_type).to_lowercase(),
            language: m.manifest.language.clone(),
            description: m.manifest.description.clone(),
            path: m.module_dir,
        })
        .collect())
}

fn main() -> Result<()> {
    let args = Args::parse();
    let mut app = App::new(&args)?;

    enable_raw_mode()?;
    let mut stdout = stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let result = run_loop(&mut terminal, &mut app);

    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;

    result
}

fn run_loop(terminal: &mut Terminal<CrosstermBackend<io::Stdout>>, app: &mut App) -> Result<()> {
    while app.running {
        terminal.draw(|frame| draw(frame, app))?;

        if event::poll(Duration::from_millis(200))? {
            if let Event::Key(key) = event::read()? {
                if key.kind == KeyEventKind::Press {
                    match key.code {
                        KeyCode::Char('q') | KeyCode::Esc => app.running = false,
                        KeyCode::Down | KeyCode::Char('j') => {
                            if !app.rows.is_empty() {
                                app.selected = (app.selected + 1) % app.rows.len();
                            }
                        }
                        KeyCode::Up | KeyCode::Char('k') => {
                            if !app.rows.is_empty() {
                                app.selected = app.selected.saturating_sub(1);
                            }
                        }
                        KeyCode::Enter => app.doctor_selected(),
                        KeyCode::Char('s') => app.scan(),
                        KeyCode::Char('r') => app.refresh(),
                        _ => {}
                    }
                }
            }
        }
    }
    Ok(())
}

fn draw(frame: &mut ratatui::Frame, app: &App) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(5),
            Constraint::Length(3),
        ])
        .split(frame.area());

    let title = Paragraph::new(Line::from(vec![
        Span::styled(
            " imi-core ",
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw("— modular security kernel  "),
        Span::styled("q", Style::default().fg(Color::Yellow)),
        Span::raw(" quit"),
    ]))
    .block(Block::default().borders(Borders::ALL).title("Dashboard"));
    frame.render_widget(title, chunks[0]);

    let items: Vec<ListItem> = app
        .rows
        .iter()
        .enumerate()
        .map(|(i, row)| {
            let style = if i == app.selected {
                Style::default()
                    .fg(Color::Black)
                    .bg(Color::Cyan)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default()
            };
            ListItem::new(Line::from(vec![
                Span::raw(format!(" {:<24} ", row.id)),
                Span::styled(
                    format!("{:<10} ", row.kind),
                    Style::default().fg(Color::Green),
                ),
                Span::styled(
                    format!("{:<8} ", row.language),
                    Style::default().fg(Color::Blue),
                ),
                Span::raw(row.description.clone()),
            ]))
            .style(style)
        })
        .collect();

    let list = List::new(items)
        .block(Block::default().borders(Borders::ALL).title("Modules"))
        .highlight_style(Style::default().add_modifier(Modifier::REVERSED));
    frame.render_widget(list, chunks[1]);

    let detail = if let Some(row) = app.rows.get(app.selected) {
        format!("{} | path: {}", row.id, row.path.display())
    } else {
        "No modules discovered".to_string()
    };
    let footer = Paragraph::new(vec![Line::from(detail), Line::from(app.message.clone())])
        .block(Block::default().borders(Borders::ALL).title("Status"))
        .wrap(Wrap { trim: false });
    frame.render_widget(footer, chunks[2]);
}
