use crate::config::AppConfig;
use crate::history::{
    HistoryStore, RevertDecision, capture_before_action, check_current_value, evaluate_revert,
};
use crate::modules::{
    KvState, ModuleId, ModulePayload, ModuleRegistry, RefreshResult, bootctl, coredumpctl,
    hostnamectl, journalctl, localectl, loginctl, networkctl, resolvectl, systemctl, timedatectl,
};
use crate::runner::{CommandRunner, is_privilege_error, is_running_as_root};
use crate::safety::{ActionSpec, ConfirmOutcome, ConfirmationState, GateDecision, evaluate_gate};
use crate::ui::theme::ThemeId;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::Duration;

pub enum Modal {
    None,
    Help,
    History {
        selected: usize,
    },
    ThemePicker {
        selected: usize,
        original: ThemeId,
    },
    ActionMenu {
        title: String,
        actions: Vec<ActionSpec>,
        selected: usize,
    },
    InputPrompt {
        action: ActionSpec,
        value: String,
        empty_error: bool,
    },
    ElevatePrompt {
        action: ActionSpec,
        error_message: String,
    },
    Confirm(ConfirmationState),
    Notice {
        title: String,
        body: String,
        is_error: bool,
    },
}

pub struct App {
    pub config: AppConfig,
    pub runner: CommandRunner,
    pub registry: ModuleRegistry,
    pub active_idx: usize,
    pub theme_id: ThemeId,
    pub filter: String,
    pub editing_filter: bool,
    pub modal: Modal,
    pub should_quit: bool,
    pub pending_sudo: Option<ActionSpec>,
    pub history: HistoryStore,

    pub last_command: String,
    pub last_elapsed: Duration,

    pub systemctl: systemctl::SystemctlState,
    pub journalctl: journalctl::JournalctlState,
    pub resolvectl: resolvectl::ResolvectlState,
    pub loginctl: loginctl::LoginctlState,
    pub hostnamectl: KvState,
    pub timedatectl: KvState,
    pub networkctl: networkctl::NetworkctlState,
    pub localectl: KvState,
    pub coredumpctl: coredumpctl::CoredumpctlState,
    pub bootctl: KvState,

    tx: Sender<RefreshResult>,
    rx: Receiver<RefreshResult>,
}

impl App {
    pub fn new(config: AppConfig) -> Self {
        let runner = CommandRunner::new(config.dry_run);
        let registry = ModuleRegistry::discover();
        let active_idx = config
            .initial_module
            .as_deref()
            .and_then(ModuleId::from_name)
            .and_then(|id| registry.index_of(id))
            .unwrap_or(0);
        let (tx, rx) = mpsc::channel();

        let theme_id = config.theme_id;
        let mut app = Self {
            config,
            runner,
            registry,
            active_idx,
            theme_id,
            filter: String::new(),
            editing_filter: false,
            modal: Modal::None,
            should_quit: false,
            pending_sudo: None,
            history: HistoryStore::load(),
            last_command: String::new(),
            last_elapsed: Duration::from_millis(0),
            systemctl: systemctl::SystemctlState::default(),
            journalctl: journalctl::JournalctlState::default(),
            resolvectl: resolvectl::ResolvectlState::default(),
            loginctl: loginctl::LoginctlState::default(),
            hostnamectl: KvState::default(),
            timedatectl: KvState::default(),
            networkctl: networkctl::NetworkctlState::default(),
            localectl: KvState::default(),
            coredumpctl: coredumpctl::CoredumpctlState::default(),
            bootctl: KvState::default(),
            tx,
            rx,
        };
        app.refresh_active();
        app
    }

    pub fn active_module_id(&self) -> Option<ModuleId> {
        self.registry.get(self.active_idx).map(|m| m.id)
    }

    pub fn kv_state(&self, id: ModuleId) -> Option<&KvState> {
        match id {
            ModuleId::Hostnamectl => Some(&self.hostnamectl),
            ModuleId::Timedatectl => Some(&self.timedatectl),
            ModuleId::Localectl => Some(&self.localectl),
            ModuleId::Bootctl => Some(&self.bootctl),
            _ => None,
        }
    }

