use crate::history::HistoryEntry;
use crate::safety::{ActionSpec, ConfirmationState};
use crate::ui::theme::{Theme, ThemeId};
use ratatui::Frame;
use ratatui::layout::{Alignment, Constraint, Direction, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, List, ListItem, ListState, Paragraph, Wrap};

pub fn centered_rect(percent_x: u16, percent_y: u16, area: Rect) -> Rect {
    let vertical = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage((100 - percent_y) / 2),
            Constraint::Percentage(percent_y),
            Constraint::Percentage((100 - percent_y) / 2),
        ])
        .split(area);

    Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage((100 - percent_x) / 2),
            Constraint::Percentage(percent_x),
            Constraint::Percentage((100 - percent_x) / 2),
        ])
        .split(vertical[1])[1]
}

fn clear_with_theme(frame: &mut Frame, area: Rect, theme: &Theme) {
    frame.render_widget(Clear, area);
    frame.render_widget(Block::default().style(theme.base()), area);
}

pub fn render_help_modal(
    frame: &mut Frame,
    area: Rect,
    read_only: bool,
    dry_run: bool,
    theme: &Theme,
) {
    let popup = centered_rect(68, 72, area);
    clear_with_theme(frame, popup, theme);

    let mode_desc = if dry_run {
        "DRY-RUN enabled: confirmation prompts are active, but mutating commands are never executed."
    } else if read_only {
        "READ-ONLY (default): all mutations are blocked. Relaunch with --dry-run to test confirmation prompts or --allow-write for live control."
    } else {
        "WRITE mode active: Mutating actions require 1x confirmation; Critical actions require 2x confirmation with exact target typing."
    };

    let lines = vec![
        Line::from(Span::styled(
            "ctlx — Unified Linux *ctl Manager",
            Style::default()
                .fg(theme.accent)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
        Line::from(vec![
            Span::styled("Mode: ", Style::default().add_modifier(Modifier::BOLD)),
            Span::raw(mode_desc),
        ]),
        Line::from(""),
        Line::from(Span::styled(
            "Global Keys",
            Style::default().add_modifier(Modifier::UNDERLINED),
        )),
        Line::from("  1-9,0 / Tab / Shift+Tab Switch between discovered *ctl modules"),
        Line::from("  j/k or ↑/↓, g/G         Navigate list"),
        Line::from("  /                       Filter current view (Esc clears)"),
        Line::from("  f                       Cycle filter preset (enabled/disabled/timers/...)"),
        Line::from("  r                       Refresh current module"),
        Line::from("  a                       Open actions menu (shows risk tier)"),
        Line::from("  H                       Change history & revert (last 10)"),
        Line::from("  t                       Open live color theme picker"),
        Line::from("  ?                       Toggle this help screen"),
        Line::from("  q                       Quit ctlx"),
        Line::from(""),
        Line::from(Span::styled(
            "Module Shortcuts",
            Style::default().add_modifier(Modifier::UNDERLINED),
        )),
        Line::from("  systemctl:  s = toggle --system/--user   l = jump to unit logs"),
        Line::from("  journalctl: p = cycle priority filter    u = clear unit filter"),
        Line::from("              [ / ] = previous / current boot"),
        Line::from(""),
        Line::from(Span::styled("Press Esc, q, or ? to close", theme.muted())),
    ];

    let widget = Paragraph::new(lines)
        .style(theme.base())
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(theme.border_focused())
                .title(" Help "),
        )
        .wrap(Wrap { trim: false });
    frame.render_widget(widget, popup);
}

pub fn render_theme_picker(
    frame: &mut Frame,
    area: Rect,
    selected: usize,
    theme: &Theme,
) {
    let popup = centered_rect(58, 56, area);
    clear_with_theme(frame, popup, theme);

    let items: Vec<ListItem> = ThemeId::ALL
        .iter()
        .map(|id| {
            let swatch = id.theme();
            ListItem::new(Line::from(vec![
                Span::styled("██ ", Style::default().fg(swatch.accent)),
                Span::styled("██ ", Style::default().fg(swatch.ok)),
                Span::styled("██ ", Style::default().fg(swatch.warn)),
                Span::styled("██  ", Style::default().fg(swatch.danger)),
                Span::styled(
                    format!("{:<26}", id.display_name()),
                    Style::default().add_modifier(Modifier::BOLD),
                ),
                Span::styled(format!("--theme {}", id.cli_name()), theme.muted()),
            ]))
        })
        .collect();

    let mut state = ListState::default();
    state.select(Some(selected.min(ThemeId::ALL.len() - 1)));

    let list = List::new(items)
        .style(theme.base())
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(theme.border_focused())
                .title(" Themes (live preview: j/k, Enter=Apply, Esc=Revert) "),
        )
        .highlight_style(theme.selected_row())
        .highlight_symbol("▸ ");
    frame.render_stateful_widget(list, popup, &mut state);
}

