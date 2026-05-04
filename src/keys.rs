use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

pub enum KeyAction {
    Quit,
    Next,
    Prev,
    Rescan,
    Connect,
    Forget,
    Qr,
    CycleTab,
    ToggleHelp,
    FocusList,
    FocusTabs,
    None,
}

pub fn key_to_action(key: KeyEvent) -> KeyAction {
    if key.modifiers.contains(KeyModifiers::CONTROL) {
        if let KeyCode::Char('c') = key.code {
            return KeyAction::Quit;
        }
    }
    match key.code {
        KeyCode::Esc | KeyCode::Char('q') => KeyAction::Quit,
        KeyCode::Char('j') | KeyCode::Down => KeyAction::Next,
        KeyCode::Char('k') | KeyCode::Up => KeyAction::Prev,
        KeyCode::Char('h') | KeyCode::Left => KeyAction::FocusList,
        KeyCode::Char('l') | KeyCode::Right => KeyAction::FocusTabs,
        KeyCode::Char('r') => KeyAction::Rescan,
        KeyCode::Char('c') => KeyAction::Connect,
        KeyCode::Char('d') => KeyAction::Forget,
        KeyCode::Char('Q') => KeyAction::Qr,
        KeyCode::Tab => KeyAction::CycleTab,
        KeyCode::Char('?') => KeyAction::ToggleHelp,
        _ => KeyAction::None,
    }
}