    fn kv_state_mut(&mut self, id: ModuleId) -> Option<&mut KvState> {
        match id {
            ModuleId::Hostnamectl => Some(&mut self.hostnamectl),
            ModuleId::Timedatectl => Some(&mut self.timedatectl),
            ModuleId::Localectl => Some(&mut self.localectl),
            ModuleId::Bootctl => Some(&mut self.bootctl),
            _ => None,
        }
    }

    pub fn drain_results(&mut self) {
        while let Ok(res) = self.rx.try_recv() {
            self.last_command = res.command_line;
            self.last_elapsed = res.elapsed;
            match res.module_id {
                ModuleId::Systemctl => {
                    self.systemctl.loading = false;
                    match res.payload {
                        Ok(ModulePayload::Systemctl { units, scope }) => {
                            self.systemctl.scope = scope;
                            self.systemctl.units = units;
                            self.systemctl.last_error = None;
                            self.systemctl.clamp_selection(&self.filter);
                            self.update_systemctl_detail();
                        }
                        Err(err) => self.systemctl.last_error = Some(err),
                        _ => {}
                    }
                }
                ModuleId::Journalctl => {
                    self.journalctl.loading = false;
                    match res.payload {
                        Ok(ModulePayload::Journalctl {
                            entries,
                            unit_filter,
                            min_priority,
                            boot_offset,
                        }) => {
                            self.journalctl.entries = entries;
                            self.journalctl.unit_filter = unit_filter;
                            self.journalctl.min_priority = min_priority;
                            self.journalctl.boot_offset = boot_offset;
                            self.journalctl.last_error = None;
                            self.journalctl.clamp_selection(&self.filter);
                        }
                        Err(err) => self.journalctl.last_error = Some(err),
                        _ => {}
                    }
                }
                ModuleId::Resolvectl => {
                    self.resolvectl.loading = false;
                    match res.payload {
                        Ok(ModulePayload::Resolvectl {
                            sections,
                            stats_text,
                        }) => {
                            self.resolvectl.sections = sections;
                            self.resolvectl.stats_text = stats_text;
                            self.resolvectl.last_error = None;
                            self.resolvectl.clamp_selection(&self.filter);
                        }
                        Err(err) => self.resolvectl.last_error = Some(err),
                        _ => {}
                    }
                }
                ModuleId::Loginctl => {
                    self.loginctl.loading = false;
                    match res.payload {
                        Ok(ModulePayload::Loginctl { sessions }) => {
                            self.loginctl.sessions = sessions;
                            self.loginctl.last_error = None;
                            self.loginctl.clamp_selection(&self.filter);
                        }
                        Err(err) => self.loginctl.last_error = Some(err),
                        _ => {}
                    }
                }
                ModuleId::Networkctl => {
                    self.networkctl.loading = false;
                    match res.payload {
                        Ok(ModulePayload::Networkctl { links, warning }) => {
                            self.networkctl.links = links;
                            self.networkctl.warning = warning;
                            self.networkctl.last_error = None;
                            self.networkctl.clamp_selection(&self.filter);
                        }
                        Err(err) => self.networkctl.last_error = Some(err),
                        _ => {}
                    }
                }
                ModuleId::Coredumpctl => {
                    self.coredumpctl.loading = false;
                    match res.payload {
                        Ok(ModulePayload::Coredumpctl { dumps }) => {
                            self.coredumpctl.dumps = dumps;
                            self.coredumpctl.last_error = None;
                            self.coredumpctl.clamp_selection(&self.filter);
                        }
                        Err(err) => self.coredumpctl.last_error = Some(err),
                        _ => {}
                    }
                }
                id @ (ModuleId::Hostnamectl
                | ModuleId::Timedatectl
                | ModuleId::Localectl
                | ModuleId::Bootctl) => {
                    let filter = self.filter.clone();
                    if let Some(state) = self.kv_state_mut(id) {
                        state.loading = false;
                        match res.payload {
                            Ok(ModulePayload::Kv {
                                entries,
                                raw_output,
                            }) => {
                                state.entries = entries;
                                state.raw_output = raw_output;
                                state.last_error = None;
                                state.clamp_selection(&filter);
                            }
                            Err(err) => state.last_error = Some(err),
                            _ => {}
                        }
                    }
                }
            }
        }
    }

