use crossterm::event::{KeyCode, KeyEvent};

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
    None,
}

pub fn key_to_action(key: KeyEvent) -> KeyAction {
    match key.code {
        KeyCode::Char('q') => KeyAction::Quit,
        KeyCode::Char('j') | KeyCode::Down => KeyAction::Next,
        KeyCode::Char('k') | KeyCode::Up => KeyAction::Prev,
        KeyCode::Char('r') => KeyAction::Rescan,
        KeyCode::Char('c') => KeyAction::Connect,
        KeyCode::Char('d') => KeyAction::Forget,
        KeyCode::Char('Q') => KeyAction::Qr,
        KeyCode::Tab => KeyAction::CycleTab,
        KeyCode::Char('?') => KeyAction::ToggleHelp,
        _ => KeyAction::None,
    }
}
