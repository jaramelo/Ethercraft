//! Key remapping: each action has a default key, and the player may move it to
//! another one. Keys are stored by name so the settings file stays readable.
use std::collections::BTreeMap;
use winit::keyboard::KeyCode;

pub const ACTIONS: [(KeyCode, &str); 24] = [
    (KeyCode::KeyW, "Andar para a frente"),
    (KeyCode::KeyS, "Andar para trás"),
    (KeyCode::KeyA, "Andar para a esquerda"),
    (KeyCode::KeyD, "Andar para a direita"),
    (KeyCode::Space, "Pular"),
    (KeyCode::ShiftLeft, "Agachar"),
    (KeyCode::ControlLeft, "Correr"),
    (KeyCode::KeyR, "Minerar / recarregar"),
    (KeyCode::KeyF, "Interagir"),
    (KeyCode::KeyE, "Inventário"),
    (KeyCode::KeyQ, "Largar item"),
    (KeyCode::KeyZ, "Tamanho do bloco"),
    (KeyCode::KeyX, "Drone: soltar e recolher"),
    (KeyCode::KeyV, "1ª / 3ª pessoa"),
    (KeyCode::KeyB, "Visão orbital"),
    (KeyCode::KeyP, "Gravar marcador"),
    (KeyCode::KeyM, "Mapa"),
    (KeyCode::KeyN, "Navegação"),
    (KeyCode::KeyK, "Dossiê"),
    (KeyCode::KeyJ, "Vesper: objetivo"),
    (KeyCode::KeyT, "Chat"),
    (KeyCode::KeyG, "Voar (criativo)"),
    (KeyCode::KeyO, "Vesper: explorar"),
    (KeyCode::KeyU, "Demiurgo (menu)"),
];

pub fn key_name(code: KeyCode) -> String {
    let name = format!("{code:?}");
    name.strip_prefix("Key").or(name.strip_prefix("Digit")).map_or(name.clone(), str::to_string)
}

/// Words after which a lone capital letter names a key.
const KEY_WORDS: [&str; 9] = ["tecla ", "com ", "Abra ", "Use ", "aperte ", "Aperte ", "· ", "(", "["];

/// Moved actions only: default key name → chosen key name.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(transparent)]
pub struct KeyMap(BTreeMap<String, String>);

impl KeyMap {
    /// Name of the key that triggers `action` now.
    pub fn key_of(&self, action: usize) -> String {
        let default = key_name(ACTIONS[action].0);
        self.0.get(&default).cloned().unwrap_or(default)
    }

    /// Key that now does what `default` does in the default layout.
    /// The key as a sentence names it ("Space" reads "Espaço").
    pub fn say(&self, default: &str) -> String {
        spoken(&self.now(default))
    }

    pub fn now(&self, default: &str) -> String {
        ACTIONS.iter().position(|(code, _)| key_name(*code) == default).map_or(default.to_string(), |i| self.key_of(i))
    }

