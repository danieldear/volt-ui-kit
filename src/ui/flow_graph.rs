//! A directed flow of stages: boxes in columns joined by arrows, each box
//! selectable. For pipelines and process maps ("what feeds what, and where is
//! it stuck"), not for free-form node editing.
//!
//! Layout is by column: every node names its column, nodes in a column stack
//! centred, and edges run from a node's trailing edge to the next node's
//! leading edge. State is colour, shape and a word together: the node's dot
//! and its state word, and a dashed line for blocked or switched-off edges.
use super::*;
use crate::declarative::AccessRole;
use crate::graphics::{StrokeStyle, VectorPath};
use std::{cell::RefCell, rc::Rc};

type Pick<C> = Rc<RefCell<dyn FnMut(&mut C, String)>>;

/// What a node is doing now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NodeState {
    /// Ready, nothing running.
    #[default]
    Idle,
    /// Work is running or flowing through.
    Active,
    /// Something needs a person, or is degraded.
    Attention,
    /// Stopped by a fault.
    Failed,
    /// Switched off on purpose (disabled, not configured, not built yet).
    Off,
}
impl NodeState {
    pub fn tint(self) -> ColorToken {
        match self {
            NodeState::Idle => ColorToken::Muted,
            NodeState::Active => ColorToken::Success,
            NodeState::Attention => ColorToken::Warning,
            NodeState::Failed => ColorToken::Error,
            NodeState::Off => ColorToken::Muted,
        }
    }
    pub fn word(self) -> &'static str {
        match self {
            NodeState::Idle => "Idle",
            NodeState::Active => "Active",
            NodeState::Attention => "Attention",
            NodeState::Failed => "Failed",
            NodeState::Off => "Off",
        }
    }
}

/// How an edge is drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EdgeState {
    #[default]
    Normal,
    /// Something is moving along it now: accent colour.
    Active,
    /// Flow is stopped here: dashed, in the error colour.
    Blocked,
    /// Not in use: dashed and muted.
    Off,
}

/// One box of a [`flow_graph`].
#[derive(Clone, Debug)]
pub struct FlowNode {
    id: String,
    label: String,
    detail: String,
    state: NodeState,
    column: usize,
    badge: Option<String>,
}
/// A node with a stable id (used for keys and selection) and a label.
pub fn flow_node(id: impl Into<String>, label: impl Into<String>) -> FlowNode {
    FlowNode {
        id: id.into(),
        label: label.into(),
        detail: String::new(),
        state: NodeState::Idle,
        column: 0,
        badge: None,
    }
}
impl FlowNode {
    /// One short line under the label: a count, a last time, a reason.
    pub fn detail(mut self, text: impl Into<String>) -> Self {
        self.detail = text.into();
        self
    }
    pub fn state(mut self, state: NodeState) -> Self {
        self.state = state;
        self
    }
    /// The column (stage) this node sits in, from 0 at the leading edge.
    pub fn column(mut self, column: usize) -> Self {
        self.column = column;
        self
    }
    /// A small count or tag at the trailing edge of the label line.
    pub fn badge(mut self, text: impl Into<String>) -> Self {
        self.badge = Some(text.into());
        self
    }
}

/// An arrow from one node id to another.
#[derive(Clone, Debug)]
pub struct FlowEdge {
    from: String,
    to: String,
    state: EdgeState,
}
pub fn flow_edge(from: impl Into<String>, to: impl Into<String>) -> FlowEdge {
    FlowEdge {
        from: from.into(),
        to: to.into(),
        state: EdgeState::Normal,
    }
}
impl FlowEdge {
    pub fn state(mut self, state: EdgeState) -> Self {
        self.state = state;
        self
    }
}

/// See [`flow_graph`].
pub struct FlowGraph<C> {
    key: Option<String>,
    nodes: Vec<FlowNode>,
    edges: Vec<FlowEdge>,
    size: [f32; 2],
    node_size: [f32; 2],
    selected: Option<String>,
    on_select: Option<Pick<C>>,
}