pub fn render_action_menu(
    frame: &mut Frame,
    area: Rect,
    title: &str,
    actions: &[ActionSpec],
    selected: usize,
    theme: &Theme,
) {
    let popup = centered_rect(72, 62, area);
    clear_with_theme(frame, popup, theme);

    let items: Vec<ListItem> = actions
        .iter()
        .map(|a| {
            let line = Line::from(vec![
                Span::styled(format!("[{:^8}] ", a.risk.badge()), theme.risk(a.risk)),
                Span::styled(
                    a.label.clone(),
                    Style::default().add_modifier(Modifier::BOLD),
                ),
                Span::raw("  — "),
                Span::styled(a.description.clone(), theme.muted()),
            ]);
            ListItem::new(line)
        })
        .collect();

    let mut state = ListState::default();
    if !actions.is_empty() {
        state.select(Some(selected.min(actions.len() - 1)));
    }

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(3), Constraint::Length(3)])
        .split(popup);

    let list = List::new(items)
        .style(theme.base())
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(theme.border_focused())
                .title(format!(" Actions: {title} ")),
        )
        .highlight_style(theme.selected_row())
        .highlight_symbol("▸ ");
    frame.render_stateful_widget(list, chunks[0], &mut state);

    let preview = actions
        .get(selected)
        .map(|a| a.preview_command())
        .unwrap_or_default();
    let preview_box = Paragraph::new(Line::from(vec![
        Span::styled("cmd: ", theme.muted()),
        Span::styled(preview, theme.cmd_preview()),
    ]))
    .style(theme.base())
    .block(
        Block::default()
            .borders(Borders::ALL)
            .border_style(theme.border())
            .title(" Enter = Select | Esc = Cancel "),
    );
    frame.render_widget(preview_box, chunks[1]);
}

pub fn render_confirm_modal(
    frame: &mut Frame,
    area: Rect,
    state: &ConfirmationState,
    dry_run: bool,
    theme: &Theme,
) {
    let popup = centered_rect(68, 44, area);
    clear_with_theme(frame, popup, theme);

    let dry_tag = if dry_run { " [DRY-RUN]" } else { "" };

    let (title, border_color, lines) = match state {
        ConfirmationState::Single { action } => (
            format!(" Confirm Mutating Action (1/1){dry_tag} "),
            theme.warn,
            vec![
                Line::from(Span::styled(
                    format!("Action: {}", action.label),
                    Style::default()
                        .fg(theme.warn)
                        .add_modifier(Modifier::BOLD),
                )),
                Line::from(action.description.clone()),
                Line::from(""),
                Line::from(vec![
                    Span::styled("Command: ", theme.muted()),
                    Span::styled(action.preview_command(), theme.cmd_preview()),
                ]),
                Line::from(""),
                Line::from(vec![
                    Span::styled("[y / Enter]", theme.key_hint()),
                    Span::raw(" Confirm   "),
                    Span::styled("[n / Esc]", theme.key_hint()),
                    Span::raw(" Cancel"),
                ]),
            ],
        ),
        ConfirmationState::DoubleStep1 { action } => (
            format!(" ⚠ Critical Action — Step 1 of 2{dry_tag} "),
            theme.danger,
            vec![
                Line::from(Span::styled(
                    "WARNING: This is a system-critical modification.",
                    Style::default()
                        .fg(theme.danger)
                        .add_modifier(Modifier::BOLD),
                )),
                Line::from(""),
                Line::from(format!("Action: {}", action.label)),
                Line::from(action.description.clone()),
                Line::from(""),
                Line::from(vec![
                    Span::styled("Command: ", theme.muted()),
                    Span::styled(action.preview_command(), theme.cmd_preview()),
                ]),
                Line::from(""),
                Line::from(vec![
                    Span::styled(
                        "[y / Enter]",
                        Style::default()
                            .fg(theme.danger)
                            .add_modifier(Modifier::BOLD),
                    ),
                    Span::raw(" Proceed to Step 2   "),
                    Span::styled("[n / Esc]", theme.key_hint()),
                    Span::raw(" Cancel"),
                ]),
            ],
        ),
        ConfirmationState::DoubleStep2 {
            action,
            typed,
            mismatch,
        } => {
            let mut body = vec![
                Line::from(Span::styled(
                    "FINAL CHECK: Type the exact target below to confirm.",
                    Style::default()
                        .fg(theme.danger)
                        .add_modifier(Modifier::BOLD),
                )),
                Line::from(""),
                Line::from(vec![
                    Span::raw("Target: "),
                    Span::styled(
                        action.target.clone(),
                        Style::default()
                            .fg(theme.warn)
                            .add_modifier(Modifier::BOLD),
                    ),
                ]),
                Line::from(vec![
                    Span::styled("Command: ", theme.muted()),
                    Span::styled(action.preview_command(), theme.cmd_preview()),
                ]),
                Line::from(""),
                Line::from(vec![
                    Span::raw("> "),
                    Span::styled(
                        format!("{typed}_"),
                        Style::default()
                            .fg(theme.fg)
                            .add_modifier(Modifier::BOLD),
                    ),
                ]),
            ];
            if *mismatch {
                body.push(Line::from(Span::styled(
                    "Input does not match target. Try again or press Esc to cancel.",
                    Style::default().fg(theme.danger),
                )));
            } else {
                body.push(Line::from(Span::styled(
                    "Enter = Confirm & Execute   Esc = Cancel",
                    theme.muted(),
                )));
            }
            (
                format!(" ⚠ Critical Action — Step 2 of 2{dry_tag} "),
                theme.danger,
                body,
            )
        }
    };

    let widget = Paragraph::new(lines)
        .style(theme.base())
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(border_color))
                .title(title)
                .title_alignment(Alignment::Left),
        )
        .wrap(Wrap { trim: false });
    frame.render_widget(widget, popup);
}

