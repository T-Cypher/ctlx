pub mod modal;
pub mod theme;

use crate::app::{App, Modal};
use crate::modules::{KvState, ModuleId};
use crate::ui::theme::Theme;
use ratatui::Frame;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Cell, Paragraph, Row, Table, TableState, Wrap};

pub fn render(frame: &mut Frame, app: &App) {
    let area = frame.area();
    let theme = app.theme_id.theme();

    // Paint root background so light/dark palettes render crisply across the full frame.
    frame.render_widget(Block::default().style(theme.base()), area);

    let root = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1), // header + module tabs
            Constraint::Length(1), // filter + metadata bar
            Constraint::Min(5),    // main split view
            Constraint::Length(1), // command preview bar
            Constraint::Length(1), // keybinding footer
        ])
        .split(area);

    render_header(frame, root[0], app, &theme);
    render_filter_bar(frame, root[1], app, &theme);

    if let Some(info) = app.registry.get(app.active_idx) {
        if !info.available {
            let msg = format!(
                "`{}` was not found on PATH.\n\nctlx auto-discovers available *ctl tools and degrades gracefully when a binary is missing.",
                info.id.binary_name()
            );
            let p = Paragraph::new(msg).style(theme.base()).block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_style(theme.border())
                    .title(format!(" {} (unavailable) ", info.id.display_name())),
            );
            frame.render_widget(p, root[2]);
        } else {
            match info.id {
                ModuleId::Systemctl => render_systemctl(frame, root[2], app, &theme),
                ModuleId::Journalctl => render_journalctl(frame, root[2], app, &theme),
                ModuleId::Resolvectl => render_resolvectl(frame, root[2], app, &theme),
                ModuleId::Loginctl => render_loginctl(frame, root[2], app, &theme),
                ModuleId::Networkctl => render_networkctl(frame, root[2], app, &theme),
                ModuleId::Coredumpctl => render_coredumpctl(frame, root[2], app, &theme),
                id @ (ModuleId::Hostnamectl
                | ModuleId::Timedatectl
                | ModuleId::Localectl
                | ModuleId::Bootctl) => {
                    if let Some(state) = app.kv_state(id) {
                        render_kv_view(frame, root[2], id.display_name(), state, &app.filter, &theme);
                    }
                }
            }
        }
    }

    render_preview_bar(frame, root[3], app, &theme);
    render_footer(frame, root[4], app, &theme);

    match &app.modal {
        Modal::None => {}
        Modal::Help => {
            modal::render_help_modal(
                frame,
                area,
                app.config.safety_mode.is_read_only(),
                app.config.dry_run,
                &theme,
            );
        }
        Modal::History { selected } => {
            modal::render_history_modal(frame, area, app.history.entries(), *selected, &theme);
        }
        Modal::ThemePicker { selected, .. } => {
            modal::render_theme_picker(frame, area, *selected, &theme);
        }
        Modal::ActionMenu {
            title,
            actions,
            selected,
        } => {
            modal::render_action_menu(frame, area, title, actions, *selected, &theme);
        }
        Modal::InputPrompt {
            action,
            value,
            empty_error,
        } => {
            modal::render_input_modal(frame, area, action, value, *empty_error, &theme);
        }
        Modal::ElevatePrompt {
            action,
            error_message,
        } => {
            modal::render_elevate_modal(frame, area, action, error_message, &theme);
        }
        Modal::Confirm(state) => {
            modal::render_confirm_modal(frame, area, state, app.config.dry_run, &theme);
        }
        Modal::Notice {
            title,
            body,
            is_error,
        } => {
            modal::render_notice_modal(frame, area, title, body, *is_error, &theme);
        }
    }
}