    /// A prompt written with the default keys ("F: coletar", "mapa (M)")
    /// rewritten with the keys the player chose.
    pub fn prompt<'a>(&self, text: &'a str) -> std::borrow::Cow<'a, str> {
        if self.0.is_empty() {
            return text.into();
        }
        let mut out = String::with_capacity(text.len());
        for (at, c) in text.char_indices() {
            let rest = &text[at + c.len_utf8()..];
            let alone = !text[..at].chars().next_back().is_some_and(char::is_alphanumeric)
                && !rest.chars().next().is_some_and(char::is_alphanumeric);
            // "A" is also a Portuguese word, so it only counts before a colon.
            // "O" is one too.
            let named = rest.starts_with(':') || !matches!(c, 'A' | 'O') && KEY_WORDS.iter().any(|w| text[..at].ends_with(w));
            if c.is_ascii_uppercase() && alone && named {
                out.push_str(&self.now(&c.to_string()));
            } else {
                out.push(c);
            }
        }
        out.into()
    }

    /// The default key of the action bound to `pressed`; keys without an
    /// action pass through, and a key whose action moved away does nothing.
    pub fn translate(&self, pressed: KeyCode) -> Option<KeyCode> {
        let name = key_name(pressed);
        if let Some(i) = (0..ACTIONS.len()).find(|i| self.key_of(*i) == name) {
            return Some(ACTIONS[i].0);
        }
        (!ACTIONS.iter().any(|(code, _)| *code == pressed)).then_some(pressed)
    }

    /// Moves `action` to `key`; an action already there takes the old key.
    /// Keys the game reserves (Esc, F1–F12, numbers, arrows…) are refused.
    pub fn bind(&mut self, action: usize, key: KeyCode) -> bool {
        use KeyCode::*;
        let name = key_name(key);
        let reserved = matches!(
            key,
            Escape | Tab | Enter | Slash | ArrowUp | ArrowDown | ArrowLeft | ArrowRight | ShiftRight | ControlRight
                | F1 | F2 | F3 | F4 | F5 | F6 | F7 | F8 | F9 | F10 | F11 | F12
        ) || format!("{key:?}").starts_with("Digit");
        if reserved {
            return false;
        }
        let old = self.key_of(action);
        if let Some(other) = (0..ACTIONS.len()).find(|i| *i != action && self.key_of(*i) == name) {
            self.set(other, old);
        }
        self.set(action, name);
        true
    }

    fn set(&mut self, action: usize, name: String) {
        let default = key_name(ACTIONS[action].0);
        if name == default {
            self.0.remove(&default);
        } else {
            self.0.insert(default, name);
        }
    }

    pub fn reset(&mut self) {
        self.0.clear();
    }

    /// Everything under the right hand, for who holds the mouse in the left.
    /// What was on those keys goes to the ones left free.
    pub fn left_handed(&mut self) {
        use KeyCode::*;
        self.reset();
        for (default, key) in [(KeyW, KeyI), (KeyS, KeyK), (KeyA, KeyJ), (KeyD, KeyL), (KeyF, KeyO), (KeyE, KeyU), (KeyR, KeyP), (KeyQ, KeyY)] {
            let action = ACTIONS.iter().position(|(code, _)| *code == default);
            let bound = action.is_some_and(|i| self.bind(i, key));
            debug_assert!(bound, "{default:?}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prompts_name_the_key_the_player_chose() {
        let mut map = KeyMap::default();
        let text = "F: coletar · abra o mapa (M). A nave desce com F; Meta: Forjar";
        assert_eq!(map.prompt(text), text);
        assert!(map.bind(8, KeyCode::KeyY) && map.bind(16, KeyCode::KeyL));
        assert_eq!(map.prompt(text), "Y: coletar · abra o mapa (L). A nave desce com Y; Meta: Forjar");
    }

    #[test]
    fn the_left_handed_set_keeps_every_action_on_a_key_of_its_own() {
        let mut map = KeyMap::default();
        map.bind(0, KeyCode::KeyH);
        map.left_handed();
        let keys: std::collections::BTreeSet<_> = (0..ACTIONS.len()).map(|i| map.key_of(i)).collect();
        assert_eq!(keys.len(), ACTIONS.len());
        for (pressed, does) in [(KeyCode::KeyI, KeyCode::KeyW), (KeyCode::KeyJ, KeyCode::KeyA), (KeyCode::KeyO, KeyCode::KeyF), (KeyCode::KeyS, KeyCode::KeyK)] {
            assert_eq!(map.translate(pressed), Some(does));
        }
    }

    #[test]
    fn moved_keys_swap_translate_and_survive_saving() {
        let mut map = KeyMap::default();
        assert_eq!(map.translate(KeyCode::KeyW), Some(KeyCode::KeyW));
        assert!(map.bind(0, KeyCode::ArrowUp) == false && !map.bind(0, KeyCode::Escape));
        // W → Y (free key): Y walks, W does nothing.
        assert!(map.bind(0, KeyCode::KeyY));
        assert_eq!(map.translate(KeyCode::KeyY), Some(KeyCode::KeyW));
        assert_eq!(map.translate(KeyCode::KeyW), None);
        // S → A's key: the two swap, no action is left without a key.
        assert!(map.bind(1, KeyCode::KeyA));
        assert_eq!(map.translate(KeyCode::KeyA), Some(KeyCode::KeyS));
        assert_eq!(map.translate(KeyCode::KeyS), Some(KeyCode::KeyA));
        assert_eq!(map.translate(KeyCode::Escape), Some(KeyCode::Escape));
        let back: KeyMap = ron::from_str(&ron::to_string(&map).unwrap()).unwrap();
        assert_eq!(back, map);
        map.reset();
        assert_eq!(map, KeyMap::default());
    }
}

pub fn spoken(key: &str) -> String {
    match key {
        "Space" => "Espaço",
        "ShiftLeft" => "Shift",
        "ControlLeft" => "Ctrl",
        other => other,
    }
    .to_owned()
}