    pub fn refresh_active(&mut self) {
        let Some(info) = self.registry.get(self.active_idx) else {
            return;
        };
        if !info.available {
            return;
        }
        let tx = self.tx.clone();
        let runner = self.runner.clone();
        match info.id {
            ModuleId::Systemctl => {
                let scope = self.systemctl.scope;
                self.systemctl.loading = true;
                thread::spawn(move || {
                    let _ = tx.send(systemctl::fetch(&runner, scope));
                });
            }
            ModuleId::Journalctl => {
                let unit = self.journalctl.unit_filter.clone();
                let prio = self.journalctl.min_priority;
                let boot = self.journalctl.boot_offset;
                self.journalctl.loading = true;
                thread::spawn(move || {
                    let _ = tx.send(journalctl::fetch(&runner, unit.as_deref(), prio, boot));
                });
            }
            ModuleId::Resolvectl => {
                self.resolvectl.loading = true;
                thread::spawn(move || {
                    let _ = tx.send(resolvectl::fetch(&runner));
                });
            }
            ModuleId::Loginctl => {
                self.loginctl.loading = true;
                thread::spawn(move || {
                    let _ = tx.send(loginctl::fetch(&runner));
                });
            }
            ModuleId::Hostnamectl => {
                self.hostnamectl.loading = true;
                thread::spawn(move || {
                    let _ = tx.send(hostnamectl::fetch(&runner));
                });
            }
            ModuleId::Timedatectl => {
                self.timedatectl.loading = true;
                thread::spawn(move || {
                    let _ = tx.send(timedatectl::fetch(&runner));
                });
            }
            ModuleId::Networkctl => {
                self.networkctl.loading = true;
                thread::spawn(move || {
                    let _ = tx.send(networkctl::fetch(&runner));
                });
            }
            ModuleId::Localectl => {
                self.localectl.loading = true;
                thread::spawn(move || {
                    let _ = tx.send(localectl::fetch(&runner));
                });
            }
            ModuleId::Coredumpctl => {
                self.coredumpctl.loading = true;
                thread::spawn(move || {
                    let _ = tx.send(coredumpctl::fetch(&runner));
                });
            }
            ModuleId::Bootctl => {
                self.bootctl.loading = true;
                thread::spawn(move || {
                    let _ = tx.send(bootctl::fetch(&runner));
                });
            }
        }
    }

    fn update_systemctl_detail(&mut self) {
        if let Some(unit) = self.systemctl.selected_unit(&self.filter) {
            let name = unit.unit.clone();
            if self.systemctl.detail_unit.as_deref() == Some(name.as_str()) {
                return;
            }
            let (cmd, detail) =
                systemctl::fetch_unit_detail(&self.runner, self.systemctl.scope, &name);
            self.last_command = cmd;
            self.systemctl.detail_unit = Some(name);
            self.systemctl.detail_text = detail;
        } else {
            self.systemctl.detail_unit = None;
            self.systemctl.detail_text.clear();
        }
    }

    fn switch_module(&mut self, idx: usize) {
        if idx < self.registry.len() && idx != self.active_idx {
            self.active_idx = idx;
            self.filter.clear();
            self.editing_filter = false;
            self.refresh_active();
        }
    }

    pub fn handle_key(&mut self, key: KeyEvent) {
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
            self.should_quit = true;
            return;
        }