fn render_header(frame: &mut Frame, area: Rect, app: &App, theme: &Theme) {
    let mut spans = vec![
        Span::styled(
            " ctlx ",
            Style::default()
                .fg(theme.on_accent)
                .bg(theme.header_fg)
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw(" "),
    ];

    if app.config.dry_run {
        spans.push(Span::styled(" DRY-RUN ", theme.badge_dry_run()));
    } else if app.config.safety_mode.is_read_only() {
        spans.push(Span::styled(
            format!(" {} ", app.config.safety_mode.label()),
            theme.badge_readonly(),
        ));
    } else {
        spans.push(Span::styled(
            format!(" {} ", app.config.safety_mode.label()),
            theme.badge_write(),
        ));
    }
    spans.push(Span::raw(" "));

    let compact = area.width < 130;
    for (idx, info) in app.registry.list().iter().enumerate() {
        let key_num = if idx == 9 { 0 } else { idx + 1 };
        let name = if compact {
            info.id.short_label()
        } else {
            info.id.display_name()
        };
        let label = format!(" {key_num}:{name} ");
        let style = if !info.available {
            theme.tab_missing()
        } else if idx == app.active_idx {
            theme.tab_active()
        } else {
            theme.tab_inactive()
        };
        spans.push(Span::styled(label, style));
    }

    frame.render_widget(
        Paragraph::new(Line::from(spans)).style(theme.header_bg()),
        area,
    );
}

fn render_filter_bar(frame: &mut Frame, area: Rect, app: &App, theme: &Theme) {
    let chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(48), Constraint::Percentage(52)])
        .split(area);

    let filter_style = if app.editing_filter {
        Style::default()
            .fg(theme.warn)
            .add_modifier(Modifier::BOLD)
    } else {
        theme.muted()
    };
    let cursor = if app.editing_filter { "_" } else { "" };
    let filter_line = Line::from(vec![
        Span::styled(" Filter: /", filter_style),
        Span::styled(
            format!("{}{}", app.filter, cursor),
            Style::default().fg(theme.fg),
        ),
    ]);
    frame.render_widget(Paragraph::new(filter_line), chunks[0]);

    let meta = match app.active_module_id() {
        Some(ModuleId::Systemctl) => {
            let count = app.systemctl.filtered_indices(&app.filter).len();
            let loading = if app.systemctl.loading { "  ⟳" } else { "" };
            format!(
                "systemctl  preset: {}  scope: {}  units: {}/{}{} ",
                app.systemctl.preset.label(),
                app.systemctl.scope.label(),
                count,
                app.systemctl.units.len(),
                loading
            )
        }
        Some(ModuleId::Journalctl) => {
            let count = app.journalctl.filtered_indices(&app.filter).len();
            let unit = app.journalctl.unit_filter.as_deref().unwrap_or("all");
            let loading = if app.journalctl.loading { "  ⟳" } else { "" };
            format!(
                "journalctl  preset: {}  unit: {unit}  prio: {}  boot: {}  entries: {count}{loading} ",
                app.journalctl.preset.label(),
                app.journalctl.priority_filter_label(),
                app.journalctl.boot_offset
            )
        }
        Some(ModuleId::Resolvectl) => {
            let count = app.resolvectl.filtered_indices(&app.filter).len();
            let loading = if app.resolvectl.loading { "  ⟳" } else { "" };
            format!(
                "resolvectl  preset: {}  sections: {count}{loading} ",
                app.resolvectl.preset.label()
            )
        }
        Some(ModuleId::Loginctl) => {
            let count = app.loginctl.filtered_indices(&app.filter).len();
            let loading = if app.loginctl.loading { "  ⟳" } else { "" };
            format!(
                "loginctl  preset: {}  sessions: {count}{loading} ",
                app.loginctl.preset.label()
            )
        }
        Some(ModuleId::Networkctl) => {
            let count = app.networkctl.filtered_indices(&app.filter).len();
            let loading = if app.networkctl.loading { "  ⟳" } else { "" };
            format!(
                "networkctl  preset: {}  links: {count}{loading} ",
                app.networkctl.preset.label()
            )
        }
        Some(ModuleId::Coredumpctl) => {
            let count = app.coredumpctl.filtered_indices(&app.filter).len();
            let loading = if app.coredumpctl.loading { "  ⟳" } else { "" };
            format!("coredumpctl  dumps: {count}{loading} ")
        }
        Some(id) => {
            if let Some(state) = app.kv_state(id) {
                let count = state.filtered_indices(&app.filter).len();
                let loading = if state.loading { "  ⟳" } else { "" };
                format!("{}  properties: {count}{loading} ", id.display_name())
            } else {
                String::new()
            }
        }
        None => String::new(),
    };

    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(meta, theme.muted())))
            .alignment(ratatui::layout::Alignment::Right),
        chunks[1],
    );
}

fn render_error_box(frame: &mut Frame, area: Rect, title: &str, err: &str, theme: &Theme) {
    let p = Paragraph::new(err.to_string())
        .style(theme.base())
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(theme.danger))
                .title(format!(" {title} error ")),
        )
        .wrap(Wrap { trim: false });
    frame.render_widget(p, area);
}

