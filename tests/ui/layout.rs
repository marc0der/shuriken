//! Layout checks on a render's element tree (`specs/003-ui-test-harness.md`, FR-8).

use std::fmt;

use xtask::profiles::Profile;

use crate::tree::{ElementTree, Node, Rect};

/// How far, in logical pixels, a rect may pass a bound before a check counts it.
pub(crate) const TOLERANCE: f32 = 0.01;

/// The smallest width and height of an element that takes taps, in reference pixels at 1280×800,
/// which scale with the window's height (`rules/ui.md`, RULE-101, and
/// `specs/005-browse-screen.md`, the FR-8 override of 003).
const MIN_TOUCH_TARGET: f32 = 48.0;

/// The window height, in logical pixels, at which one reference pixel is one logical pixel.
pub(crate) const REFERENCE_HEIGHT: f32 = 800.0;

/// How far a focused element's drop shadow reaches beyond the element, in logical pixels: moved
/// down by `y`, and `blur` beyond that on every side (`specs/005-browse-screen.md`, Fit rules).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct FocusGrowth {
    pub blur: f32,
    pub y: f32,
    /// The id suffix of the clipping ancestors, such as `::grid-area`, that may cut a focused
    /// element's shadow, and its scaled edge at their bottom (`specs/015-steady-grid.md`, UI
    /// tests). The window may cut only the skip hint's shadow (`specs/019-skip-hints.md`, Fit
    /// rules).
    pub shadow_cut_by: Option<&'static str>,
}

impl FocusGrowth {
    /// For a window whose scaled elements draw no shadow, or whose skip hint draws a shadow the
    /// window may cut (`specs/019-skip-hints.md`, Fit rules).
    pub(crate) const NO_SHADOW: Self = Self {
        blur: 0.0,
        y: 0.0,
        shadow_cut_by: None,
    };
}

/// A layout check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Check {
    /// An element extends outside its parent or the window, or a focused element, as drawn at its
    /// scale with its shadow, extends outside the window or an ancestor that clips. An ancestor
    /// named by `FocusGrowth::shadow_cut_by` bounds only the top and sides of the scaled element.
    /// Layouts and tap areas draw nothing, so the check skips them, but they still bound the
    /// elements in them.
    Clipped,
    /// Two siblings in a layout cover each other.
    Overlap,
    /// A must-fit text is cut short, wrapped, or drawn by no element.
    Elided,
    /// An element that takes taps is smaller than `MIN_TOUCH_TARGET` reference pixels.
    TouchTarget,
    /// A text that wraps holds a word wider than its box, so the word breaks across lines
    /// (`specs/005-browse-screen.md`, FR-15).
    SplitWord,
}

impl fmt::Display for Check {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Clipped => "clipped",
            Self::Overlap => "overlap",
            Self::Elided => "elided",
            Self::TouchTarget => "touch target",
            Self::SplitWord => "split word",
        })
    }
}

/// A layout fault: the check that found it, the names of the elements involved and, for the
/// elided and split word checks, the text.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Violation {
    pub check: Check,
    pub elements: Vec<String>,
    pub text: Option<String>,
}

impl fmt::Display for Violation {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}: ", self.check)?;
        if self.elements.is_empty() {
            formatter.write_str("no element")?;
        } else {
            formatter.write_str(&self.elements.join(", "))?;
        }
        if let Some(text) = &self.text {
            write!(formatter, " holding {text:?}")?;
        }
        Ok(())
    }
}

/// Runs the layout checks on `tree`. Each of `must_fit` must be drawn whole by a visible text
/// element. An element whose id ends with one of `allowed_cut`, such as `::list-row`, may extend
/// outside its parent and the window when that parent clips. Its children may extend outside the
/// window with it, but must fit their parents. A focused element, one scaled above 1, grows by
/// its scale and by `focus_growth` and is never cut, even when it is allowed to be, except by
/// the ancestors `focus_growth` lets cut its shadow and its bottom.
pub(crate) fn check_layout(
    tree: &ElementTree,
    must_fit: &[&str],
    allowed_cut: &[&str],
    focus_growth: FocusGrowth,
) -> Vec<Violation> {
    let mut violations = clipped(tree, allowed_cut);
    violations.extend(cut_focus(tree, focus_growth));
    violations.extend(overlaps(tree));
    violations.extend(elided(tree, must_fit));
    violations.extend(small_touch_targets(tree));
    violations.extend(split_words(tree));
    violations
}

/// Panics, naming `profile`, `screen`, each check and the elements involved, when `tree` is empty
/// or breaks a layout check of `check_layout`.
#[expect(
    clippy::too_many_arguments,
    reason = "debt: a struct for the screen and its must_fit, allowed_cut and focus_growth checks"
)]
pub(crate) fn assert_layout(
    tree: &ElementTree,
    profile: &Profile,
    screen: &str,
    must_fit: &[&str],
    allowed_cut: &[&str],
    focus_growth: FocusGrowth,
) {
    if let Some(failure) =
        layout_failure(tree, profile, screen, must_fit, allowed_cut, focus_growth)
    {
        panic!("{failure}");
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "debt: a struct for the screen and its must_fit, allowed_cut and focus_growth checks"
)]
fn layout_failure(
    tree: &ElementTree,
    profile: &Profile,
    screen: &str,
    must_fit: &[&str],
    allowed_cut: &[&str],
    focus_growth: FocusGrowth,
) -> Option<String> {
    let profile = profile.name;
    if tree.nodes.is_empty() {
        return Some(format!(
            "the {screen} screen at {profile} has an empty element tree: \
             compile it with Slint element debug info"
        ));
    }
    let violations = check_layout(tree, must_fit, allowed_cut, focus_growth);
    if violations.is_empty() {
        return None;
    }
    let lines: Vec<_> = violations
        .iter()
        .map(|violation| format!("  {violation}"))
        .collect();
    Some(format!(
        "the {screen} screen at {profile} fails the layout checks:\n{}",
        lines.join("\n")
    ))
}

