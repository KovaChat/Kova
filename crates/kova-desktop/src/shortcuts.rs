//! Shortcuts that differ where a browser keeps the usual ones for itself.

pub struct Shortcut {
    pub keys: &'static str,
    pub label: &'static str,
}

#[cfg(not(target_family = "wasm"))]
pub const OPEN_JOIN: Shortcut = Shortcut {
    keys: "ctrl-n",
    label: "Ctrl+N",
};
#[cfg(target_family = "wasm")]
pub const OPEN_JOIN: Shortcut = Shortcut {
    keys: "alt-n",
    label: "Alt+N",
};

#[cfg(not(target_family = "wasm"))]
pub const TAG_GIF: Shortcut = Shortcut {
    keys: "ctrl-t",
    label: "Ctrl+T",
};
#[cfg(target_family = "wasm")]
pub const TAG_GIF: Shortcut = Shortcut {
    keys: "alt-t",
    label: "Alt+T",
};