fn render_systemctl(frame: &mut Frame, area: Rect, app: &App, theme: &Theme) {
    let panes = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(58), Constraint::Percentage(42)])
        .split(area);

    if let Some(err) = &app.systemctl.last_error {
        render_error_box(frame, panes[0], "systemctl", err, theme);
    } else {
        let indices = app.systemctl.filtered_indices(&app.filter);
        let rows: Vec<Row> = indices
            .iter()
            .filter_map(|&i| app.systemctl.units.get(i))
            .map(|u| {
                let load_style = if u.load == "loaded" {
                    theme.muted()
                } else {
                    Style::default().fg(theme.warn)
                };
                Row::new(vec![
                    Cell::from(u.unit.clone()),
                    Cell::from(u.load.clone()).style(load_style),
                    Cell::from(u.active.clone()).style(theme.unit_active(&u.active)),
                    Cell::from(u.sub.clone()),
                ])
            })
            .collect();

        let header = Row::new(vec!["UNIT", "LOAD", "ACTIVE", "SUB"]).style(theme.table_header());

        let table = Table::new(
            rows,
            [
                Constraint::Percentage(50),
                Constraint::Percentage(16),
                Constraint::Percentage(17),
                Constraint::Percentage(17),
            ],
        )
        .header(header)
        .style(theme.base())
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(theme.border_focused())
                .title(" Units "),
        )
        .row_highlight_style(theme.selected_row())
        .highlight_symbol("▸ ");

        let mut state = TableState::default();
        if !indices.is_empty() {
            state.select(Some(app.systemctl.selected.min(indices.len() - 1)));
        }
        frame.render_stateful_widget(table, panes[0], &mut state);
    }

    let detail_title = app
        .systemctl
        .selected_unit(&app.filter)
        .map(|u| format!(" Detail: {} ", u.unit))
        .unwrap_or_else(|| " Detail ".to_string());
    let detail_body = if app.systemctl.detail_text.is_empty() {
        "Select a unit to inspect properties via `systemctl show`.".to_string()
    } else {
        app.systemctl.detail_text.clone()
    };

    let detail = Paragraph::new(detail_body)
        .style(theme.base())
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(theme.border())
                .title(detail_title),
        )
        .wrap(Wrap { trim: false });
    frame.render_widget(detail, panes[1]);
}

fn render_journalctl(frame: &mut Frame, area: Rect, app: &App, theme: &Theme) {
    let panes = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(62), Constraint::Percentage(38)])
        .split(area);

    if let Some(err) = &app.journalctl.last_error {
        render_error_box(frame, panes[0], "journalctl", err, theme);
    } else {
        let indices = app.journalctl.filtered_indices(&app.filter);
        let rows: Vec<Row> = indices
            .iter()
            .filter_map(|&i| app.journalctl.entries.get(i))
            .map(|e| {
                Row::new(vec![
                    Cell::from(e.formatted_time()).style(theme.muted()),
                    Cell::from(e.priority_label()).style(theme.journal_priority(e.priority)),
                    Cell::from(e.source_label()),
                    Cell::from(e.message.clone()),
                ])
            })
            .collect();

        let header =
            Row::new(vec!["TIME", "PRIO", "SOURCE", "MESSAGE"]).style(theme.table_header());

        let table = Table::new(
            rows,
            [
                Constraint::Length(9),
                Constraint::Length(6),
                Constraint::Length(20),
                Constraint::Min(15),
            ],
        )
        .header(header)
        .style(theme.base())
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(theme.border_focused())
                .title(" Journal (newest first) "),
        )
        .row_highlight_style(theme.selected_row())
        .highlight_symbol("▸ ");

        let mut state = TableState::default();
        if !indices.is_empty() {
            state.select(Some(app.journalctl.selected.min(indices.len() - 1)));
        }
        frame.render_stateful_widget(table, panes[0], &mut state);
    }

    let detail_body = app
        .journalctl
        .selected_entry(&app.filter)
        .map(|e| e.raw_preview.clone())
        .unwrap_or_else(|| "No journal entry selected.".to_string());

    let detail = Paragraph::new(detail_body)
        .style(theme.base())
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(theme.border())
                .title(" Entry Detail "),
        )
        .wrap(Wrap { trim: false });
    frame.render_widget(detail, panes[1]);
}

