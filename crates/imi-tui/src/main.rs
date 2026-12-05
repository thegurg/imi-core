//! # imi-tui — Terminal UI for imi-core
//!
//! Three views: Modules (browser + doctor), Report (findings viewer),
//! Config (profile + target selection).

use anyhow::Result;
use clap::Parser;
use crossterm::event::{self, Event, KeyCode, KeyEventKind};
use crossterm::execute;
use crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};
use imi_kernel::{discover_modules, run_scan, ScanOptions, ScanReport};
use ratatui::backend::CrosstermBackend;
use ratatui::layout::{Constraint, Direction, Layout};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, List, ListItem, Paragraph, Wrap};
use ratatui::Frame;
use ratatui::Terminal;
use std::io::{self, stdout};
use std::path::PathBuf;
use std::time::Duration;

#[derive(Parser)]
#[command(name = "imi-tui", about = "Terminal UI for imi-core")]
struct Args {
    #[arg(long, default_value = "modules")]
    modules_dir: PathBuf,
    #[arg(long, default_value = "profiles")]
    profiles_dir: PathBuf,
}

#[derive(Clone, Copy, PartialEq)]
enum View {
    Modules,
    Report,
    Config,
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
    report_selected: usize,
    message: String,
    doctor_output: String,
    modules_dir: PathBuf,
    profiles_dir: PathBuf,
    profiles: Vec<PathBuf>,
    profile_index: usize,
    target: String,
    input_mode: bool,
    last_report: Option<ScanReport>,
    view: View,
    running: bool,
}

impl App {
    fn new(args: &Args) -> Result<Self> {
        let rows = load_rows(&args.modules_dir)?;
        let profiles = load_profiles(&args.profiles_dir);
        Ok(Self {
            rows,
            selected: 0,
            report_selected: 0,
            message:
                "Tab: views · j/k: move · Enter: doctor/select · s: scan · r: refresh · q: quit"
                    .into(),
            doctor_output: "No doctor check run yet.".into(),
            modules_dir: args.modules_dir.clone(),
            profiles_dir: args.profiles_dir.clone(),
            profiles,
            profile_index: 0,
            target: String::new(),
            input_mode: false,
            last_report: None,
            view: View::Modules,
            running: true,
        })
    }

    fn current_profile(&self) -> Option<&PathBuf> {
        self.profiles.get(self.profile_index)
    }

    fn refresh(&mut self) {
        match load_rows(&self.modules_dir) {
            Ok(rows) => {
                self.rows = rows;
                self.selected = self.selected.min(self.rows.len().saturating_sub(1));
                self.profiles = load_profiles(&self.profiles_dir);
                self.profile_index = self
                    .profile_index
                    .min(self.profiles.len().saturating_sub(1));
                self.message = format!(
                    "Refreshed: {} module(s), {} profile(s)",
                    self.rows.len(),
                    self.profiles.len()
                );
            }
            Err(e) => self.message = format!("Refresh failed: {e}"),
        }
    }

    fn doctor_selected(&mut self) {
        if let Some(row) = self.rows.get(self.selected) {
            match imi_doctor::DoctorResult::by_id(&self.modules_dir, &row.id) {
                Ok(result) => {
                    let passed = result.checks.iter().filter(|c| c.passed).count();
                    self.doctor_output = format!(
                        "Doctor {}: {}/{} checks passed — {}\n",
                        row.id,
                        passed,
                        result.checks.len(),
                        if result.overall_passed {
                            "HEALTHY"
                        } else {
                            "ISSUES"
                        }
                    );
                    for check in &result.checks {
                        self.doctor_output.push_str(&format!(
                            "  [{}] {} — {}\n",
                            if check.passed { "✓" } else { "✗" },
                            check.name,
                            check.details
                        ));
                    }
                    self.message = format!("Doctor check complete for {}", row.id);
                }
                Err(e) => self.message = format!("Doctor failed: {e}"),
            }
        }
    }

    fn scan(&mut self) {
        let profile = match self.current_profile() {
            Some(p) => p.clone(),
            None => {
                self.message = "No profile available".into();
                return;
            }
        };
        let target = if self.target.trim().is_empty() {
            None
        } else {
            Some(self.target.trim().to_string())
        };
        let opts = ScanOptions {
            profile_path: &profile,
            modules_dir: &self.modules_dir,
            target: target.as_deref(),
            flag_regex: None,
            audit_log_path: None,
        };
        match run_scan(opts) {
            Ok(report) => {
                self.message = format!(
                    "Scan done: {} modules, {} findings ({} errors) — Tab to Report view",
                    report.summary.total_modules,
                    report.summary.findings_total,
                    report.summary.error
                );
                self.last_report = Some(report);
                self.report_selected = 0;
                self.view = View::Report;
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

fn load_profiles(dir: &PathBuf) -> Vec<PathBuf> {
    let mut profiles = Vec::new();
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().map(|e| e == "toml").unwrap_or(false) {
                profiles.push(path);
            }
        }
    }
    profiles.sort();
    profiles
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
                    handle_key(app, key.code);
                }
            }
        }
    }
    Ok(())
}

