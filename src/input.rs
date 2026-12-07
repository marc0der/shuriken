//! Keyboard, gamepad and touch events to the shared `Action`.

use crate::app::Action;

/// Maps the text of a Slint key event to its action, per the keyboard column of `rules/ui.md`.
#[must_use]
pub fn map_key(text: &str) -> Option<Action> {
    match text {
        "\u{F700}" => Some(Action::Up),
        "\u{F701}" => Some(Action::Down),
        "\u{F702}" => Some(Action::Left),
        "\u{F703}" => Some(Action::Right),
        "\u{F72C}" => Some(Action::PageUp),
        "\u{F72D}" => Some(Action::PageDown),
        "\n" | " " => Some(Action::Confirm),
        "\u{1b}" | "\u{8}" => Some(Action::Back),
        "y" => Some(Action::ToggleInfo),
        "x" => Some(Action::Snapshot),
        "q" => Some(Action::Quit),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn up_arrow_maps_to_up() {
        assert_eq!(map_key("\u{F700}"), Some(Action::Up));
    }

    #[test]
    fn down_arrow_maps_to_down() {
        assert_eq!(map_key("\u{F701}"), Some(Action::Down));
    }

    #[test]
    fn left_arrow_maps_to_left() {
        assert_eq!(map_key("\u{F702}"), Some(Action::Left));
    }

    #[test]
    fn right_arrow_maps_to_right() {
        assert_eq!(map_key("\u{F703}"), Some(Action::Right));
    }

    #[test]
    fn page_up_maps_to_page_up() {
        assert_eq!(map_key("\u{F72C}"), Some(Action::PageUp));
    }

    #[test]
    fn page_down_maps_to_page_down() {
        assert_eq!(map_key("\u{F72D}"), Some(Action::PageDown));
    }

    #[test]
    fn enter_maps_to_confirm() {
        assert_eq!(map_key("\n"), Some(Action::Confirm));
    }

    #[test]
    fn space_maps_to_confirm() {
        assert_eq!(map_key(" "), Some(Action::Confirm));
    }

    #[test]
    fn escape_maps_to_back() {
        assert_eq!(map_key("\u{1b}"), Some(Action::Back));
    }

    #[test]
    fn backspace_maps_to_back() {
        assert_eq!(map_key("\u{8}"), Some(Action::Back));
    }

    #[test]
    fn y_maps_to_toggle_info() {
        assert_eq!(map_key("y"), Some(Action::ToggleInfo));
    }

    #[test]
    fn x_maps_to_snapshot() {
        assert_eq!(map_key("x"), Some(Action::Snapshot));
    }

    #[test]
    fn q_maps_to_quit() {
        assert_eq!(map_key("q"), Some(Action::Quit));
    }

    #[test]
    fn unmapped_key_maps_to_no_action() {
        assert_eq!(map_key("a"), None);
        assert_eq!(map_key(""), None);
    }
}