fn clipped(tree: &ElementTree, allowed_cut: &[&str]) -> Vec<Violation> {
    let Some(window) = tree.nodes.first() else {
        return Vec::new();
    };
    tree.nodes
        .iter()
        .filter(|node| node.visible && !is_wrapper(node) && !draws_nothing(node))
        .filter(|node| !is_allowed_cut(tree, node, allowed_cut))
        .filter_map(|node| {
            let window_bound = (!lies_in_allowed_cut(tree, node, allowed_cut)).then_some(window);
            let bound = [parent_element(tree, node), window_bound]
                .into_iter()
                .flatten()
                .find(|bound| !contains(bound.rect, node.rect))?;
            Some(Violation {
                check: Check::Clipped,
                elements: vec![node.name.clone(), bound.name.clone()],
                text: None,
            })
        })
        .collect()
}

fn cut_focus(tree: &ElementTree, focus_growth: FocusGrowth) -> Vec<Violation> {
    let Some(window) = tree.nodes.first() else {
        return Vec::new();
    };
    tree.nodes
        .iter()
        .filter(|node| node.visible && node.scale > 1.0)
        .filter_map(|node| {
            let scaled = scaled_about_centre(node.rect, node.scale);
            let drawn = drawn_with_focus(node.rect, node.scale, focus_growth);
            let cuts_shadow = |clip: &Node| {
                focus_growth
                    .shadow_cut_by
                    .is_some_and(|suffix| clip.name.ends_with(suffix))
            };
            let bound = tree
                .ancestors(node)
                .filter(|ancestor| ancestor.clips)
                .find(|clip| {
                    if cuts_shadow(clip) {
                        !within_top_and_sides(clip.rect, scaled)
                    } else {
                        !contains(clip.rect, drawn)
                    }
                })
                .or_else(|| (!contains(window.rect, drawn)).then_some(window))?;
            Some(Violation {
                check: Check::Clipped,
                elements: vec![node.name.clone(), bound.name.clone()],
                text: None,
            })
        })
        .collect()
}

/// The rect a focused element draws in: `rect` scaled about its centre, united with its drop
/// shadow.
fn drawn_with_focus(rect: Rect, scale: f32, focus_growth: FocusGrowth) -> Rect {
    let scaled = scaled_about_centre(rect, scale);
    let FocusGrowth { blur, y, .. } = focus_growth;
    let shadow = Rect {
        x: scaled.x - blur,
        y: scaled.y + y - blur,
        width: scaled.width + 2.0 * blur,
        height: scaled.height + 2.0 * blur,
    };
    union(scaled, shadow)
}

/// `rect` scaled about its centre, Slint's default `transform-origin`.
pub(crate) fn scaled_about_centre(rect: Rect, scale: f32) -> Rect {
    Rect {
        x: rect.x - rect.width * (scale - 1.0) / 2.0,
        y: rect.y - rect.height * (scale - 1.0) / 2.0,
        width: rect.width * scale,
        height: rect.height * scale,
    }
}

fn union(first: Rect, second: Rect) -> Rect {
    let x = first.x.min(second.x);
    let y = first.y.min(second.y);
    Rect {
        x,
        y,
        width: (first.x + first.width).max(second.x + second.width) - x,
        height: (first.y + first.height).max(second.y + second.height) - y,
    }
}

fn overlaps(tree: &ElementTree) -> Vec<Violation> {
    let mut violations = Vec::new();
    for layout in tree.nodes.iter().filter(|node| node.layout) {
        let children: Vec<_> = element_children(tree, layout)
            .into_iter()
            .filter(|child| child.visible)
            .collect();
        for (index, first) in children.iter().enumerate() {
            for second in &children[index + 1..] {
                if intersect(first.rect, second.rect) {
                    violations.push(Violation {
                        check: Check::Overlap,
                        elements: vec![first.name.clone(), second.name.clone()],
                        text: None,
                    });
                }
            }
        }
    }
    violations
}

fn elided(tree: &ElementTree, must_fit: &[&str]) -> Vec<Violation> {
    let mut violations = Vec::new();
    for &text in must_fit {
        let holders: Vec<_> = tree
            .nodes
            .iter()
            .filter(|node| node.visible && node.text.as_deref() == Some(text))
            .collect();
        if holders.is_empty() {
            violations.push(Violation {
                check: Check::Elided,
                elements: Vec::new(),
                text: Some(text.into()),
            });
        }
        violations.extend(
            holders
                .into_iter()
                .filter(|node| is_cut_short(node))
                .map(|node| Violation {
                    check: Check::Elided,
                    elements: vec![node.name.clone()],
                    text: Some(text.into()),
                }),
        );
    }
    violations
}

/// Whether `node` needs more room than its rect to draw its text on one uncut line.
fn is_cut_short(node: &Node) -> bool {
    node.natural_size.is_some_and(|natural| {
        natural.width > node.rect.width + TOLERANCE || natural.height > node.rect.height + TOLERANCE
    })
}

fn small_touch_targets(tree: &ElementTree) -> Vec<Violation> {
    let Some(window) = tree.nodes.first() else {
        return Vec::new();
    };
    let min_touch_target = MIN_TOUCH_TARGET * window.rect.height / REFERENCE_HEIGHT;
    tree.nodes
        .iter()
        .filter(|node| node.visible && node.taps)
        .filter(|node| {
            node.rect.width < min_touch_target - TOLERANCE
                || node.rect.height < min_touch_target - TOLERANCE
        })
        .map(|node| Violation {
            check: Check::TouchTarget,
            elements: vec![node.name.clone()],
            text: None,
        })
        .collect()
}