fn render_resolvectl(frame: &mut Frame, area: Rect, app: &App, theme: &Theme) {
    let panes = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(48), Constraint::Percentage(52)])
        .split(area);

    if let Some(err) = &app.resolvectl.last_error {
        render_error_box(frame, panes[0], "resolvectl", err, theme);
    } else {
        let indices = app.resolvectl.filtered_indices(&app.filter);
        let rows: Vec<Row> = indices
            .iter()
            .filter_map(|&i| app.resolvectl.sections.get(i))
            .map(|s| {
                let dns = s
                    .field("Current DNS Server")
                    .or_else(|| s.field("DNS Servers"))
                    .unwrap_or("—");
                let scope = s.field("Current Scopes").unwrap_or("—");
                Row::new(vec![
                    Cell::from(s.title.clone()),
                    Cell::from(dns.to_string()).style(Style::default().fg(theme.ok)),
                    Cell::from(scope.to_string()).style(theme.muted()),
                ])
            })
            .collect();

        let header = Row::new(vec!["SECTION", "DNS", "SCOPES"]).style(theme.table_header());

        let table = Table::new(
            rows,
            [
                Constraint::Percentage(42),
                Constraint::Percentage(34),
                Constraint::Percentage(24),
            ],
        )
        .header(header)
        .style(theme.base())
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(theme.border_focused())
                .title(" Resolver Sections "),
        )
        .row_highlight_style(theme.selected_row())
        .highlight_symbol("▸ ");

        let mut state = TableState::default();
        if !indices.is_empty() {
            state.select(Some(app.resolvectl.selected.min(indices.len() - 1)));
        }
        frame.render_stateful_widget(table, panes[0], &mut state);
    }

    let right = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Percentage(65), Constraint::Percentage(35)])
        .split(panes[1]);

    let detail_body = app
        .resolvectl
        .selected_section(&app.filter)
        .map(|s| s.detail_text())
        .unwrap_or_else(|| "No section selected.".to_string());
    frame.render_widget(
        Paragraph::new(detail_body)
            .style(theme.base())
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_style(theme.border())
                    .title(" Section Detail "),
            )
            .wrap(Wrap { trim: false }),
        right[0],
    );

    frame.render_widget(
        Paragraph::new(app.resolvectl.stats_text.clone())
            .style(theme.base())
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_style(theme.border())
                    .title(" Statistics "),
            )
            .wrap(Wrap { trim: false }),
        right[1],
    );
}

fn render_loginctl(frame: &mut Frame, area: Rect, app: &App, theme: &Theme) {
    let panes = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(60), Constraint::Percentage(40)])
        .split(area);

    if let Some(err) = &app.loginctl.last_error {
        render_error_box(frame, panes[0], "loginctl", err, theme);
    } else if app.loginctl.sessions.is_empty() {
        frame.render_widget(
            Paragraph::new("No active login sessions reported by logind.")
                .style(theme.muted())
                .block(
                    Block::default()
                        .borders(Borders::ALL)
                        .border_style(theme.border_focused())
                        .title(" Sessions "),
                ),
            panes[0],
        );
    } else {
        let indices = app.loginctl.filtered_indices(&app.filter);
        let rows: Vec<Row> = indices
            .iter()
            .filter_map(|&i| app.loginctl.sessions.get(i))
            .map(|s| {
                Row::new(vec![
                    Cell::from(s.id.clone()),
                    Cell::from(s.uid.clone()).style(theme.muted()),
                    Cell::from(s.user.clone()),
                    Cell::from(s.seat.clone()),
                    Cell::from(s.tty.clone()),
                ])
            })
            .collect();

        let header = Row::new(vec!["SESSION", "UID", "USER", "SEAT", "TTY"])
            .style(theme.table_header());
        let table = Table::new(
            rows,
            [
                Constraint::Percentage(18),
                Constraint::Percentage(14),
                Constraint::Percentage(24),
                Constraint::Percentage(22),
                Constraint::Percentage(22),
            ],
        )
        .header(header)
        .style(theme.base())
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(theme.border_focused())
                .title(" Sessions "),
        )
        .row_highlight_style(theme.selected_row())
        .highlight_symbol("▸ ");

        let mut state = TableState::default();
        if !indices.is_empty() {
            state.select(Some(app.loginctl.selected.min(indices.len() - 1)));
        }
        frame.render_stateful_widget(table, panes[0], &mut state);
    }

    let detail_body = app
        .loginctl
        .selected_session(&app.filter)
        .map(|s| s.detail_text())
        .unwrap_or_else(|| "Select a session to inspect or manage.".to_string());
    frame.render_widget(
        Paragraph::new(detail_body)
            .style(theme.base())
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_style(theme.border())
                    .title(" Session Detail "),
            )
            .wrap(Wrap { trim: false }),
        panes[1],
    );
}

