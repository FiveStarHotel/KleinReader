//! Normalize only application keyboard commands, after widget dispatch.
//! Keep logical Latin bindings (including remapped Latin layouts); translate
//! non-Latin character keys using Iced's physical-key fallback.

use iced::keyboard::{Key, Modifiers, key::{Code, Physical}};

pub(super) fn reserved_modifiers(modifiers: Modifiers) -> bool {
    modifiers.alt() || (!cfg!(target_os = "macos") && modifiers.logo())
}

pub(super) fn command_key(key: Key, physical: Physical, modifiers: Modifiers) -> Key {
    if !modifiers.command() || reserved_modifiers(modifiers) {
        return key;
    }
    let Key::Character(ref value) = key else {
        // Named navigation, IME process keys and unidentified events are not text.
        return key;
    };
    let mut chars = value.chars();
    let Some(c) = chars.next() else { return key; };
    if chars.next().is_some() || c.is_control() {
        // Do not reinterpret a composed text sequence as a command.
        return key;
    }
    if c.is_ascii() {
        return Key::Character(c.to_ascii_lowercase().to_string().into());
    }
    // Iced implements the same translation for text-field editing shortcuts,
    // but its to_latin covers only letters and the top-row digits.
    let fallback = match physical {
        Physical::Code(Code::Comma) => Some(','),
        Physical::Code(Code::Equal | Code::NumpadEqual) => Some('='),
        Physical::Code(Code::NumpadAdd) => Some('+'),
        Physical::Code(Code::Minus | Code::NumpadSubtract) => Some('-'),
        Physical::Code(Code::Numpad0) => Some('0'),
        Physical::Code(Code::Numpad1) => Some('1'),
        Physical::Code(Code::Numpad2) => Some('2'),
        Physical::Code(Code::Numpad3) => Some('3'),
        _ => key.to_latin(physical).filter(char::is_ascii),
    };
    fallback.map(|c| Key::Character(c.to_ascii_lowercase().to_string().into())).unwrap_or(key)
}

#[cfg(test)]
mod tests {
    use super::*;
    use iced::keyboard::key::{Named, NativeCode};

    #[test]
    fn every_character_shortcut_is_layout_independent() {
        // RU JCUKEN label, US key position, normalized command.
        let commands = [
            ("f", "\u{430}", Code::KeyF), ("g", "\u{43f}", Code::KeyG),
            ("o", "\u{449}", Code::KeyO), ("w", "\u{446}", Code::KeyW),
            ("p", "\u{437}", Code::KeyP), ("e", "\u{443}", Code::KeyE),
            ("b", "\u{438}", Code::KeyB), ("c", "\u{441}", Code::KeyC),
            ("a", "\u{444}", Code::KeyA), (",", "\u{431}", Code::Comma),
            ("=", "=", Code::Equal), ("+", "+", Code::NumpadAdd),
            ("-", "-", Code::Minus), ("-", "-", Code::NumpadSubtract),
            ("0", "0", Code::Digit0), ("1", "1", Code::Digit1),
            ("2", "2", Code::Digit2), ("3", "3", Code::Digit3),
            ("0", "0", Code::Numpad0), ("1", "1", Code::Numpad1),
            ("2", "2", Code::Numpad2), ("3", "3", Code::Numpad3),
        ];
        for (latin, ru, code) in commands {
            for modifiers in [Modifiers::COMMAND, Modifiers::COMMAND | Modifiers::SHIFT] {
                for label in [latin.to_owned(), ru.to_owned(), latin.to_uppercase(), ru.to_uppercase()] {
                    assert_eq!(
                        command_key(Key::Character(label.clone().into()), Physical::Code(code), modifiers),
                        Key::Character(latin.into()), "{label} {code:?} {modifiers:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn ordinary_input_altgr_ime_and_named_keys_are_not_translated() {
        let cyrillic = Key::Character("\u{430}".into());
        for modifiers in [Modifiers::NONE, Modifiers::SHIFT, Modifiers::COMMAND | Modifiers::ALT] {
            assert_eq!(command_key(cyrillic.clone(), Physical::Code(Code::KeyF), modifiers), cyrillic);
        }
        for key in [Key::Character("\u{430}\u{431}".into()), Key::Character("\u{0001}".into()),
                    Key::Unidentified, Key::Named(Named::Process)] {
            assert_eq!(command_key(key.clone(), Physical::Code(Code::KeyF), Modifiers::COMMAND), key);
        }
        for named in [Named::Tab, Named::F3, Named::F5, Named::Enter, Named::Escape,
                      Named::ArrowUp, Named::ArrowDown, Named::ArrowLeft, Named::ArrowRight,
                      Named::PageUp, Named::PageDown, Named::Space, Named::Home, Named::End,
                      Named::Backspace] {
            let key=Key::Named(named);
            assert_eq!(command_key(key.clone(), Physical::Unidentified(NativeCode::Unidentified),
                                   Modifiers::COMMAND | Modifiers::SHIFT), key);
        }
        // Honor the logical binding for an alternative ASCII layout.
        assert_eq!(command_key(Key::Character("q".into()), Physical::Code(Code::KeyF),
                               Modifiers::COMMAND), Key::Character("q".into()));
        assert!(reserved_modifiers(Modifiers::COMMAND | Modifiers::ALT));
    }
}