/// Stages in columns joined by arrows; pressing a node selects it.
///
/// ```rust,ignore
/// flow_graph(
///     [flow_node("in", "Inputs").column(0), flow_node("out", "Ledger").column(1)],
///     [flow_edge("in", "out").state(EdgeState::Active)],
/// )
/// .key("pipeline")
/// .size(960., 260.)
/// .selected(app.selected.clone())
/// .on_select(|app: &mut App, id| app.selected = Some(id))
/// ```
///
/// Nodes are keyed `{key}-{id}`. The graph has a fixed size: put it in a
/// horizontally scrolling container where the window can be narrower.
pub fn flow_graph<C>(
    nodes: impl IntoIterator<Item = FlowNode>,
    edges: impl IntoIterator<Item = FlowEdge>,
) -> FlowGraph<C> {
    FlowGraph {
        key: None,
        nodes: nodes.into_iter().collect(),
        edges: edges.into_iter().collect(),
        size: [960., 260.],
        node_size: [132., 60.],
        selected: None,
        on_select: None,
    }
}
impl<C> FlowGraph<C> {
    /// Required: node keys derive from it.
    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.key = Some(key.into());
        self
    }
    pub fn size(mut self, width: f32, height: f32) -> Self {
        self.size = [width, height];
        self
    }
    pub fn node_size(mut self, width: f32, height: f32) -> Self {
        self.node_size = [width, height];
        self
    }
    pub fn selected(mut self, id: Option<String>) -> Self {
        self.selected = id;
        self
    }
    pub fn on_select(mut self, f: impl FnMut(&mut C, String) + 'static) -> Self {
        self.on_select = Some(Rc::new(RefCell::new(f)));
        self
    }
}

/// Top-left corner of every node, in node order.
pub fn flow_layout(
    columns: &[usize],
    size: [f32; 2],
    node_size: [f32; 2],
    row_gap: f32,
) -> Vec<[f32; 2]> {
    let cols = columns.iter().copied().max().map_or(1, |m| m + 1);
    let pad = 2.;
    let step = if cols > 1 {
        (size[0] - 2. * pad - node_size[0]).max(0.) / (cols - 1) as f32
    } else {
        0.
    };
    let mut count = vec![0usize; cols];
    for c in columns {
        count[*c] += 1;
    }
    let mut seen = vec![0usize; cols];
    columns
        .iter()
        .map(|&c| {
            let n = count[c] as f32;
            let total = n * node_size[1] + (n - 1.).max(0.) * row_gap;
            let y0 = ((size[1] - total) / 2.).max(pad);
            let row = seen[c] as f32;
            seen[c] += 1;
            let x = if cols > 1 {
                pad + c as f32 * step
            } else {
                (size[0] - node_size[0]) / 2.
            };
            [x, y0 + row * (node_size[1] + row_gap)]
        })
        .collect()
}