fn render_networkctl(frame: &mut Frame, area: Rect, app: &App, theme: &Theme) {
    let panes = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(60), Constraint::Percentage(40)])
        .split(area);

    if let Some(err) = &app.networkctl.last_error {
        render_error_box(frame, panes[0], "networkctl", err, theme);
    } else {
        let indices = app.networkctl.filtered_indices(&app.filter);
        let rows: Vec<Row> = indices
            .iter()
            .filter_map(|&i| app.networkctl.links.get(i))
            .map(|l| {
                let op_style = match l.operational.as_str() {
                    "routable" => Style::default().fg(theme.ok),
                    "degraded" | "carrier" => Style::default().fg(theme.warn),
                    _ => theme.muted(),
                };
                Row::new(vec![
                    Cell::from(l.idx.clone()).style(theme.muted()),
                    Cell::from(l.link.clone()),
                    Cell::from(l.link_type.clone()),
                    Cell::from(l.operational.clone()).style(op_style),
                    Cell::from(l.setup.clone()),
                ])
            })
            .collect();

        let header = Row::new(vec!["IDX", "LINK", "TYPE", "OPERATIONAL", "SETUP"])
            .style(theme.table_header());
        let table = Table::new(
            rows,
            [
                Constraint::Length(5),
                Constraint::Percentage(24),
                Constraint::Percentage(20),
                Constraint::Percentage(26),
                Constraint::Percentage(24),
            ],
        )
        .header(header)
        .style(theme.base())
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(theme.border_focused())
                .title(" Network Links "),
        )
        .row_highlight_style(theme.selected_row())
        .highlight_symbol("▸ ");

        let mut state = TableState::default();
        if !indices.is_empty() {
            state.select(Some(app.networkctl.selected.min(indices.len() - 1)));
        }
        frame.render_stateful_widget(table, panes[0], &mut state);
    }

    let mut detail_body = app
        .networkctl
        .selected_link(&app.filter)
        .map(|l| l.detail_text())
        .unwrap_or_else(|| "No network link selected.".to_string());
    if let Some(warn) = &app.networkctl.warning {
        detail_body.push_str("\n\nNote:\n");
        detail_body.push_str(warn);
    }
    frame.render_widget(
        Paragraph::new(detail_body)
            .style(theme.base())
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_style(theme.border())
                    .title(" Link Detail "),
            )
            .wrap(Wrap { trim: false }),
        panes[1],
    );
}

fn render_coredumpctl(frame: &mut Frame, area: Rect, app: &App, theme: &Theme) {
    let panes = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(60), Constraint::Percentage(40)])
        .split(area);

    if let Some(err) = &app.coredumpctl.last_error {
        render_error_box(frame, panes[0], "coredumpctl", err, theme);
    } else if app.coredumpctl.dumps.is_empty() {
        frame.render_widget(
            Paragraph::new("No core dumps found.")
                .style(theme.muted())
                .block(
                    Block::default()
                        .borders(Borders::ALL)
                        .border_style(theme.border_focused())
                        .title(" Coredumps "),
                ),
            panes[0],
        );
    } else {
        let indices = app.coredumpctl.filtered_indices(&app.filter);
        let rows: Vec<Row> = indices
            .iter()
            .filter_map(|&i| app.coredumpctl.dumps.get(i))
            .map(|d| {
                Row::new(vec![
                    Cell::from(d.time.clone()).style(theme.muted()),
                    Cell::from(d.pid.clone()),
                    Cell::from(d.uid.clone()).style(theme.muted()),
                    Cell::from(d.sig.clone()).style(Style::default().fg(theme.danger)),
                    Cell::from(d.exe.clone()),
                ])
            })
            .collect();

        let header = Row::new(vec!["TIME", "PID", "UID", "SIG", "EXE"]).style(theme.table_header());
        let table = Table::new(
            rows,
            [
                Constraint::Length(22),
                Constraint::Length(8),
                Constraint::Length(6),
                Constraint::Length(10),
                Constraint::Min(10),
            ],
        )
        .header(header)
        .style(theme.base())
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(theme.border_focused())
                .title(" Coredumps "),
        )
        .row_highlight_style(theme.selected_row())
        .highlight_symbol("▸ ");

        let mut state = TableState::default();
        if !indices.is_empty() {
            state.select(Some(app.coredumpctl.selected.min(indices.len() - 1)));
        }
        frame.render_stateful_widget(table, panes[0], &mut state);
    }

    let detail_body = app
        .coredumpctl
        .selected_dump(&app.filter)
        .map(|d| d.raw.clone())
        .unwrap_or_else(|| "No coredump selected.".to_string());
    frame.render_widget(
        Paragraph::new(detail_body)
            .style(theme.base())
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_style(theme.border())
                    .title(" Dump Detail "),
            )
            .wrap(Wrap { trim: false }),
        panes[1],
    );
}

