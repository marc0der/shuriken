//! The steady grid of `specs/015-steady-grid.md`: halfway through `focus-duration` after a change,
//! read from the element tree.

use std::time::Duration;

use shuriken::app::{Action, App};
use shuriken::ui::{self, AppWindow, BrowseModels, Theme};
use slint::ComponentHandle;
use xtask::profiles::PROFILES;

use crate::harness;
use crate::screens::{self, press, select_series};
use crate::tree::ElementTree;

/// The element trees of `window` halfway through `Theme.focus-duration` after `change` acts on
/// `app` and `ui::sync` shows it, and once every animation has finished.
fn midway_and_settled(
    window: &AppWindow,
    app: &mut App,
    models: &BrowseModels,
    change: impl FnOnce(&mut App),
) -> (ElementTree, ElementTree) {
    // Reading the tree evaluates every animated property, so the change animates from it.
    let _ = ElementTree::read(window);
    change(app);
    ui::sync(window, app, models);
    let focus_duration = window.global::<Theme>().get_focus_duration();
    harness::advance_animations(Duration::from_millis(focus_duration.unsigned_abs() / 2));
    let midway = ElementTree::read(window);
    harness::finish_animations();
    let settled = ElementTree::read(window);
    (midway, settled)
}

/// The `y` of each episode card of `tree`, in tree order.
fn card_tops(tree: &ElementTree) -> Vec<f32> {
    tree.named("::episode-card")
        .map(|node| node.rect.y)
        .collect()
}

#[test]
fn ut20_a_scroll_within_a_season_slides_the_cards() {
    let library = screens::test_library();
    for profile in PROFILES {
        let mut app = App::new(&library.folder, Some(library.home.path()));
        let (window, models) = screens::browse_with_models(&mut app, profile, |app| {
            app.finish_scan(library.videos.clone());
            select_series(app, "One Piece");
            press(app, &[Action::Confirm]);
        });
        for _ in 1..window.get_grid_rows() {
            press(&mut app, &[Action::Down]);
        }
        let theme = window.global::<Theme>();
        let row_pitch = theme.get_card_height() + theme.get_tile_gap();

        for action in [Action::Down, Action::PageDown, Action::PageUp] {
            let at = format!("{action:?} at {}", profile.name);
            let row_before = app.first_row();
            let (midway, settled) =
                midway_and_settled(&window, &mut app, &models, |app| press(app, &[action]));
            let rows_scrolled = app.first_row() as f32 - row_before as f32;
            assert_ne!(rows_scrolled, 0.0, "{at}: the grid does not scroll");
            let distance = rows_scrolled * row_pitch;

            let (midway_tops, settled_tops) = (card_tops(&midway), card_tops(&settled));
            assert!(!settled_tops.is_empty(), "{at}: no card shows");
            assert_eq!(midway_tops.len(), settled_tops.len(), "{at}");
            for (card, (midway_y, settled_y)) in midway_tops.iter().zip(&settled_tops).enumerate() {
                let share_left = (midway_y - settled_y) / distance;
                assert!(
                    share_left > 0.0 && share_left < 1.0,
                    "{at}: card {card} is {share_left} of the {distance} px scroll from its \
                     place midway, not between its old and new places"
                );
            }
        }
    }
}