impl<C: 'static> From<FlowGraph<C>> for Element<C> {
    fn from(g: FlowGraph<C>) -> Self {
        let Some(key) = g.key.filter(|k| !k.is_empty()) else {
            let mut e = Element::new(Kind::Column);
            e.validation_error = Some("flow_graph requires a key".into());
            return e;
        };
        let [w, h] = g.size;
        let [nw, nh] = g.node_size;
        let columns: Vec<usize> = g.nodes.iter().map(|n| n.column).collect();
        let at = flow_layout(&columns, g.size, g.node_size, 12.);
        let index = |id: &str| g.nodes.iter().position(|n| n.id == id);
        let lines: Vec<([f32; 2], [f32; 2], EdgeState)> = g
            .edges
            .iter()
            .filter_map(|e| {
                let (a, b) = (index(&e.from)?, index(&e.to)?);
                let from = [at[a][0] + nw, at[a][1] + nh / 2.];
                let to = [at[b][0], at[b][1] + nh / 2.];
                Some((from, to, e.state))
            })
            .collect();
        let edges = canvas(move |c| {
            for (from, to, state) in &lines {
                let (color, width) = match state {
                    EdgeState::Normal => (ColorToken::Muted.alpha(55), 1.25),
                    EdgeState::Active => (ColorToken::Primary.alpha(100), 1.75),
                    EdgeState::Blocked => (ColorToken::Error.alpha(100), 1.5),
                    EdgeState::Off => (ColorToken::Muted.alpha(40), 1.25),
                };
                let end = [to[0] - 5., to[1]];
                let dx = ((end[0] - from[0]) / 2.).max(12.);
                let path = VectorPath::new().move_to(from[0], from[1]).cubic_to(
                    [from[0] + dx, from[1]],
                    [end[0] - dx, end[1]],
                    end,
                );
                let mut style = StrokeStyle::new(width).round();
                if matches!(state, EdgeState::Blocked) {
                    style = style.dash([4., 4.]);
                } else if matches!(state, EdgeState::Off) {
                    style = style.dash([1., 4.]);
                }
                c.stroke_with(path, color.clone(), style);
                let head = VectorPath::new()
                    .move_to(to[0], to[1])
                    .line_to(to[0] - 6., to[1] - 3.5)
                    .line_to(to[0] - 6., to[1] + 3.5)
                    .close();
                c.fill(head, color);
            }
        })
        .width(w)
        .height(h);
        let mut layers: Vec<Element<C>> = vec![vstack![edges].width(w).height(h).into()];
        for (n, [x, y]) in g.nodes.into_iter().zip(at) {
            let selected = g.selected.as_deref() == Some(n.id.as_str());
            let tint = n.state.tint();
            let dot: Element<C> = if n.state == NodeState::Off {
                hstack![]
                    .width(7.)
                    .height(7.)
                    .rounded(Rounding::Full)
                    .border_color(tint)
                    .border_width(1.25)
                    .into()
            } else {
                hstack![]
                    .width(7.)
                    .height(7.)
                    .rounded(Rounding::Full)
                    .background(tint)
                    .into()
            };
            let mut head: Vec<Element<C>> = vec![
                dot,
                text(n.label.clone())
                    .font_size(12.5)
                    .font_weight(600)
                    .no_wrap(true)
                    .max_lines(1)
                    .flex(1.)
                    .into(),
            ];
            if let Some(b) = &n.badge {
                head.push(
                    text(b.clone())
                        .font_size(11.)
                        .font_weight(600)
                        .tabular_figures(true)
                        .no_wrap(true)
                        .color(ColorToken::Muted)
                        .into(),
                );
            }
            let detail = if n.detail.is_empty() {
                n.state.word().to_owned()
            } else {
                format!("{} · {}", n.state.word(), n.detail)
            };
            let label = format!("{}, {detail}", n.label);
            let mut node = vstack![
                hstack(head).gap(6., Axis::Horizontal).align(Align::Center),
                text(detail)
                    .font_size(11.)
                    .max_lines(2)
                    .tabular_figures(true)
                    .color(ColorToken::Muted),
            ]
            .key(format!("{key}-{}", n.id))
            .width(nw)
            .height(nh)
            .gap(3., Axis::Vertical)
            .padding(9., Edge::Horizontal)
            .padding(8., Edge::Vertical)
            .rounded(8.)
            .background(ColorToken::Base200)
            .border_color(if selected {
                ColorToken::Primary
            } else {
                ColorToken::Border
            })
            .border_width(if selected { 1.5 } else { 1. })
            .accessible_label(label)
            .pressed_style(|s| s.opacity(0.85));
            node.0.node.access_role = Some(AccessRole::Button);
            node.0.node.access_selected = Some(selected);
            if let Some(pick) = g.on_select.clone() {
                let id = n.id.clone();
                node = node.on_click_with(move |c: &mut C, _| (pick.borrow_mut())(c, id.clone()));
            }
            // A full-size layer per node, its padding placing the node; layers
            // without handlers let presses through to the node beneath.
            layers.push(
                vstack![node]
                    .width(w)
                    .height(h)
                    .align(Align::Start)
                    .padding(x, Edge::Left)
                    .padding(y, Edge::Top)
                    .into(),
            );
        }
        zstack(layers)
            .key(key)
            .width(w)
            .height(h)
            .align(Align::Start)
            .into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn columns_spread_across_the_width_and_rows_centre() {
        let at = flow_layout(&[0, 1, 1, 2], [400., 200.], [100., 40.], 10.);
        assert_eq!(at[0], [2., 80.]);
        assert_eq!(at[3][0], 298.);
        // Two nodes in column 1: 90 tall together, centred in 200.
        assert_eq!(at[1], [150., 55.]);
        assert_eq!(at[2], [150., 105.]);
    }

    #[test]
    fn a_graph_without_a_key_is_rejected() {
        let e: Element<()> = flow_graph([flow_node("a", "A")], []).into();
        assert!(e.validation_error.is_some());
    }

    #[test]
    fn selected_nodes_expose_access_selected() {
        let e: Element<()> = flow_graph(
            [flow_node("a", "A"), flow_node("b", "B").column(1)],
            [flow_edge("a", "b")],
        )
        .key("flow")
        .selected(Some("b".into()))
        .into();
        let [a, b] = [&e.children[1].children[0], &e.children[2].children[0]];
        assert_eq!(a.node.access_selected, Some(false));
        assert_eq!(b.node.access_selected, Some(true));
    }
}
