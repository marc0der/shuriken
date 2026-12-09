//! The element tree of a rendered window, read from Slint's item tree, for the layout checks
//! (`specs/003-ui-test-harness.md`, FR-8).

use i_slint_core::item_tree::ItemRc;
use i_slint_core::window::WindowInner;
use slint::ComponentHandle;

/// A rectangle in logical pixels, relative to the window.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

/// One item of the window.
#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    /// The element's id, such as `AppWindow::name-text`, else its type, such as `Rectangle`.
    pub name: String,
    /// The index of the parent node in `ElementTree::nodes`; `None` for the root.
    pub parent: Option<usize>,
    pub children: Vec<usize>,
    pub rect: Rect,
}

/// Every item of a window, the root first, each parent before its children.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ElementTree {
    pub nodes: Vec<Node>,
}

impl ElementTree {
    /// Reads the element tree of `component`'s window. The tree is empty when the window was
    /// compiled without element debug info.
    pub fn read(component: &impl ComponentHandle) -> Self {
        let window = WindowInner::from_pub(component.window());
        window.ensure_tree_instantiated();
        let root = ItemRc::new_root(window.component());
        let mut tree = Self::default();
        if root.element_count().is_some() {
            tree.add(&root, None);
        }
        tree
    }

    fn add(&mut self, item: &ItemRc, parent: Option<usize>) {
        let index = self.nodes.len();
        let geometry = item.geometry();
        let origin = item.map_to_window(geometry.origin);
        self.nodes.push(Node {
            name: name_of(item),
            parent,
            children: Vec::new(),
            rect: Rect {
                x: origin.x,
                y: origin.y,
                width: geometry.size.width,
                height: geometry.size.height,
            },
        });
        if let Some(parent) = parent {
            self.nodes[parent].children.push(index);
        }
        let mut child = item.first_child();
        while let Some(item) = child {
            self.add(&item, Some(index));
            child = item.next_sibling();
        }
    }

    /// The nodes whose name ends with `suffix`, such as `::name-text`.
    pub fn named<'a>(&'a self, suffix: &'a str) -> impl Iterator<Item = &'a Node> {
        self.nodes
            .iter()
            .filter(move |node| node.name.ends_with(suffix))
    }

    /// The ancestors of `node`, its parent first.
    pub fn ancestors<'a>(&'a self, node: &'a Node) -> impl Iterator<Item = &'a Node> {
        std::iter::successors(node.parent.map(|parent| &self.nodes[parent]), |node| {
            node.parent.map(|parent| &self.nodes[parent])
        })
    }
}

fn name_of(item: &ItemRc) -> String {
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