        match &mut self.modal {
            Modal::None => {}
            Modal::Help => {
                if matches!(
                    key.code,
                    KeyCode::Esc | KeyCode::Char('q') | KeyCode::Char('?') | KeyCode::Enter
                ) {
                    self.modal = Modal::None;
                }
                return;
            }
            Modal::History { selected } => {
                let len = self.history.entries().len();
                match key.code {
                    KeyCode::Esc | KeyCode::Char('q') | KeyCode::Char('H') => {
                        self.modal = Modal::None;
                    }
                    KeyCode::Down | KeyCode::Char('j') if len > 0 => {
                        *selected = (*selected + 1) % len;
                    }
                    KeyCode::Up | KeyCode::Char('k') if len > 0 => {
                        *selected = if *selected == 0 { len - 1 } else { *selected - 1 };
                    }
                    KeyCode::Enter if len > 0 => {
                        let idx = (*selected).min(len - 1);
                        self.modal = Modal::None;
                        self.attempt_revert(idx);
                    }
                    _ => {}
                }
                return;
            }
            Modal::ThemePicker { selected, original } => {
                match key.code {
                    KeyCode::Esc | KeyCode::Char('q') => {
                        self.theme_id = *original;
                        self.modal = Modal::None;
                    }
                    KeyCode::Down | KeyCode::Char('j') => {
                        *selected = (*selected + 1) % ThemeId::ALL.len();
                        self.theme_id = ThemeId::ALL[*selected];
                    }
                    KeyCode::Up | KeyCode::Char('k') => {
                        *selected = if *selected == 0 {
                            ThemeId::ALL.len() - 1
                        } else {
                            *selected - 1
                        };
                        self.theme_id = ThemeId::ALL[*selected];
                    }
                    KeyCode::Enter => {
                        self.theme_id = ThemeId::ALL[*selected];
                        self.modal = Modal::None;
                    }
                    _ => {}
                }
                return;
            }
            Modal::Notice { .. } => {
                if matches!(key.code, KeyCode::Esc | KeyCode::Enter | KeyCode::Char('q')) {
                    self.modal = Modal::None;
                }
                return;
            }
            Modal::ActionMenu {
                actions, selected, ..
            } => {
                match key.code {
                    KeyCode::Esc | KeyCode::Char('q') => self.modal = Modal::None,
                    KeyCode::Down | KeyCode::Char('j') => {
                        if !actions.is_empty() {
                            *selected = (*selected + 1) % actions.len();
                        }
                    }
                    KeyCode::Up | KeyCode::Char('k') => {
                        if !actions.is_empty() {
                            *selected = if *selected == 0 {
                                actions.len() - 1
                            } else {
                                *selected - 1
                            };
                        }
                    }
                    KeyCode::Enter => {
                        if let Some(action) = actions.get(*selected).cloned() {
                            self.modal = Modal::None;
                            self.request_action(action);
                        }
                    }
                    _ => {}
                }
                return;
            }
            Modal::InputPrompt {
                action,
                value,
                empty_error,
            } => {
                match key.code {
                    KeyCode::Esc => self.modal = Modal::None,
                    KeyCode::Backspace => {
                        value.pop();
                        *empty_error = false;
                    }
                    KeyCode::Char(c) => {
                        value.push(c);
                        *empty_error = false;
                    }
                    KeyCode::Enter => {
                        if let Some(resolved) = action.resolve_input(value) {
                            self.modal = Modal::None;
                            self.request_action(resolved);
                        } else {
                            *empty_error = true;
                        }
                    }
                    _ => {}
                }
                return;
            }
            Modal::ElevatePrompt { action, .. } => {
                match key.code {
                    KeyCode::Esc | KeyCode::Char('n') | KeyCode::Char('N') => {
                        self.modal = Modal::None;
                    }
                    KeyCode::Enter | KeyCode::Char('y') | KeyCode::Char('Y') => {
                        self.pending_sudo = Some(action.clone());
                        self.modal = Modal::None;
                    }
                    _ => {}
                }
                return;
            }
            Modal::Confirm(state) => {
                match state {
                    ConfirmationState::Single { .. } | ConfirmationState::DoubleStep1 { .. } => {
                        match key.code {
                            KeyCode::Esc | KeyCode::Char('n') | KeyCode::Char('N') => {
                                let _ = state.cancel();
                                self.modal = Modal::None;
                            }
                            KeyCode::Enter | KeyCode::Char('y') | KeyCode::Char('Y') => {
                                if let ConfirmOutcome::Approved(action) = state.confirm_or_advance()
                                {
                                    self.modal = Modal::None;
                                    self.execute_action(*action);
                                }
                            }
                            _ => {}
                        }
                    }
                    ConfirmationState::DoubleStep2 { .. } => match key.code {
                        KeyCode::Esc => {
                            let _ = state.cancel();
                            self.modal = Modal::None;
                        }
                        KeyCode::Backspace => state.pop_char(),
                        KeyCode::Enter => {
                            if let ConfirmOutcome::Approved(action) = state.confirm_or_advance() {
                                self.modal = Modal::None;
                                self.execute_action(*action);
                            }
                        }
                        KeyCode::Char(c) => state.push_char(c),
                        _ => {}
                    },
                }
                return;
            }
        }