fn handle_key(app: &mut App, code: KeyCode) {
    if app.input_mode {
        match code {
            KeyCode::Esc | KeyCode::Enter => {
                app.input_mode = false;
                app.message = "Target updated. Press s to scan.".into();
            }
            KeyCode::Backspace => {
                app.target.pop();
            }
            KeyCode::Char(c) => app.target.push(c),
            _ => {}
        }
        return;
    }

    match code {
        KeyCode::Char('q') => app.running = false,
        KeyCode::Esc => app.input_mode = false,
        KeyCode::Tab => {
            app.view = match app.view {
                View::Modules => View::Report,
                View::Report => View::Config,
                View::Config => View::Modules,
            };
        }
        KeyCode::Down | KeyCode::Char('j') => match app.view {
            View::Modules if !app.rows.is_empty() => {
                app.selected = (app.selected + 1) % app.rows.len();
            }
            View::Report if app.last_report.is_some() => {
                let count: usize = app
                    .last_report
                    .as_ref()
                    .unwrap()
                    .modules
                    .iter()
                    .map(|m| m.findings.len())
                    .sum();
                if count > 0 {
                    app.report_selected = (app.report_selected + 1) % count;
                }
            }
            _ => {}
        },
        KeyCode::Up | KeyCode::Char('k') => match app.view {
            View::Modules if !app.rows.is_empty() => {
                app.selected = app.selected.saturating_sub(1);
            }
            View::Report => {
                app.report_selected = app.report_selected.saturating_sub(1);
            }
            _ => {}
        },
        KeyCode::Enter => {
            if app.view == View::Modules {
                app.doctor_selected();
            }
        }
        KeyCode::Char('s') => app.scan(),
        KeyCode::Char('r') => app.refresh(),
        KeyCode::Char('t') if app.view == View::Config => {
            app.input_mode = true;
            app.message = "Editing target. Enter/Esc to finish.".into();
        }
        KeyCode::Left | KeyCode::Char('h') if app.view == View::Config => {
            if !app.profiles.is_empty() {
                app.profile_index = app.profile_index.saturating_sub(1);
            }
        }
        KeyCode::Right | KeyCode::Char('l') if app.view == View::Config => {
            if !app.profiles.is_empty() {
                app.profile_index = (app.profile_index + 1) % app.profiles.len();
            }
        }
        _ => {}
    }
}

fn draw(frame: &mut Frame, app: &App) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(5),
            Constraint::Length(3),
        ])
        .split(frame.area());

    let view_name = match app.view {
        View::Modules => "Modules",
        View::Report => "Report",
        View::Config => "Config",
    };
    let title = Paragraph::new(Line::from(vec![
        Span::styled(
            " imi-core ",
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw(format!("— {}  ", view_name)),
        Span::styled("Tab", Style::default().fg(Color::Yellow)),
        Span::raw(" switch view · "),
        Span::styled("q", Style::default().fg(Color::Yellow)),
        Span::raw(" quit"),
    ]))
    .block(Block::default().borders(Borders::ALL).title("Dashboard"));
    frame.render_widget(title, chunks[0]);

    match app.view {
        View::Modules => draw_modules(frame, chunks[1], app),
        View::Report => draw_report(frame, chunks[1], app),
        View::Config => draw_config(frame, chunks[1], app),
    }

    let footer = Paragraph::new(vec![
        Line::from(app.message.clone()),
        Line::from("j/k: move · Enter: doctor · s: scan · r: refresh · Tab: view · q: quit"),
    ])
    .block(Block::default().borders(Borders::ALL).title("Status"))
    .wrap(Wrap { trim: false });
    frame.render_widget(footer, chunks[2]);
}

fn draw_modules(frame: &mut Frame, area: ratatui::layout::Rect, app: &App) {
    let panes = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(55), Constraint::Percentage(45)])
        .split(area);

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
                    format!("{:<10}", row.kind),
                    Style::default().fg(Color::Green),
                ),
                Span::styled(
                    format!("{:<8}", row.language),
                    Style::default().fg(Color::Blue),
                ),
                Span::raw(row.description.clone()),
            ]))
            .style(style)
        })
        .collect();
    let list = List::new(items).block(Block::default().borders(Borders::ALL).title("Modules"));
    frame.render_widget(list, panes[0]);

    let detail = if let Some(row) = app.rows.get(app.selected) {
        vec![
            Line::from(Span::styled(
                row.id.clone(),
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
            )),
            Line::from(format!("type: {}", row.kind)),
            Line::from(format!("language: {}", row.language)),
            Line::from(format!("path: {}", row.path.display())),
            Line::from(""),
            Line::from(Span::styled(
                "Doctor output",
                Style::default().fg(Color::Yellow),
            )),
        ]
    } else {
        vec![Line::from("No modules discovered")]
    };
    let mut lines = detail;
    for line in app.doctor_output.lines().take(20) {
        lines.push(Line::from(line.to_string()));
    }
    let panel = Paragraph::new(lines)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title("Detail / Doctor"),
        )
        .wrap(Wrap { trim: false });
    frame.render_widget(panel, panes[1]);
}