pub fn render_notice_modal(
    frame: &mut Frame,
    area: Rect,
    title: &str,
    body: &str,
    is_error: bool,
    theme: &Theme,
) {
    let popup = centered_rect(72, 55, area);
    clear_with_theme(frame, popup, theme);

    let color = if is_error { theme.danger } else { theme.ok };
    let mut lines: Vec<Line> = body.lines().map(|l| Line::from(l.to_string())).collect();
    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        "Press Enter or Esc to close",
        theme.muted(),
    )));

    let widget = Paragraph::new(lines)
        .style(theme.base())
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(color))
                .title(format!(" {title} ")),
        )
        .wrap(Wrap { trim: false });
    frame.render_widget(widget, popup);
}

pub fn render_input_modal(
    frame: &mut Frame,
    area: Rect,
    action: &ActionSpec,
    value: &str,
    empty_error: bool,
    theme: &Theme,
) {
    let popup = centered_rect(68, 42, area);
    clear_with_theme(frame, popup, theme);

    let (prompt, placeholder) = action
        .input
        .as_ref()
        .map(|i| (i.prompt.as_str(), i.placeholder.as_str()))
        .unwrap_or(("Input:", ""));

    let mut lines = vec![
        Line::from(vec![
            Span::styled(
                format!("[{}] ", action.risk.badge()),
                theme.risk(action.risk),
            ),
            Span::styled(
                action.label.clone(),
                Style::default().add_modifier(Modifier::BOLD),
            ),
        ]),
        Line::from(action.description.clone()),
        Line::from(""),
        Line::from(Span::styled(
            prompt.to_string(),
            Style::default()
                .fg(theme.warn)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(vec![
            Span::raw("> "),
            if value.is_empty() && !placeholder.is_empty() {
                Span::styled(format!("_  (e.g. {placeholder})"), theme.muted())
            } else {
                Span::styled(
                    format!("{value}_"),
                    Style::default()
                        .fg(theme.fg)
                        .add_modifier(Modifier::BOLD),
                )
            },
        ]),
        Line::from(""),
        Line::from(vec![
            Span::styled("Preview: ", theme.muted()),
            Span::styled(action.preview_with_input(value), theme.cmd_preview()),
        ]),
    ];

    if empty_error {
        lines.push(Line::from(""));
        lines.push(Line::from(Span::styled(
            "Input cannot be empty. Enter a value or press Esc to cancel.",
            Style::default().fg(theme.danger),
        )));
    } else {
        lines.push(Line::from(""));
        lines.push(Line::from(Span::styled(
            "Enter = Continue   Esc = Cancel",
            theme.muted(),
        )));
    }

    let widget = Paragraph::new(lines)
        .style(theme.base())
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(theme.border_focused())
                .title(" Action Input "),
        )
        .wrap(Wrap { trim: false });
    frame.render_widget(widget, popup);
}

pub fn render_elevate_modal(
    frame: &mut Frame,
    area: Rect,
    action: &ActionSpec,
    error_message: &str,
    theme: &Theme,
) {
    let popup = centered_rect(72, 46, area);
    clear_with_theme(frame, popup, theme);

    let sudo_cmd = format!("sudo {}", action.preview_command());
    let lines = vec![
        Line::from(Span::styled(
            "Elevated privileges are required for this command.",
            Style::default()
                .fg(theme.warn)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
        Line::from(vec![
            Span::styled("Error: ", theme.muted()),
            Span::styled(
                error_message
                    .lines()
                    .next()
                    .unwrap_or(error_message)
                    .to_string(),
                Style::default().fg(theme.danger),
            ),
        ]),
        Line::from(""),
        Line::from(vec![
            Span::styled("Elevated cmd: ", theme.muted()),
            Span::styled(sudo_cmd, theme.cmd_preview()),
        ]),
        Line::from(""),
        Line::from(Span::styled(
            "ctlx will temporarily pause the TUI so you can enter your sudo password safely.",
            theme.muted(),
        )),
        Line::from(""),
        Line::from(vec![
            Span::styled(
                "[y / Enter]",
                Style::default()
                    .fg(theme.warn)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw(" Retry with sudo   "),
            Span::styled("[n / Esc]", theme.key_hint()),
            Span::raw(" Cancel"),
        ]),
    ];

    let widget = Paragraph::new(lines)
        .style(theme.base())
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(theme.warn))
                .title(" Elevated Privileges Required "),
        )
        .wrap(Wrap { trim: false });
    frame.render_widget(widget, popup);
}

pub fn render_history_modal(
    frame: &mut Frame,
    area: Rect,
    entries: &[HistoryEntry],
    selected: usize,
    theme: &Theme,
) {
    let popup = centered_rect(78, 60, area);
    clear_with_theme(frame, popup, theme);

    if entries.is_empty() {
        let p = Paragraph::new(
            "No changes recorded yet.\n\nExecuted mutating/critical commands (and dry-run actions) appear here (up to the last 10) so you can inspect and revert them.",
        )
        .style(theme.muted())
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(theme.border_focused())
                .title(" Change History & Revert (0/10) "),
        )
        .wrap(Wrap { trim: false });
        frame.render_widget(p, popup);
        return;
    }

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(4), Constraint::Length(3)])
        .split(popup);

    let items: Vec<ListItem> = entries
        .iter()
        .map(|e| {
            let tag = if e.revert.is_some() {
                Span::styled("[REVERT] ", Style::default().fg(theme.ok).add_modifier(Modifier::BOLD))
            } else {
                Span::styled("[ LOG  ] ", theme.muted())
            };
            ListItem::new(Line::from(vec![
                tag,
                Span::styled(format!("{} ", e.formatted_time()), theme.muted()),
                Span::styled(format!("{:<12} ", e.module), Style::default().fg(theme.accent)),
                Span::raw(e.summary()),
            ]))
        })
        .collect();

    let mut state = ListState::default();
    state.select(Some(selected.min(entries.len() - 1)));

    let list = List::new(items)
        .style(theme.base())
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(theme.border_focused())
                .title(format!(
                    " Change History & Revert ({}/10) — Enter=Check & Revert | Esc=Close ",
                    entries.len()
                )),
        )
        .highlight_style(theme.selected_row())
        .highlight_symbol("▸ ");
    frame.render_stateful_widget(list, chunks[0], &mut state);

    let preview = entries
        .get(selected.min(entries.len() - 1))
        .map(|e| {
            if let Some(ref plan) = e.revert {
                format!(
                    "restore cmd: {} {}",
                    plan.program,
                    plan.args.join(" ")
                )
            } else {
                format!("executed: {}", e.executed_command)
            }
        })
        .unwrap_or_default();

    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(" ", theme.muted()),
            Span::styled(preview, theme.cmd_preview()),
        ]))
        .style(theme.base())
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(theme.border())
                .title(" Selected Entry "),
        ),
        chunks[1],
    );
}