fn render_kv_view(
    frame: &mut Frame,
    area: Rect,
    title: &str,
    kv: &KvState,
    filter: &str,
    theme: &Theme,
) {
    let panes = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(58), Constraint::Percentage(42)])
        .split(area);

    if let Some(err) = &kv.last_error {
        render_error_box(frame, panes[0], title, err, theme);
    } else {
        let indices = kv.filtered_indices(filter);
        let rows: Vec<Row> = indices
            .iter()
            .filter_map(|&i| kv.entries.get(i))
            .map(|e| {
                Row::new(vec![
                    Cell::from(e.key.clone()).style(Style::default().fg(theme.accent)),
                    Cell::from(e.value.clone()),
                ])
            })
            .collect();

        let header = Row::new(vec!["PROPERTY", "VALUE"]).style(theme.table_header());
        let table = Table::new(
            rows,
            [Constraint::Percentage(38), Constraint::Percentage(62)],
        )
        .header(header)
        .style(theme.base())
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(theme.border_focused())
                .title(format!(" {title} ")),
        )
        .row_highlight_style(theme.selected_row())
        .highlight_symbol("▸ ");

        let mut state = TableState::default();
        if !indices.is_empty() {
            state.select(Some(kv.selected.min(indices.len() - 1)));
        }
        frame.render_stateful_widget(table, panes[0], &mut state);
    }

    let detail_body = if let Some(entry) = kv.selected_entry(filter) {
        format!("{}: {}\n\n---\n{}", entry.key, entry.value, kv.raw_output)
    } else {
        kv.raw_output.clone()
    };
    frame.render_widget(
        Paragraph::new(detail_body)
            .style(theme.base())
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_style(theme.border())
                    .title(" Raw Output "),
            )
            .wrap(Wrap { trim: false }),
        panes[1],
    );
}

fn render_preview_bar(frame: &mut Frame, area: Rect, app: &App, theme: &Theme) {
    let chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Min(20), Constraint::Length(18)])
        .split(area);

    let cmd_line = Line::from(vec![
        Span::styled(" cmd: ", theme.muted()),
        Span::styled(app.last_command.clone(), theme.cmd_preview()),
    ]);
    frame.render_widget(Paragraph::new(cmd_line), chunks[0]);

    let timing = format!("last: {}ms ", app.last_elapsed.as_millis());
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(timing, theme.muted())))
            .alignment(ratatui::layout::Alignment::Right),
        chunks[1],
    );
}

fn render_footer(frame: &mut Frame, area: Rect, app: &App, theme: &Theme) {
    let extra = match app.active_module_id() {
        Some(ModuleId::Systemctl) => "  s scope  l logs",
        Some(ModuleId::Journalctl) => "  p prio  u all-units  [/] boot",
        _ => "",
    };
    let ro_tag = if app.config.safety_mode.is_read_only() && !app.config.dry_run {
        " [RO]"
    } else {
        ""
    };
    let spans = vec![
        Span::styled(" q", theme.key_hint()),
        Span::raw(" quit  "),
        Span::styled("Tab/1-9,0", theme.key_hint()),
        Span::raw(" switch  "),
        Span::styled("j/k", theme.key_hint()),
        Span::raw(" move  "),
        Span::styled("/", theme.key_hint()),
        Span::raw(" filter  "),
        Span::styled("f", theme.key_hint()),
        Span::raw(" preset  "),
        Span::styled("r", theme.key_hint()),
        Span::raw(" refresh  "),
        Span::styled("a", theme.key_hint()),
        Span::raw(format!(" actions{ro_tag}  ")),
        Span::styled("H", theme.key_hint()),
        Span::raw(" history  "),
        Span::styled("t", theme.key_hint()),
        Span::raw(" theme"),
        Span::styled(extra, theme.muted()),
        Span::raw("  "),
        Span::styled("?", theme.key_hint()),
        Span::raw(" help"),
    ];
    frame.render_widget(Paragraph::new(Line::from(spans)), area);
}