        if self.editing_filter {
            match key.code {
                KeyCode::Esc => {
                    self.filter.clear();
                    self.editing_filter = false;
                    self.clamp_active();
                }
                KeyCode::Enter => {
                    self.editing_filter = false;
                }
                KeyCode::Backspace => {
                    self.filter.pop();
                    self.clamp_active();
                }
                KeyCode::Char(c) => {
                    self.filter.push(c);
                    self.clamp_active();
                }
                _ => {}
            }
            return;
        }

        match key.code {
            KeyCode::Char('q') => self.should_quit = true,
            KeyCode::Char('?') => self.modal = Modal::Help,
            KeyCode::Char('H') => {
                self.modal = Modal::History { selected: 0 };
            }
            KeyCode::Char('f') => self.cycle_active_preset(),
            KeyCode::Char('t') => {
                self.modal = Modal::ThemePicker {
                    selected: self.theme_id.index(),
                    original: self.theme_id,
                };
            }
            KeyCode::Char('/') => self.editing_filter = true,
            KeyCode::Esc => {
                if !self.filter.is_empty() {
                    self.filter.clear();
                    self.clamp_active();
                }
            }
            KeyCode::Tab => {
                if self.registry.len() > 0 {
                    self.switch_module((self.active_idx + 1) % self.registry.len());
                }
            }
            KeyCode::BackTab => {
                if self.registry.len() > 0 {
                    let prev = if self.active_idx == 0 {
                        self.registry.len() - 1
                    } else {
                        self.active_idx - 1
                    };
                    self.switch_module(prev);
                }
            }
            KeyCode::Char(c) if ('1'..='9').contains(&c) => {
                self.switch_module((c as u8 - b'1') as usize);
            }
            KeyCode::Char('0') => {
                self.switch_module(9);
            }
            KeyCode::Char('r') => self.refresh_active(),
            KeyCode::Char('a') => self.open_actions_menu(),
            KeyCode::Down | KeyCode::Char('j') => self.move_selection(1),
            KeyCode::Up | KeyCode::Char('k') => self.move_selection(-1),
            KeyCode::Char('g') => self.jump_selection(false),
            KeyCode::Char('G') => self.jump_selection(true),
            KeyCode::PageDown => self.move_selection(10),
            KeyCode::PageUp => self.move_selection(-10),
            KeyCode::Char('s') if self.active_module_id() == Some(ModuleId::Systemctl) => {
                self.systemctl.scope = self.systemctl.scope.toggle();
                self.systemctl.selected = 0;
                self.systemctl.detail_unit = None;
                self.refresh_active();
            }
            KeyCode::Char('l') if self.active_module_id() == Some(ModuleId::Systemctl) => {
                if let Some(unit) = self.systemctl.selected_unit(&self.filter) {
                    let name = unit.unit.clone();
                    if let Some(idx) = self.registry.index_of(ModuleId::Journalctl) {
                        self.journalctl.unit_filter = Some(name);
                        self.journalctl.selected = 0;
                        self.switch_module(idx);
                    }
                }
            }
            KeyCode::Char('p') if self.active_module_id() == Some(ModuleId::Journalctl) => {
                self.journalctl.cycle_priority();
                self.journalctl.selected = 0;
                self.refresh_active();
            }
            KeyCode::Char('u') if self.active_module_id() == Some(ModuleId::Journalctl) => {
                self.journalctl.unit_filter = None;
                self.journalctl.selected = 0;
                self.refresh_active();
            }
            KeyCode::Char('[') if self.active_module_id() == Some(ModuleId::Journalctl) => {
                self.journalctl.boot_offset -= 1;
                self.journalctl.selected = 0;
                self.refresh_active();
            }
            KeyCode::Char(']')
                if self.active_module_id() == Some(ModuleId::Journalctl)
                    && self.journalctl.boot_offset < 0 =>
            {
                self.journalctl.boot_offset += 1;
                self.journalctl.selected = 0;
                self.refresh_active();
            }
            _ => {}
        }
    }

    fn active_list_len_and_mut(&mut self) -> (usize, Option<&mut usize>) {
        let filter = self.filter.clone();
        match self.active_module_id() {
            Some(ModuleId::Systemctl) => (
                self.systemctl.filtered_indices(&filter).len(),
                Some(&mut self.systemctl.selected),
            ),
            Some(ModuleId::Journalctl) => (
                self.journalctl.filtered_indices(&filter).len(),
                Some(&mut self.journalctl.selected),
            ),
            Some(ModuleId::Resolvectl) => (
                self.resolvectl.filtered_indices(&filter).len(),
                Some(&mut self.resolvectl.selected),
            ),
            Some(ModuleId::Loginctl) => (
                self.loginctl.filtered_indices(&filter).len(),
                Some(&mut self.loginctl.selected),
            ),
            Some(ModuleId::Networkctl) => (
                self.networkctl.filtered_indices(&filter).len(),
                Some(&mut self.networkctl.selected),
            ),
            Some(ModuleId::Coredumpctl) => (
                self.coredumpctl.filtered_indices(&filter).len(),
                Some(&mut self.coredumpctl.selected),
            ),
            Some(id) => {
                if let Some(state) = self.kv_state_mut(id) {
                    (state.filtered_indices(&filter).len(), Some(&mut state.selected))
                } else {
                    (0, None)
                }
            }
            None => (0, None),
        }
    }

    fn clamp_active(&mut self) {
        let (len, sel) = self.active_list_len_and_mut();
        if let Some(selected) = sel {
            if len == 0 {
                *selected = 0;
            } else if *selected >= len {
                *selected = len - 1;
            }
        }
        if self.active_module_id() == Some(ModuleId::Systemctl) {
            self.update_systemctl_detail();
        }
    }

    fn move_selection(&mut self, delta: isize) {
        let (len, sel) = self.active_list_len_and_mut();
        if let Some(selected) = sel
            && len > 0
        {
            *selected = (*selected as isize + delta).clamp(0, len as isize - 1) as usize;
        }
        if self.active_module_id() == Some(ModuleId::Systemctl) {
            self.update_systemctl_detail();
        }
    }

    fn jump_selection(&mut self, end: bool) {
        let (len, sel) = self.active_list_len_and_mut();
        if let Some(selected) = sel {
            *selected = if end && len > 0 { len - 1 } else { 0 };
        }
        if self.active_module_id() == Some(ModuleId::Systemctl) {
            self.update_systemctl_detail();
        }
    }

    fn open_actions_menu(&mut self) {
        let Some(id) = self.active_module_id() else {
            return;
        };
        match id {
            ModuleId::Systemctl => {
                if let Some(unit) = self.systemctl.selected_unit(&self.filter) {
                    self.modal = Modal::ActionMenu {
                        title: unit.unit.clone(),
                        actions: self.systemctl.actions_for_unit(unit),
                        selected: 0,
                    };
                }
            }
            ModuleId::Journalctl => {
                self.modal = Modal::ActionMenu {
                    title: "journalctl".to_string(),
                    actions: self.journalctl.actions(),
                    selected: 0,
                };
            }
            ModuleId::Resolvectl => {
                if let Some(section) = self.resolvectl.selected_section(&self.filter) {
                    self.modal = Modal::ActionMenu {
                        title: section.title.clone(),
                        actions: self.resolvectl.actions_for_section(section),
                        selected: 0,
                    };
                }
            }
            ModuleId::Loginctl => {
                if let Some(session) = self.loginctl.selected_session(&self.filter) {
                    self.modal = Modal::ActionMenu {
                        title: format!("session {}", session.id),
                        actions: self.loginctl.actions_for_session(session),
                        selected: 0,
                    };
                }
            }
            ModuleId::Hostnamectl => {
                let host = self
                    .hostnamectl
                    .entries
                    .iter()
                    .find(|e| e.key.eq_ignore_ascii_case("Static hostname"))
                    .map(|e| e.value.clone())
                    .unwrap_or_default();
                self.modal = Modal::ActionMenu {
                    title: "hostnamectl".to_string(),
                    actions: hostnamectl::actions(&host),
                    selected: 0,
                };
            }
            ModuleId::Timedatectl => {
                self.modal = Modal::ActionMenu {
                    title: "timedatectl".to_string(),
                    actions: timedatectl::actions(),
                    selected: 0,
                };
            }
            ModuleId::Networkctl => {
                if let Some(link) = self.networkctl.selected_link(&self.filter) {
                    self.modal = Modal::ActionMenu {
                        title: link.link.clone(),
                        actions: self.networkctl.actions_for_link(link),
                        selected: 0,
                    };
                }
            }
            ModuleId::Localectl => {
                self.modal = Modal::ActionMenu {
                    title: "localectl".to_string(),
                    actions: localectl::actions(),
                    selected: 0,
                };
            }
            ModuleId::Coredumpctl => {
                if let Some(dump) = self.coredumpctl.selected_dump(&self.filter) {
                    self.modal = Modal::ActionMenu {
                        title: format!("coredump {}", dump.pid),
                        actions: self.coredumpctl.actions_for_dump(dump),
                        selected: 0,
                    };
                }
            }
            ModuleId::Bootctl => {
                self.modal = Modal::ActionMenu {
                    title: "bootctl".to_string(),
                    actions: bootctl::actions(),
                    selected: 0,
                };
            }
        }
    }

    fn request_action(&mut self, action: ActionSpec) {
        if let Some(input_spec) = &action.input {
            let value = input_spec.default_value.clone();
            self.modal = Modal::InputPrompt {
                action,
                value,
                empty_error: false,
            };
            return;
        }
        let decision = evaluate_gate(&action, self.config.safety_mode, self.config.dry_run);
        match decision {
            GateDecision::ExecuteNow => self.execute_action(action),
            GateDecision::BlockedReadOnly { reason } => {
                self.last_command = action.preview_command();
                self.modal = Modal::Notice {
                    title: "Action Blocked (READ-ONLY)".to_string(),
                    body: format!(
                        "{reason}\n\nCommand preview:\n  {}",
                        action.preview_command()
                    ),
                    is_error: true,
                };
            }
            GateDecision::RequireSingleConfirm | GateDecision::RequireDoubleConfirm => {
                if let Some(confirm) = ConfirmationState::from_action(action, &decision) {
                    self.modal = Modal::Confirm(confirm);
                }
            }
        }
    }

    fn cycle_active_preset(&mut self) {
        match self.active_module_id() {
            Some(ModuleId::Systemctl) => {
                self.systemctl.preset = self.systemctl.preset.next();
                self.systemctl.selected = 0;
                self.clamp_active();
            }
            Some(ModuleId::Journalctl) => {
                self.journalctl.preset = self.journalctl.preset.next();
                self.journalctl.selected = 0;
                self.clamp_active();
            }
            Some(ModuleId::Resolvectl) => {
                self.resolvectl.preset = self.resolvectl.preset.next();
                self.resolvectl.selected = 0;
                self.clamp_active();
            }
            Some(ModuleId::Networkctl) => {
                self.networkctl.preset = self.networkctl.preset.next();
                self.networkctl.selected = 0;
                self.clamp_active();
            }
            Some(ModuleId::Loginctl) => {
                self.loginctl.preset = self.loginctl.preset.next();
                self.loginctl.selected = 0;
                self.clamp_active();
            }
            _ => {}
        }
    }

    fn attempt_revert(&mut self, idx: usize) {
        let Some(entry) = self.history.entries().get(idx).cloned() else {
            return;
        };
        let current = entry
            .revert
            .as_ref()
            .and_then(|plan| check_current_value(&self.runner, &plan.check));
        match evaluate_revert(&entry, current.as_deref()) {
            RevertDecision::AlreadyRestored { value } => {
                self.modal = Modal::Notice {
                    title: "No Revert Needed".to_string(),
                    body: format!(
                        "Current value for `{}` is already `{value}`.\n\nOriginal command:\n  {}",
                        entry.target, entry.executed_command
                    ),
                    is_error: false,
                };
            }
            RevertDecision::NotRevertible { reason } => {
                self.modal = Modal::Notice {
                    title: "Cannot Auto-Revert".to_string(),
                    body: format!("{reason}\n\nCommand:\n  {}", entry.executed_command),
                    is_error: true,
                };
            }
            RevertDecision::NeedsRevert { current, previous } => {
                if let Some(plan) = entry.revert {
                    let mut action =
                        plan.to_action_spec(format!("revert {}", entry.action_label), &previous);
                    action.description = format!(
                        "Current value `{current}` differs from previous `{previous}`. Restore?"
                    );
                    self.request_action(action);
                }
            }
        }
    }

    fn execute_action(&mut self, action: ActionSpec) {
        let (prev_val, new_val, revert_plan) = if action.risk != crate::safety::RiskLevel::Read {
            capture_before_action(&self.runner, &action)
        } else {
            (None, None, None)
        };
        let res = match action.risk {
            crate::safety::RiskLevel::Read => {
                let refs: Vec<&str> = action.args.iter().map(String::as_str).collect();
                self.runner.run_read(&action.program, &refs)
            }
            _ => self.runner.run_action(&action.program, &action.args),
        };
        match res {
            Ok(out) => {
                self.last_command = out.command_line.clone();
                self.last_elapsed = out.elapsed;
                if action.risk != crate::safety::RiskLevel::Read && out.success {
                    self.history.record(
                        &action,
                        prev_val,
                        new_val,
                        self.config.dry_run,
                        revert_plan,
                    );
                }
                let body = if !out.stdout.trim().is_empty() {
                    out.stdout.trim().to_string()
                } else if !out.stderr.trim().is_empty() {
                    out.stderr.trim().to_string()
                } else {
                    "Command completed with no output.".to_string()
                };
                if !out.success && is_privilege_error(&out) && !is_running_as_root() {
                    if CommandRunner::is_binary_available("sudo") {
                        self.modal = Modal::ElevatePrompt {
                            action,
                            error_message: body,
                        };
                    } else {
                        self.modal = Modal::Notice {
                            title: format!("Privileges Required: {}", action.label),
                            body: format!(
                                "{body}\n\nThis command requires root/polkit privileges, and `sudo` was not found on PATH."
                            ),
                            is_error: true,
                        };
                    }
                    return;
                }
                self.modal = Modal::Notice {
                    title: if out.success {
                        format!("OK: {}", action.label)
                    } else {
                        format!("Failed: {}", action.label)
                    },
                    body,
                    is_error: !out.success,
                };
                if action.risk != crate::safety::RiskLevel::Read && !self.config.dry_run {
                    self.refresh_active();
                }
            }
            Err(e) => {
                self.modal = Modal::Notice {
                    title: format!("Error: {}", action.label),
                    body: e.to_string(),
                    is_error: true,
                };
            }
        }
    }

    pub fn finish_sudo(&mut self, action: &ActionSpec, result: Result<Option<i32>, String>) {
        self.last_command = format!("sudo {}", action.preview_command());
        match result {
            Ok(Some(0)) => {
                self.modal = Modal::Notice {
                    title: format!("OK (sudo): {}", action.label),
                    body: format!("Elevated command succeeded:\n  {}", self.last_command),
                    is_error: false,
                };
                if action.risk != crate::safety::RiskLevel::Read {
                    self.refresh_active();
                }
            }
            Ok(code) => {
                self.modal = Modal::Notice {
                    title: format!("Failed (sudo): {}", action.label),
                    body: format!(
                        "Elevated command exited with code {code:?}:\n  {}",
                        self.last_command
                    ),
                    is_error: true,
                };
            }
            Err(e) => {
                self.modal = Modal::Notice {
                    title: format!("Error (sudo): {}", action.label),
                    body: format!("Failed to invoke sudo: {e}"),
                    is_error: true,
                };
            }
        }
    }
}