fn split_words(tree: &ElementTree) -> Vec<Violation> {
    tree.nodes
        .iter()
        .filter(|node| node.visible && node.wraps)
        .filter(|node| {
            node.longest_word
                .is_some_and(|word| word > node.rect.width + TOLERANCE)
        })
        .map(|node| Violation {
            check: Check::SplitWord,
            elements: vec![node.name.clone()],
            text: node.text.clone(),
        })
        .collect()
}

/// Whether `node` is an item the Slint compiler adds around an element, such as the `Clip` that
/// `visible:` becomes: it has no name and no size, so it bounds nothing.
fn is_wrapper(node: &Node) -> bool {
    node.name.is_empty() && node.rect.width <= 0.0 && node.rect.height <= 0.0
}

/// Whether `node` is a layout, which only places the elements in it, or a tap area, which only
/// takes taps.
fn draws_nothing(node: &Node) -> bool {
    node.layout || node.taps
}

/// The nearest ancestor of `node` that is no wrapper.
fn parent_element<'a>(tree: &'a ElementTree, node: &'a Node) -> Option<&'a Node> {
    tree.ancestors(node).find(|ancestor| !is_wrapper(ancestor))
}

/// The children of `node`, with each wrapper replaced by its own children.
fn element_children<'a>(tree: &'a ElementTree, node: &'a Node) -> Vec<&'a Node> {
    node.children
        .iter()
        .map(|&child| &tree.nodes[child])
        .flat_map(|child| {
            if is_wrapper(child) {
                element_children(tree, child)
            } else {
                vec![child]
            }
        })
        .collect()
}

/// Whether `node` is named as allowed to be cut and has a parent element that clips.
fn is_allowed_cut(tree: &ElementTree, node: &Node, allowed_cut: &[&str]) -> bool {
    allowed_cut.iter().any(|id| node.name.ends_with(id))
        && parent_element(tree, node).is_some_and(|parent| parent.clips)
}

/// Whether an ancestor of `node` is allowed to be cut, so `node` may be cut with it.
fn lies_in_allowed_cut(tree: &ElementTree, node: &Node, allowed_cut: &[&str]) -> bool {
    tree.ancestors(node)
        .any(|ancestor| is_allowed_cut(tree, ancestor, allowed_cut))
}

/// Whether `inner` lies within `outer`, give or take `TOLERANCE`.
pub(crate) fn contains(outer: Rect, inner: Rect) -> bool {
    within_top_and_sides(outer, inner)
        && inner.y + inner.height <= outer.y + outer.height + TOLERANCE
}

/// Whether `inner` lies below the top of `outer` and between its sides, give or take `TOLERANCE`.
fn within_top_and_sides(outer: Rect, inner: Rect) -> bool {
    inner.x >= outer.x - TOLERANCE
        && inner.y >= outer.y - TOLERANCE
        && inner.x + inner.width <= outer.x + outer.width + TOLERANCE
}

/// Whether `length` and `other` differ by less than `TOLERANCE`.
pub(crate) fn near(length: f32, other: f32) -> bool {
    (length - other).abs() < TOLERANCE
}

/// Whether each edge of `rect` is `near` the same edge of `other`.
pub(crate) fn same_rect(rect: Rect, other: Rect) -> bool {
    near(rect.x, other.x)
        && near(rect.y, other.y)
        && near(rect.width, other.width)
        && near(rect.height, other.height)
}

