//! The element tree of a rendered window, read from Slint's item tree, for the layout checks
//! (`specs/003-ui-test-harness.md`, FR-8).

use std::pin::Pin;
use std::rc::Rc;

use i_slint_core::accessibility::AccessibleStringProperty;
use i_slint_core::item_rendering::RenderText;
use i_slint_core::item_tree::ItemRc;
use i_slint_core::items::{
    AccessibleRole, Clip, ComplexText, SimpleText, StyledTextItem, TextOverflow, TextWrap,
    TouchArea, Transform,
};
use i_slint_core::layout::Orientation;
use i_slint_core::window::{WindowAdapter, WindowInner};
use slint::ComponentHandle;

/// A rectangle in logical pixels, relative to the window.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

/// A size in logical pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Size {
    pub width: f32,
    pub height: f32,
}

/// One item of the window.
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent facts of an item, read from Slint's item tree"
)]
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Node {
    /// The element's id, such as `AppWindow::name-text`, else its type, such as `Rectangle`. The
    /// items Slint adds for an element's `transform-scale` and `clip` take that element's name.
    pub name: String,
    /// The index of the parent node in `ElementTree::nodes`; `None` for the root.
    pub parent: Option<usize>,
    pub children: Vec<usize>,
    pub rect: Rect,
    /// Whether the element is a layout, such as a `VerticalLayout`, that places its children.
    pub layout: bool,
    /// Whether the item cuts its children at its bounds.
    pub clips: bool,
    /// Whether the item takes taps.
    pub taps: bool,
    pub visible: bool,
    /// The text a text item draws; `None` for every other item.
    pub text: Option<String>,
    /// The size a text item needs to draw its text uncut; `None` for every other item.
    pub natural_size: Option<Size>,
    /// Whether a text item breaks its text onto more lines when it runs out of width.
    pub wraps: bool,
    /// Whether a text item ends its text in an ellipsis when it runs out of width.
    pub elides: bool,
    /// The width of a text item's longest word: the widest run of its text that Unicode's
    /// line-breaking rules allow no break in. `None` for every other item, and for a text item
    /// the renderer cannot measure.
    pub longest_word: Option<f32>,
    /// How much a `Transform` item, which Slint adds around an element that sets
    /// `transform-scale`, scales that element; 1 for every other item.
    pub scale: f32,
}

/// Every item of a window, the root first, each parent before its children.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct ElementTree {
    pub nodes: Vec<Node>,
}

impl ElementTree {
    /// Reads the element tree of `component`'s window. The tree is empty when the window was
    /// compiled without element debug info.
    pub(crate) fn read(component: &impl ComponentHandle) -> Self {
        let window = WindowInner::from_pub(component.window());
        window.ensure_tree_instantiated();
        let root = ItemRc::new_root(window.component());
        let mut tree = Self::default();
        if root.element_count().is_some() {
            tree.add(&root, None, &window.window_adapter());
        }
        tree
    }

    fn add(&mut self, item: &ItemRc, parent: Option<usize>, adapter: &Rc<dyn WindowAdapter>) {
        let index = self.nodes.len();
        let geometry = item.geometry();
        let origin = item.map_to_window(geometry.origin);
        let text = (item.accessible_role() == AccessibleRole::Text)
            .then(|| item.accessible_string_property(AccessibleStringProperty::Label))
            .flatten();
        let wrapping = with_render_text(item, |render_text| {
            let longest_word = adapter
                .renderer()
                .text_content_widths(render_text, item)
                .map(|widths| widths.min.get());
            (
                render_text.wrap() != TextWrap::NoWrap,
                render_text.overflow() == TextOverflow::Elide,
                longest_word,
            )
        });
        let (wraps, elides, longest_word) = wrapping.unwrap_or_default();
        let name = match parent {
            Some(parent) if clips_its_parent(item) => self.nodes[parent].name.clone(),
            _ => name_of(item),
        };
        self.nodes.push(Node {
            name,
            parent,
            children: Vec::new(),
            rect: Rect {
                x: origin.x,
                y: origin.y,
                width: geometry.size.width,
                height: geometry.size.height,
            },
            layout: item.element_layout_kind(0).is_some(),
            clips: item
                .downcast::<Clip>()
                .is_some_and(|clip| clip.as_pin_ref().clip()),
            taps: item.downcast::<TouchArea>().is_some(),
            visible: item.is_visible(),
            natural_size: text.is_some().then(|| natural_size(item, adapter)),
            text: text.map(Into::into),
            wraps,
            elides,
            longest_word,
            scale: item
                .downcast::<Transform>()
                .map_or(1.0, |transform| transform.as_pin_ref().transform_scale_x()),
        });
        if let Some(parent) = parent {
            self.nodes[parent].children.push(index);
        }
        let mut child = item.first_child();
        while let Some(item) = child {
            self.add(&item, Some(index), adapter);
            child = item.next_sibling();
        }
    }

    /// The nodes whose name ends with `suffix`, such as `::name-text`.
    pub(crate) fn named<'a>(&'a self, suffix: &'a str) -> impl Iterator<Item = &'a Node> {
        self.nodes
            .iter()
            .filter(move |node| node.name.ends_with(suffix))
    }

    /// The ancestors of `node`, its parent first.
    pub(crate) fn ancestors<'a>(&'a self, node: &'a Node) -> impl Iterator<Item = &'a Node> {
        std::iter::successors(node.parent.map(|parent| &self.nodes[parent]), |node| {
            node.parent.map(|parent| &self.nodes[parent])
        })
    }
}

/// Whether `item` is the `Clip` that Slint adds inside an element with `clip: true`, as opposed to
/// the one it adds around an element with `visible:`.
fn clips_its_parent(item: &ItemRc) -> bool {
    item.downcast::<Clip>()
        .is_some_and(|clip| !clip.as_pin_ref().is_visibility_clip())
}

/// Calls `read` with `item` as a text item, when it is one of Slint's text items.
fn with_render_text<R>(item: &ItemRc, read: impl FnOnce(Pin<&dyn RenderText>) -> R) -> Option<R> {
    if let Some(text) = item.downcast::<ComplexText>() {
        return Some(read(text.as_pin_ref()));
    }
    if let Some(text) = item.downcast::<SimpleText>() {
        return Some(read(text.as_pin_ref()));
    }
    item.downcast::<StyledTextItem>()
        .map(|text| read(text.as_pin_ref()))
}

/// The preferred size of `item`, with no constraint on the other axis.
fn natural_size(item: &ItemRc, adapter: &Rc<dyn WindowAdapter>) -> Size {
    let preferred = |orientation| {
        item.borrow()
            .as_ref()
            .layout_info(orientation, -1.0, adapter, item)
            .preferred
    };
    Size {
        width: preferred(Orientation::Horizontal),
        height: preferred(Orientation::Vertical),
    }
}

fn name_of(item: &ItemRc) -> String {
    if item.downcast::<Transform>().is_some() {
        // Slint also puts the element's drop shadow, which has no name, under the `Transform`.
        return std::iter::successors(item.first_child(), ItemRc::next_sibling)
            .map(|child| name_of(&child))
            .find(|name| !name.is_empty())
            .unwrap_or_default();
    }
    let Some((type_name, id)) = item
        .element_type_names_and_ids(0)
        .and_then(|names| names.into_iter().next())
    else {
        return String::new();
    };
    if id.is_empty() {
        type_name.into()
    } else {
        id.into()
    }
}
