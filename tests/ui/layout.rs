//! Layout checks on a render's element tree (`specs/003-ui-test-harness.md`, FR-8).

use std::fmt;

use crate::tree::{ElementTree, Node, Rect};

/// How far, in logical pixels, a rect may pass a bound before a check counts it.
const TOLERANCE: f32 = 0.01;

/// A layout check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Check {
    /// An element extends outside its parent or the window.
    Clipped,
    /// Two siblings in a layout cover each other.
    Overlap,
}

impl fmt::Display for Check {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Clipped => "clipped",
            Self::Overlap => "overlap",
        })
    }
}

/// A layout fault: the check that found it and the names of the elements involved.
#[derive(Debug, Clone, PartialEq)]
pub struct Violation {
    pub check: Check,
    pub elements: Vec<String>,
}

/// Runs the layout checks on `tree`. An element whose id ends with one of `allowed_cut`, such as
/// `::list-row`, may extend outside its parent when that parent clips, and so may its children.
pub fn check_layout(
    tree: &ElementTree,
    _must_fit: &[&str],
    allowed_cut: &[&str],
) -> Vec<Violation> {
    let mut violations = clipped(tree, allowed_cut);
    violations.extend(overlaps(tree));
    violations
}

fn clipped(tree: &ElementTree, allowed_cut: &[&str]) -> Vec<Violation> {
    let Some(window) = tree.nodes.first() else {
        return Vec::new();
    };
    tree.nodes
        .iter()
        .filter(|node| node.visible && !is_wrapper(node))
        .filter(|node| !may_be_cut(tree, node, allowed_cut))
        .filter_map(|node| {
            let bound = [parent_element(tree, node), Some(window)]
                .into_iter()
                .flatten()
                .find(|bound| !contains(bound.rect, node.rect))?;
            Some(Violation {
                check: Check::Clipped,
                elements: vec![node.name.clone(), bound.name.clone()],
            })
        })
        .collect()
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
                    });
                }
            }
        }
    }
    violations
}

/// Whether `node` is an item the Slint compiler adds around an element, such as the `Clip` that
/// `visible:` becomes: it has no name and no size, so it bounds nothing.
fn is_wrapper(node: &Node) -> bool {
    node.name.is_empty() && node.rect.width <= 0.0 && node.rect.height <= 0.0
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

/// Whether `node`, or an ancestor, is named as allowed to be cut and has a parent that clips.
fn may_be_cut(tree: &ElementTree, node: &Node, allowed_cut: &[&str]) -> bool {
    std::iter::once(node)
        .chain(tree.ancestors(node))
        .any(|element| {
            allowed_cut.iter().any(|id| element.name.ends_with(id))
                && parent_element(tree, element).is_some_and(|parent| parent.clips)
        })
}

fn contains(outer: Rect, inner: Rect) -> bool {
    inner.x >= outer.x - TOLERANCE
        && inner.y >= outer.y - TOLERANCE
        && inner.x + inner.width <= outer.x + outer.width + TOLERANCE
        && inner.y + inner.height <= outer.y + outer.height + TOLERANCE
}

fn intersect(first: Rect, second: Rect) -> bool {
    let width = (first.x + first.width).min(second.x + second.width) - first.x.max(second.x);
    let height = (first.y + first.height).min(second.y + second.height) - first.y.max(second.y);
    width > TOLERANCE && height > TOLERANCE
}

#[cfg(test)]
mod tests {
    use super::*;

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
        });
        if let Some(parent) = parent {
            tree.nodes[parent].children.push(index);
        }
        index
    }

    /// A 100x100 window, `Test::root`.
    fn window() -> ElementTree {
        let mut tree = ElementTree::default();
        add(&mut tree, "Test::root", None, [0.0, 0.0, 100.0, 100.0]);
        tree
    }

    fn checked(tree: &ElementTree, allowed_cut: &[&str]) -> Vec<(Check, Vec<String>)> {
        check_layout(tree, &[], allowed_cut)
            .into_iter()
            .map(|violation| (violation.check, violation.elements))
            .collect()
    }

    fn names(names: &[&str]) -> Vec<String> {
        names.iter().map(|&name| name.into()).collect()
    }

    #[test]
    fn checks_are_named_as_in_the_spec() {
        assert_eq!(Check::Clipped.to_string(), "clipped");
        assert_eq!(Check::Overlap.to_string(), "overlap");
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
}