/// Whether `first` and `second` cover each other by more than `TOLERANCE` both ways.
pub(crate) fn intersect(first: Rect, second: Rect) -> bool {
    let width = (first.x + first.width).min(second.x + second.width) - first.x.max(second.x);
    let height = (first.y + first.height).min(second.y + second.height) - first.y.max(second.y);
    width > TOLERANCE && height > TOLERANCE
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tree::Size;

    /// Adds a visible node named `name` at `[x, y, width, height]` under `parent`, and returns its
    /// index.
    fn add(tree: &mut ElementTree, name: &str, parent: Option<usize>, rect: [f32; 4]) -> usize {
        let index = tree.nodes.len();
        let [x, y, width, height] = rect;
        tree.nodes.push(Node {
            name: name.into(),
            parent,
            children: Vec::new(),
            rect: Rect {
                x,
                y,
                width,
                height,
            },
            layout: false,
            clips: false,
            taps: false,
            visible: true,
            text: None,
            natural_size: None,
            wraps: false,
            elides: false,
            longest_word: None,
            scale: 1.0,
        });
        if let Some(parent) = parent {
            tree.nodes[parent].children.push(index);
        }
        index
    }

    /// A window of `width` by `height` logical pixels, `Test::root`.
    fn window_of(width: f32, height: f32) -> ElementTree {
        let mut tree = ElementTree::default();
        add(&mut tree, "Test::root", None, [0.0, 0.0, width, height]);
        tree
    }

    /// A 100x100 window, `Test::root`.
    fn window() -> ElementTree {
        window_of(100.0, 100.0)
    }

    /// A 1280x800 window, `Test::root`, in which a reference pixel is a logical pixel.
    fn reference_window() -> ElementTree {
        window_of(1280.0, REFERENCE_HEIGHT)
    }

    fn checked(tree: &ElementTree, allowed_cut: &[&str]) -> Vec<(Check, Vec<String>)> {
        checked_with_shadow(tree, allowed_cut, FocusGrowth::NO_SHADOW)
    }

    fn checked_with_shadow(
        tree: &ElementTree,
        allowed_cut: &[&str],
        focus_growth: FocusGrowth,
    ) -> Vec<(Check, Vec<String>)> {
        check_layout(tree, &[], allowed_cut, focus_growth)
            .into_iter()
            .map(|violation| (violation.check, violation.elements))
            .collect()
    }

    fn names(names: &[&str]) -> Vec<String> {
        names.iter().map(|&name| name.into()).collect()
    }

    /// Adds a visible text node named `name` that draws `text` and needs `natural` room.
    fn add_text(
        tree: &mut ElementTree,
        name: &str,
        text: &str,
        rect: [f32; 4],
        natural: [f32; 2],
    ) -> usize {
        let index = add(tree, name, Some(0), rect);
        let [width, height] = natural;
        tree.nodes[index].text = Some(text.into());
        tree.nodes[index].natural_size = Some(Size { width, height });
        index
    }

    /// Adds a visible text node named `name`, 40 px wide, that draws `text`, wraps it, and holds a
    /// longest word of `longest_word` px.
    fn add_wrapped(tree: &mut ElementTree, name: &str, text: &str, longest_word: f32) -> usize {
        let index = add_text(tree, name, text, [0.0, 0.0, 40.0, 60.0], [80.0, 20.0]);
        tree.nodes[index].wraps = true;
        tree.nodes[index].longest_word = Some(longest_word);
        index
    }

    fn split_word(element: &str, text: &str) -> Violation {
        Violation {
            check: Check::SplitWord,
            elements: names(&[element]),
            text: Some(text.into()),
        }
    }

    fn elided(elements: &[&str], text: &str) -> Violation {
        Violation {
            check: Check::Elided,
            elements: names(elements),
            text: Some(text.into()),
        }
    }

    fn tv_720() -> &'static Profile {
        xtask::profiles::profile("tv-720").unwrap()
    }

    #[test]
    fn checks_are_named_as_in_the_spec() {
        assert_eq!(Check::Clipped.to_string(), "clipped");
        assert_eq!(Check::Overlap.to_string(), "overlap");
        assert_eq!(Check::Elided.to_string(), "elided");
        assert_eq!(Check::TouchTarget.to_string(), "touch target");
        assert_eq!(Check::SplitWord.to_string(), "split word");
    }

    #[test]
    fn clipped_flags_a_child_that_leaves_its_parent() {
        let mut tree = window();
        let card = add(&mut tree, "Test::card", Some(0), [10.0, 10.0, 40.0, 40.0]);
        add(
            &mut tree,
            "Test::label",
            Some(card),
            [10.0, 30.0, 40.0, 20.02],
        );

        assert_eq!(
            checked(&tree, &[]),
            [(Check::Clipped, names(&["Test::label", "Test::card"]))]
        );
    }

    #[test]
    fn clipped_flags_a_child_that_rises_above_the_top_of_its_parent() {
        let mut tree = window();
        let card = add(&mut tree, "Test::card", Some(0), [10.0, 10.0, 40.0, 40.0]);
        add(
            &mut tree,
            "Test::label",
            Some(card),
            [10.0, 9.98, 40.0, 20.0],
        );

        assert_eq!(
            checked(&tree, &[]),
            [(Check::Clipped, names(&["Test::label", "Test::card"]))]
        );
    }

    #[test]
    fn clipped_passes_a_child_within_its_parent_by_the_tolerance() {
        let mut tree = window();
        let card = add(&mut tree, "Test::card", Some(0), [10.0, 10.0, 40.0, 40.0]);
        add(
            &mut tree,
            "Test::label",
            Some(card),
            [9.995, 30.0, 40.0, 20.0],
        );

        assert_eq!(checked(&tree, &[]), []);
    }

    #[test]
    fn clipped_flags_a_node_that_leaves_the_window() {
        let mut tree = window();
        let card = add(&mut tree, "Test::card", Some(0), [-20.0, 0.0, 50.0, 50.0]);
        add(
            &mut tree,
            "Test::label",
            Some(card),
            [-20.0, 0.0, 10.0, 10.0],
        );

        assert_eq!(
            checked(&tree, &[]),
            [
                (Check::Clipped, names(&["Test::card", "Test::root"])),
                (Check::Clipped, names(&["Test::label", "Test::root"]))
            ]
        );
    }

    #[test]
    fn clipped_skips_an_invisible_node() {
        let mut tree = window();
        let hidden = add(&mut tree, "Test::hidden", Some(0), [90.0, 90.0, 40.0, 40.0]);
        tree.nodes[hidden].visible = false;

        assert_eq!(checked(&tree, &[]), []);
    }

    #[test]
    fn clipped_bounds_an_element_by_the_element_around_its_wrapper() {
        let mut tree = window();
        let card = add(&mut tree, "Test::card", Some(0), [10.0, 10.0, 40.0, 40.0]);
        let wrapper = add(&mut tree, "", Some(card), [0.0, 0.0, 0.0, 0.0]);
        let label = add(
            &mut tree,
            "Test::label",
            Some(wrapper),
            [10.0, 10.0, 40.0, 40.0],
        );

        assert_eq!(checked(&tree, &[]), []);

        tree.nodes[label].rect.width = 50.0;
        assert_eq!(
            checked(&tree, &[]),
            [(Check::Clipped, names(&["Test::label", "Test::card"]))]
        );
    }

    #[test]
    fn clipped_skips_a_layout_and_a_tap_area_outside_their_parents() {
        let mut tree = window();
        let card = add(&mut tree, "Test::card", Some(0), [10.0, 10.0, 40.0, 40.0]);
        let layout = add(
            &mut tree,
            "HorizontalLayout",
            Some(card),
            [10.0, 10.0, 60.0, 40.0],
        );
        tree.nodes[layout].layout = true;
        let label = add(
            &mut tree,
            "Test::label",
            Some(layout),
            [10.0, 10.0, 65.0, 20.0],
        );
        let tap_area = add(
            &mut tree,
            "Test::tap-area",
            Some(card),
            [5.0, 5.0, 50.0, 50.0],
        );
        tree.nodes[tap_area].taps = true;

        assert_eq!(
            checked(&tree, &[]),
            [(Check::Clipped, names(&["Test::label", "HorizontalLayout"]))]
        );

        tree.nodes[label].rect.width = 60.0;
        assert_eq!(
            checked(&tree, &[]),
            [],
            "the label lies in its layout, which leaves the card"
        );
    }

    #[test]
    fn clipped_exempts_an_allowed_cut_element_and_its_children_when_its_parent_clips() {
        let mut tree = window();
        let list = add(&mut tree, "Test::list", Some(0), [0.0, 0.0, 100.0, 80.0]);
        let row = add(
            &mut tree,
            "Test::list-row",
            Some(list),
            [0.0, 60.0, 100.0, 60.0],
        );
        add(
            &mut tree,
            "Test::name-text",
            Some(row),
            [0.0, 60.0, 100.0, 60.0],
        );
        let cut = [
            (Check::Clipped, names(&["Test::list-row", "Test::list"])),
            (Check::Clipped, names(&["Test::name-text", "Test::root"])),
        ];

        assert_eq!(
            checked(&tree, &["::list-row"]),
            cut,
            "the list does not clip"
        );

        tree.nodes[list].clips = true;
        assert_eq!(checked(&tree, &["::list-row"]), []);
        assert_eq!(checked(&tree, &["::other-row"]), cut);
    }

    #[test]
    fn clipped_flags_a_child_that_leaves_its_allowed_cut_element_while_the_list_clips() {
        let mut tree = window();
        let list = add(&mut tree, "Test::list", Some(0), [0.0, 0.0, 100.0, 80.0]);
        tree.nodes[list].clips = true;
        let row = add(
            &mut tree,
            "Test::list-row",
            Some(list),
            [0.0, 60.0, 100.0, 60.0],
        );
        add(
            &mut tree,
            "Test::name-text",
            Some(row),
            [0.0, 60.0, 100.0, 60.02],
        );

        assert_eq!(
            checked(&tree, &["::list-row"]),
            [(
                Check::Clipped,
                names(&["Test::name-text", "Test::list-row"])
            )]
        );
    }

    #[test]
    fn clipped_flags_a_focused_item_that_its_scale_about_its_centre_takes_past_a_clip() {
        let mut tree = window();
        let clip = add(&mut tree, "Test::clip", Some(0), [10.0, 10.0, 80.0, 80.0]);
        tree.nodes[clip].clips = true;
        let focused = add(
            &mut tree,
            "Test::focused",
            Some(clip),
            [10.0, 30.0, 40.0, 20.0],
        );

        assert_eq!(checked(&tree, &[]), [], "unscaled, on the clip's edge");

        tree.nodes[focused].scale = 1.06;
        assert_eq!(
            checked(&tree, &[]),
            [(Check::Clipped, names(&["Test::focused", "Test::clip"]))]
        );

        tree.nodes[focused].rect.x = 11.2;
        assert_eq!(
            checked(&tree, &[]),
            [],
            "scaled, 1.2 px from the clip's edge"
        );
    }

    /// A window holding `Test::focused` at `rect`, scaled by 1.1.
    fn focused_in_window(rect: [f32; 4]) -> ElementTree {
        let mut tree = window();
        let focused = add(&mut tree, "Test::focused", Some(0), rect);
        tree.nodes[focused].scale = 1.1;
        tree
    }

    #[test]
    fn clipped_grows_a_focused_item_by_its_shadow_blurred_on_every_side_and_moved_down() {
        // Scaled by 1.1, each item lies 4 px from the window's edge nearest it.
        let top = [40.0, 5.0, 20.0, 20.0];
        let bottom = [40.0, 75.0, 20.0, 20.0];
        let left = [5.0, 40.0, 20.0, 20.0];
        let right = [75.0, 40.0, 20.0, 20.0];
        let shadow = |blur, y| FocusGrowth {
            blur,
            y,
            shadow_cut_by: None,
        };
        let cases = [
            (top, shadow(4.0, 0.0), false),
            (top, shadow(4.5, 0.0), true),
            (top, shadow(4.5, 4.5), false),
            (bottom, shadow(4.0, 0.0), false),
            (bottom, shadow(4.5, 0.0), true),
            (bottom, shadow(0.0, 4.5), true),
            (left, shadow(4.0, 0.0), false),
            (left, shadow(4.5, 0.0), true),
            (right, shadow(4.0, 0.0), false),
            (right, shadow(4.5, 0.0), true),
        ];

        for (rect, focus_growth, cut) in cases {
            let expected = if cut {
                vec![(Check::Clipped, names(&["Test::focused", "Test::root"]))]
            } else {
                Vec::new()
            };
            assert_eq!(
                checked_with_shadow(&focused_in_window(rect), &[], focus_growth),
                expected,
                "{rect:?} with {focus_growth:?}"
            );
        }
    }

    #[test]
    fn clipped_bounds_a_focused_item_by_its_ancestors_that_clip_alone() {
        let mut tree = window();
        let clip = add(&mut tree, "Test::clip", Some(0), [10.0, 10.0, 80.0, 80.0]);
        tree.nodes[clip].clips = true;
        let card = add(
            &mut tree,
            "Test::card",
            Some(clip),
            [10.0, 30.0, 40.0, 40.0],
        );
        let focused = add(
            &mut tree,
            "Test::focused",
            Some(card),
            [30.0, 40.0, 20.0, 20.0],
        );
        tree.nodes[focused].scale = 1.1;

        assert_eq!(checked(&tree, &[]), [], "scaled past the card's right edge");

        tree.nodes[focused].rect.x = 10.0;
        assert_eq!(
            checked(&tree, &[]),
            [(Check::Clipped, names(&["Test::focused", "Test::clip"]))]
        );
    }

    #[test]
    fn clipped_flags_a_cut_focused_item_even_when_it_is_allowed_to_be_cut() {
        let mut tree = window();
        let list = add(&mut tree, "Test::list", Some(0), [0.0, 0.0, 100.0, 80.0]);
        tree.nodes[list].clips = true;
        let row = add(
            &mut tree,
            "Test::list-row",
            Some(list),
            [0.0, 60.0, 100.0, 60.0],
        );

        assert_eq!(checked(&tree, &["::list-row"]), [], "unfocused");

        tree.nodes[row].scale = 1.06;
        assert_eq!(
            checked(&tree, &["::list-row"]),
            [(Check::Clipped, names(&["Test::list-row", "Test::list"]))]
        );
    }

    #[test]
    fn clipped_skips_a_hidden_focused_item() {
        let mut tree = focused_in_window([0.0, 0.0, 20.0, 20.0]);
        assert_eq!(
            checked(&tree, &[]),
            [(Check::Clipped, names(&["Test::focused", "Test::root"]))]
        );

        tree.nodes[1].visible = false;
        assert_eq!(checked(&tree, &[]), []);
    }

    /// A shadow of blur 4 moved down by 2, which `Test::grid-area` may cut.
    const CUT_BY_GRID_AREA: FocusGrowth = FocusGrowth {
        blur: 4.0,
        y: 2.0,
        shadow_cut_by: Some("::grid-area"),
    };

    /// A window holding the clipping `Test::grid-area` at `area`, which holds a `Test::card` at
    /// each of `cards`, scaled by 1.1.
    fn cards_in_grid_area(area: [f32; 4], cards: &[[f32; 4]]) -> ElementTree {
        let mut tree = window();
        let grid_area = add(&mut tree, "Test::grid-area", Some(0), area);
        tree.nodes[grid_area].clips = true;
        for &rect in cards {
            let card = add(&mut tree, "Test::card", Some(grid_area), rect);
            tree.nodes[card].scale = 1.1;
        }
        tree
    }

    fn cut_by_the_grid_area() -> Vec<(Check, Vec<String>)> {
        vec![(Check::Clipped, names(&["Test::card", "Test::grid-area"]))]
    }

    #[test]
    fn shadow_cut_by_passes_a_cut_shadow() {
        // Scaled, each card lies 1 px inside the area; its shadow passes the top or the bottom.
        let tree = cards_in_grid_area(
            [0.0, 20.0, 100.0, 60.0],
            &[[40.0, 22.0, 20.0, 20.0], [40.0, 58.0, 20.0, 20.0]],
        );

        assert_eq!(checked_with_shadow(&tree, &[], CUT_BY_GRID_AREA), []);

        let uncut = FocusGrowth {
            shadow_cut_by: None,
            ..CUT_BY_GRID_AREA
        };
        assert_eq!(
            checked_with_shadow(&tree, &[], uncut),
            [cut_by_the_grid_area(), cut_by_the_grid_area()].concat(),
            "without a named clip"
        );
    }

    #[test]
    fn shadow_cut_by_flags_a_scaled_rect_past_the_top() {
        let area = [0.0, 20.0, 100.0, 60.0];
        let on_the_top = cards_in_grid_area(area, &[[40.0, 21.0, 20.0, 20.0]]);
        assert_eq!(
            checked_with_shadow(&on_the_top, &[], CUT_BY_GRID_AREA),
            [],
            "scaled onto the area's top"
        );

        let past_the_top = cards_in_grid_area(area, &[[40.0, 20.5, 20.0, 20.0]]);
        assert_eq!(
            checked_with_shadow(&past_the_top, &[], CUT_BY_GRID_AREA),
            cut_by_the_grid_area()
        );
    }

    #[test]
    fn shadow_cut_by_passes_a_grown_bottom_edge() {
        // Unscaled, the card ends 0.5 px above the area's bottom; scaled, 0.5 px below it.
        let tree = cards_in_grid_area([0.0, 20.0, 100.0, 60.0], &[[40.0, 59.5, 20.0, 20.0]]);

        assert_eq!(checked_with_shadow(&tree, &[], CUT_BY_GRID_AREA), []);

        let unnamed = FocusGrowth {
            shadow_cut_by: Some("::other-area"),
            ..CUT_BY_GRID_AREA
        };
        assert_eq!(
            checked_with_shadow(&tree, &[], unnamed),
            cut_by_the_grid_area(),
            "with another clip named"
        );
    }

    #[test]
    fn shadow_cut_by_still_bounds_the_shadow_by_the_window() {
        // The area ends at the window's bottom. Scaled, the card ends 4 px above it, and its
        // shadow 2 px below it.
        let tree = cards_in_grid_area([0.0, 20.0, 100.0, 80.0], &[[40.0, 75.0, 20.0, 20.0]]);

        assert_eq!(
            checked_with_shadow(&tree, &[], CUT_BY_GRID_AREA),
            [(Check::Clipped, names(&["Test::card", "Test::root"]))]
        );
    }

    #[test]
    fn clipped_bounds_a_focused_item_by_the_sides_of_the_clip_that_may_cut_its_shadow() {
        let area = [10.0, 20.0, 80.0, 60.0];
        let inside =
            cards_in_grid_area(area, &[[11.0, 40.0, 20.0, 20.0], [69.0, 40.0, 20.0, 20.0]]);
        assert_eq!(
            checked_with_shadow(&inside, &[], CUT_BY_GRID_AREA),
            [],
            "scaled onto the area's sides"
        );

        for card in [[10.5, 40.0, 20.0, 20.0], [69.5, 40.0, 20.0, 20.0]] {
            assert_eq!(
                checked_with_shadow(&cards_in_grid_area(area, &[card]), &[], CUT_BY_GRID_AREA),
                cut_by_the_grid_area(),
                "{card:?}"
            );
        }
    }

    #[test]
    fn overlap_flags_two_visible_children_of_a_layout_that_cover_each_other() {
        let mut tree = window();
        let layout = add(
            &mut tree,
            "HorizontalLayout",
            Some(0),
            [0.0, 0.0, 100.0, 50.0],
        );
        tree.nodes[layout].layout = true;
        add(
            &mut tree,
            "Test::first",
            Some(layout),
            [0.0, 0.0, 50.02, 50.0],
        );
        add(
            &mut tree,
            "Test::second",
            Some(layout),
            [50.0, 0.0, 50.0, 50.0],
        );

        assert_eq!(
            checked(&tree, &[]),
            [(Check::Overlap, names(&["Test::first", "Test::second"]))]
        );
    }

    #[test]
    fn overlap_passes_children_that_touch_or_overlap_by_the_tolerance() {
        let mut tree = window();
        let layout = add(
            &mut tree,
            "VerticalLayout",
            Some(0),
            [0.0, 0.0, 100.0, 100.0],
        );
        tree.nodes[layout].layout = true;
        add(
            &mut tree,
            "Test::first",
            Some(layout),
            [0.0, 0.0, 100.0, 50.005],
        );
        add(
            &mut tree,
            "Test::second",
            Some(layout),
            [0.0, 50.0, 100.0, 50.0],
        );
        add(
            &mut tree,
            "Test::third",
            Some(layout),
            [100.0, 0.0, 0.0, 100.0],
        );

        assert_eq!(checked(&tree, &[]), []);
    }

    #[test]
    fn overlap_skips_invisible_children_and_the_children_of_other_elements() {
        let mut tree = window();
        let layout = add(
            &mut tree,
            "HorizontalLayout",
            Some(0),
            [0.0, 0.0, 100.0, 50.0],
        );
        tree.nodes[layout].layout = true;
        add(
            &mut tree,
            "Test::first",
            Some(layout),
            [0.0, 0.0, 60.0, 50.0],
        );
        let hidden = add(
            &mut tree,
            "Test::hidden",
            Some(layout),
            [40.0, 0.0, 60.0, 50.0],
        );
        tree.nodes[hidden].visible = false;
        let stack = add(&mut tree, "Test::stack", Some(0), [0.0, 50.0, 100.0, 50.0]);
        add(
            &mut tree,
            "Test::under",
            Some(stack),
            [0.0, 50.0, 100.0, 50.0],
        );
        add(
            &mut tree,
            "Test::over",
            Some(stack),
            [0.0, 50.0, 100.0, 50.0],
        );

        assert_eq!(checked(&tree, &[]), []);
    }

    #[test]
    fn overlap_reaches_a_layout_child_through_its_wrapper() {
        let mut tree = window();
        let layout = add(
            &mut tree,
            "HorizontalLayout",
            Some(0),
            [0.0, 0.0, 100.0, 50.0],
        );
        tree.nodes[layout].layout = true;
        add(
            &mut tree,
            "Test::first",
            Some(layout),
            [0.0, 0.0, 60.0, 50.0],
        );
        let wrapper = add(&mut tree, "", Some(layout), [0.0, 0.0, 0.0, 0.0]);
        add(
            &mut tree,
            "Test::second",
            Some(wrapper),
            [40.0, 0.0, 60.0, 50.0],
        );

        assert_eq!(
            checked(&tree, &[]),
            [(Check::Overlap, names(&["Test::first", "Test::second"]))]
        );
    }

    #[test]
    fn an_empty_tree_has_no_violation_to_report() {
        assert_eq!(checked(&ElementTree::default(), &["::list-row"]), []);
    }

    #[test]
    fn elided_flags_a_must_fit_text_wider_or_taller_than_its_rect() {
        let mut tree = window();
        add_text(
            &mut tree,
            "Test::wide",
            "Wide",
            [0.0, 0.0, 40.0, 20.0],
            [40.02, 20.0],
        );
        add_text(
            &mut tree,
            "Test::tall",
            "Tall",
            [0.0, 20.0, 40.0, 20.0],
            [40.0, 20.02],
        );

        assert_eq!(
            check_layout(&tree, &["Wide", "Tall"], &[], FocusGrowth::NO_SHADOW),
            [
                elided(&["Test::wide"], "Wide"),
                elided(&["Test::tall"], "Tall")
            ]
        );
    }

    #[test]
    fn elided_passes_a_must_fit_text_within_its_rect_by_the_tolerance_and_other_texts() {
        let mut tree = window();
        add_text(
            &mut tree,
            "Test::fits",
            "Fits",
            [0.0, 0.0, 40.0, 20.0],
            [40.005, 20.005],
        );
        add_text(
            &mut tree,
            "Test::free",
            "Free to cut",
            [0.0, 20.0, 10.0, 10.0],
            [90.0, 20.0],
        );

        assert_eq!(
            check_layout(&tree, &["Fits"], &[], FocusGrowth::NO_SHADOW),
            []
        );
    }

    #[test]
    fn elided_flags_a_must_fit_text_that_no_visible_node_holds() {
        let mut tree = window();
        let hidden = add_text(
            &mut tree,
            "Test::hidden",
            "Hidden",
            [0.0, 0.0, 40.0, 20.0],
            [30.0, 20.0],
        );
        tree.nodes[hidden].visible = false;

        assert_eq!(
            check_layout(&tree, &["Hidden", "Absent"], &[], FocusGrowth::NO_SHADOW),
            [elided(&[], "Hidden"), elided(&[], "Absent")]
        );
    }

    #[test]
    fn touch_target_flags_a_visible_tap_area_under_48_reference_pixels_either_way() {
        let mut tree = reference_window();
        let narrow = add(&mut tree, "Test::narrow", Some(0), [0.0, 0.0, 47.98, 48.0]);
        let low = add(&mut tree, "Test::low", Some(0), [50.0, 0.0, 48.0, 47.98]);
        tree.nodes[narrow].taps = true;
        tree.nodes[low].taps = true;

        assert_eq!(
            checked(&tree, &[]),
            [
                (Check::TouchTarget, names(&["Test::narrow"])),
                (Check::TouchTarget, names(&["Test::low"]))
            ]
        );
    }

    #[test]
    fn touch_target_passes_48_reference_pixel_tap_areas_and_skips_hidden_or_tapless_ones() {
        let mut tree = reference_window();
        let button = add(&mut tree, "Test::button", Some(0), [0.0, 0.0, 47.995, 48.0]);
        let hidden = add(&mut tree, "Test::hidden", Some(0), [50.0, 0.0, 10.0, 10.0]);
        add(&mut tree, "Test::small", Some(0), [50.0, 50.0, 10.0, 10.0]);
        tree.nodes[button].taps = true;
        tree.nodes[hidden].taps = true;
        tree.nodes[hidden].visible = false;

        assert_eq!(checked(&tree, &[]), []);
    }

    #[test]
    fn touch_target_scales_48_reference_pixels_with_the_window_height() {
        let mut tree = window_of(1280.0, REFERENCE_HEIGHT / 2.0);
        let button = add(&mut tree, "Test::button", Some(0), [0.0, 0.0, 24.0, 24.0]);
        let narrow = add(&mut tree, "Test::narrow", Some(0), [50.0, 0.0, 23.98, 24.0]);
        tree.nodes[button].taps = true;
        tree.nodes[narrow].taps = true;

        assert_eq!(
            checked(&tree, &[]),
            [(Check::TouchTarget, names(&["Test::narrow"]))]
        );
    }

    #[test]
    fn split_word_flags_a_wrapped_text_whose_longest_word_passes_its_width() {
        let mut tree = window();
        add_wrapped(&mut tree, "Test::split", "Unbreakable word", 40.02);
        add_wrapped(&mut tree, "Test::fits", "Fitting word", 40.005);

        assert_eq!(
            check_layout(&tree, &[], &[], FocusGrowth::NO_SHADOW),
            [split_word("Test::split", "Unbreakable word")]
        );
    }

    #[test]
    fn split_word_skips_an_unwrapped_a_hidden_and_an_unmeasured_text() {
        let mut tree = window();
        let unwrapped = add_wrapped(&mut tree, "Test::unwrapped", "Elided word", 80.0);
        tree.nodes[unwrapped].wraps = false;
        let hidden = add_wrapped(&mut tree, "Test::hidden", "Hidden word", 80.0);
        tree.nodes[hidden].visible = false;
        let unmeasured = add_wrapped(&mut tree, "Test::unmeasured", "Unmeasured", 80.0);
        tree.nodes[unmeasured].longest_word = None;

        assert_eq!(check_layout(&tree, &[], &[], FocusGrowth::NO_SHADOW), []);
    }

    #[test]
    fn a_violation_names_its_check_its_elements_and_its_text() {
        let overlap = Violation {
            check: Check::Overlap,
            elements: names(&["Test::first", "Test::second"]),
            text: None,
        };

        assert_eq!(overlap.to_string(), "overlap: Test::first, Test::second");
        assert_eq!(
            elided(&["Test::label"], "Label").to_string(),
            "elided: Test::label holding \"Label\""
        );
        assert_eq!(
            elided(&[], "Label").to_string(),
            "elided: no element holding \"Label\""
        );
        assert_eq!(
            split_word("Test::name", "Name").to_string(),
            "split word: Test::name holding \"Name\""
        );
    }

    #[test]
    fn the_layout_failure_names_the_profile_the_screen_and_every_violation() {
        let mut tree = reference_window();
        let button = add(&mut tree, "Test::button", Some(0), [0.0, 0.0, 30.0, 30.0]);
        tree.nodes[button].taps = true;
        add_text(
            &mut tree,
            "Test::label",
            "Label",
            [0.0, 40.0, 20.0, 20.0],
            [30.0, 20.0],
        );

        assert_eq!(
            layout_failure(
                &tree,
                tv_720(),
                "test",
                &["Label"],
                &[],
                FocusGrowth::NO_SHADOW
            )
            .as_deref(),
            Some(
                "the test screen at tv-720 fails the layout checks:\n  \
                 elided: Test::label holding \"Label\"\n  \
                 touch target: Test::button"
            )
        );
    }

    #[test]
    fn assert_layout_passes_a_tree_without_violations() {
        let mut tree = window();
        add_text(
            &mut tree,
            "Test::label",
            "Label",
            [0.0, 0.0, 30.0, 20.0],
            [30.0, 20.0],
        );

        assert_layout(
            &tree,
            tv_720(),
            "test",
            &["Label"],
            &[],
            FocusGrowth::NO_SHADOW,
        );
    }

    #[test]
    #[should_panic(expected = "touch target: Test::button")]
    fn assert_layout_panics_on_a_violation() {
        let mut tree = reference_window();
        let button = add(&mut tree, "Test::button", Some(0), [0.0, 0.0, 30.0, 30.0]);
        tree.nodes[button].taps = true;

        assert_layout(&tree, tv_720(), "test", &[], &[], FocusGrowth::NO_SHADOW);
    }

    #[test]
    #[should_panic(expected = "the test screen at tv-720 has an empty element tree")]
    fn assert_layout_panics_on_an_empty_tree() {
        assert_layout(
            &ElementTree::default(),
            tv_720(),
            "test",
            &[],
            &[],
            FocusGrowth::NO_SHADOW,
        );
    }
}