fn draw_report(frame: &mut Frame, area: ratatui::layout::Rect, app: &App) {
    let Some(report) = &app.last_report else {
        let empty = Paragraph::new("No report yet. Press 's' in any view to run a scan.")
            .block(Block::default().borders(Borders::ALL).title("Report"))
            .wrap(Wrap { trim: true });
        frame.render_widget(empty, area);
        return;
    };

    let panes = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(60), Constraint::Percentage(40)])
        .split(area);

    let mut all = Vec::new();
    for module in &report.modules {
        for finding in &module.findings {
            all.push((module.module_id.clone(), finding.clone()));
        }
    }

    let items: Vec<ListItem> = all
        .iter()
        .enumerate()
        .map(|(i, (module, finding))| {
            let style = if i == app.report_selected {
                Style::default()
                    .fg(Color::Black)
                    .bg(Color::Cyan)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default()
            };
            ListItem::new(Line::from(vec![
                Span::styled(
                    format!(" {:<9}", severity_str(&finding.severity)),
                    severity_style(severity_str(&finding.severity)),
                ),
                Span::raw(format!(" {:<20} ", finding.id)),
                Span::raw(format!("{:<16} ", module)),
                Span::raw(finding.title.clone()),
            ]))
            .style(style)
        })
        .collect();
    let list = List::new(items).block(Block::default().borders(Borders::ALL).title(format!(
        "Findings ({}) · {}",
        all.len(),
        report.profile
    )));
    frame.render_widget(list, panes[0]);

    let detail = if let Some((_, finding)) = all.get(app.report_selected) {
        let mut lines = vec![
            Line::from(Span::styled(
                finding.title.clone(),
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
            )),
            Line::from(format!(
                "id: {}   severity: {}",
                finding.id,
                severity_str(&finding.severity)
            )),
        ];
        if let Some(desc) = &finding.description {
            lines.push(Line::from(desc.clone()));
        }
        if let Some(ev) = &finding.evidence {
            lines.push(Line::from(""));
            lines.push(Line::from(Span::styled(
                "Evidence",
                Style::default().fg(Color::Yellow),
            )));
            if let Some(path) = &ev.path {
                lines.push(Line::from(format!("  path: {path}")));
            }
            if let Some(obs) = &ev.observed {
                lines.push(Line::from(format!("  observed: {obs}")));
            }
        }
        if let Some(expected) = &finding.expected {
            lines.push(Line::from(format!("expected: {expected}")));
        }
        if let Some(actual) = &finding.actual {
            lines.push(Line::from(format!("actual: {actual}")));
        }
        if let Some(rec) = &finding.recommendation {
            lines.push(Line::from(""));
            lines.push(Line::from(Span::styled(
                "Recommendation",
                Style::default().fg(Color::Green),
            )));
            lines.push(Line::from(rec.clone()));
        }
        lines
    } else {
        vec![Line::from("Select a finding with j/k")]
    };
    let panel = Paragraph::new(detail)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title("Finding detail"),
        )
        .wrap(Wrap { trim: false });
    frame.render_widget(panel, panes[1]);
}

fn severity_str(sev: &imi_module_api::Severity) -> &'static str {
    match sev {
        imi_module_api::Severity::Info => "info",
        imi_module_api::Severity::Low => "low",
        imi_module_api::Severity::Medium => "medium",
        imi_module_api::Severity::High => "high",
        imi_module_api::Severity::Critical => "critical",
    }
}

fn severity_style(sev: &str) -> Style {
    match sev {
        "critical" => Style::default().fg(Color::Red).add_modifier(Modifier::BOLD),
        "high" => Style::default()
            .fg(Color::LightRed)
            .add_modifier(Modifier::BOLD),
        "medium" => Style::default().fg(Color::Yellow),
        "low" => Style::default().fg(Color::Green),
        _ => Style::default().fg(Color::Blue),
    }
}

fn draw_config(frame: &mut Frame, area: ratatui::layout::Rect, app: &App) {
    let profile = app
        .current_profile()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| "none".to_string());
    let lines = vec![
        Line::from(Span::styled(
            "Scan configuration",
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
        Line::from(format!("Profile  (←/→ or h/l): {}", profile)),
        Line::from(""),
        Line::from(format!(
            "Target   (t to edit):    {}",
            if app.target.is_empty() {
                "<none>"
            } else {
                &app.target
            }
        )),
        Line::from(""),
        Line::from("Keys: ←/→ select profile · t edit target · s run scan"),
        Line::from(""),
        Line::from(format!("Available profiles: {}", app.profiles.len())),
    ];
    let panel = Paragraph::new(lines)
        .block(Block::default().borders(Borders::ALL).title("Config"))
        .wrap(Wrap { trim: false });
    frame.render_widget(panel, area);
}
