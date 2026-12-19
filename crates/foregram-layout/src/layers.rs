// ForegramPM — layout engine: cycles broken, layers, long edges cut into chains.
// Copyright (C) 2026 Maxime MARCONATO (MaaaX / EPOCH84)
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::VecDeque;

/// An edge between two different nodes, as the layers see it: the items
/// it goes through, one per layer, from its end in the lowest layer to its
/// end in the highest.
#[derive(Clone, Debug)]
pub(crate) struct Chain {
    /// The node of the lowest layer, a dummy item per layer crossed, the
    /// node of the highest layer.
    pub items: Vec<usize>,
    /// Whether the edge runs against the layers: its source is the last
    /// item, not the first.
    pub flipped: bool,
}

/// The graph cut into layers. An item is a node — the items `0..n` are
/// the nodes, in graph order — or a dummy, the point where a long edge
/// crosses a layer.
#[derive(Clone, Debug)]
pub(crate) struct Layered {
    /// The number of nodes.
    pub nodes: usize,
    /// The layer of each item.
    pub layer: Vec<usize>,
    /// The chain of each edge; `None` for a loop.
    pub chains: Vec<Option<Chain>>,
    /// The items of each layer, in their order across the layer.
    pub layers: Vec<Vec<usize>>,
    /// For each item, its neighbours in the layer before, with the edge.
    pub up: Vec<Vec<(usize, usize)>>,
    /// For each item, its neighbours in the layer after, with the edge.
    pub down: Vec<Vec<(usize, usize)>>,
}

impl Layered {
    /// Whether an item is a node, not the crossing of a layer by an edge.
    pub fn is_node(&self, item: usize) -> bool {
        item < self.nodes
    }
}

/// The edges to turn round so that no cycle is left: those that, in a
/// depth-first walk from each node in graph order, following the edges in
/// graph order, lead back to a node still being walked. Loops are left
/// out: they join no two layers.
fn reversed(nodes: usize, ends: &[(usize, usize)]) -> Vec<bool> {
    let mut out: Vec<Vec<usize>> = vec![Vec::new(); nodes];
    for (edge, &(source, target)) in ends.iter().enumerate() {
        if source != target {
            out[source].push(edge);
        }
    }
    const NEW: u8 = 0;
    const OPEN: u8 = 1;
    const DONE: u8 = 2;
    let mut state = vec![NEW; nodes];
    let mut reversed = vec![false; ends.len()];
    for root in 0..nodes {
        if state[root] != NEW {
            continue;
        }
        state[root] = OPEN;
        // The walk keeps its own stack: a path of the graph may be as long
        // as the graph.
        let mut stack = vec![(root, 0usize)];
        while let Some(top) = stack.last_mut() {
            let node = top.0;
            let edge = out[node].get(top.1).copied();
            top.1 += 1;
            match edge {
                Some(edge) => {
                    let to = ends[edge].1;
                    if state[to] == NEW {
                        state[to] = OPEN;
                        stack.push((to, 0));
                    } else if state[to] == OPEN {
                        reversed[edge] = true;
                    }
                }
                None => {
                    state[node] = DONE;
                    stack.pop();
                }
            }
        }
    }
    reversed
}

/// The layer of each node: the longest path that leads to it, then each
/// node moved as close to its successors as they allow, so that a node
/// nothing leads to does not stay in the first layer far from what it
/// leads to.
fn longest_path(nodes: usize, arcs: &[(usize, usize)]) -> Vec<usize> {
    let mut successors: Vec<Vec<usize>> = vec![Vec::new(); nodes];
    let mut waiting = vec![0usize; nodes];
    for &(from, to) in arcs {
        successors[from].push(to);
        waiting[to] += 1;
    }
    let mut layer = vec![0usize; nodes];
    let mut order = Vec::with_capacity(nodes);
    let mut ready: VecDeque<usize> = (0..nodes).filter(|&node| waiting[node] == 0).collect();
    while let Some(node) = ready.pop_front() {
        order.push(node);
        for &next in &successors[node] {
            layer[next] = layer[next].max(layer[node] + 1);
            waiting[next] -= 1;
            if waiting[next] == 0 {
                ready.push_back(next);
            }
        }
    }
    // Successors first, so that each node sees where they ended.
    for &node in order.iter().rev() {
        let nearest = successors[node].iter().map(|&next| layer[next]).min();
        if let Some(nearest) = nearest
            && nearest > layer[node] + 1
        {
            layer[node] = nearest - 1;
        }
    }
    layer
}

/// Cuts a graph into layers. `ends` gives, for each edge, the index of
/// its source and of its target among the `nodes` nodes.
pub(crate) fn layered(nodes: usize, ends: &[(usize, usize)]) -> Layered {
    let reversed = reversed(nodes, ends);
    // Each edge that is not a loop, turned so that it runs with the layers.
    let arcs: Vec<(usize, usize, usize, bool)> = ends
        .iter()
        .enumerate()
        .filter(|&(_, &(source, target))| source != target)
        .map(|(edge, &(source, target))| {
            if reversed[edge] {
                (target, source, edge, true)
            } else {
                (source, target, edge, false)
            }
        })
        .collect();
    let pairs: Vec<(usize, usize)> = arcs.iter().map(|&(from, to, _, _)| (from, to)).collect();
    let mut layer = longest_path(nodes, &pairs);

    // fallback: a graph without a node has no layer
    let count = layer.iter().map(|&l| l + 1).max().unwrap_or_default();
    let mut layers: Vec<Vec<usize>> = vec![Vec::new(); count];
    for (node, &l) in layer.iter().enumerate() {
        layers[l].push(node);
    }
    let mut up: Vec<Vec<(usize, usize)>> = vec![Vec::new(); nodes];
    let mut down: Vec<Vec<(usize, usize)>> = vec![Vec::new(); nodes];
    let mut chains: Vec<Option<Chain>> = vec![None; ends.len()];
    for &(from, to, edge, flipped) in &arcs {
        let mut items = vec![from];
        let (after, before) = (layer[from] + 1, layer[to]);
        for (l, members) in layers.iter_mut().enumerate().take(before).skip(after) {
            let dummy = layer.len();
            layer.push(l);
            members.push(dummy);
            up.push(Vec::new());
            down.push(Vec::new());
            items.push(dummy);
        }
        items.push(to);
        for pair in items.windows(2) {
            down[pair[0]].push((pair[1], edge));
            up[pair[1]].push((pair[0], edge));
        }
        chains[edge] = Some(Chain { items, flipped });
    }
    Layered {
        nodes,
        layer,
        chains,
        layers,
        up,
        down,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_back_edge_of_the_walk_is_reversed() {
        // 0 → 1 → 2 → 0, and 2 → 3: the edge that closes the cycle.
        let ends = [(0, 1), (1, 2), (2, 0), (2, 3)];
        assert_eq!(reversed(4, &ends), [false, false, true, false]);
        // A loop is not an edge between layers.
        assert_eq!(reversed(1, &[(0, 0)]), [false]);
        // Two edges back and forth: the second closes the cycle.
        assert_eq!(reversed(2, &[(0, 1), (1, 0)]), [false, true]);
        // The walk starts from the first node, whatever the edges say.
        assert_eq!(reversed(2, &[(1, 0), (0, 1)]), [true, false]);
    }

    #[test]
    fn a_long_path_does_not_overflow_the_stack() {
        let nodes = 200_000;
        let ends: Vec<(usize, usize)> = (0..nodes - 1).map(|i| (i, i + 1)).collect();
        let graph = layered(nodes, &ends);
        assert_eq!(graph.layers.len(), nodes);
        assert_eq!(graph.layer[nodes - 1], nodes - 1);
    }

    #[test]
    fn a_node_is_one_layer_after_its_last_predecessor() {
        // 0 → 1 → 2 and 0 → 2: the longest path decides.
        assert_eq!(longest_path(3, &[(0, 1), (1, 2), (0, 2)]), [0, 1, 2]);
        // Nothing leads to 3, which leads to 2: it is moved next to it.
        assert_eq!(longest_path(4, &[(0, 1), (1, 2), (3, 2)]), [0, 1, 2, 1]);
        // A node alone stays in the first layer.
        assert_eq!(longest_path(2, &[]), [0, 0]);
        // Moved as far as its nearest successor allows, no further.
        assert_eq!(
            longest_path(5, &[(0, 1), (1, 2), (2, 3), (4, 3), (4, 1)]),
            [0, 1, 2, 3, 0]
        );
    }

    #[test]
    fn a_long_edge_crosses_each_layer_at_a_dummy() {
        // 0 → 1 → 2 → 3 and 0 → 3: two dummies, in layers 1 and 2.
        let graph = layered(4, &[(0, 1), (1, 2), (2, 3), (0, 3)]);
        assert_eq!(graph.layer, [0, 1, 2, 3, 1, 2]);
        assert_eq!(graph.layers, [vec![0], vec![1, 4], vec![2, 5], vec![3]]);
        let chain = graph.chains[3].as_ref().unwrap();
        assert_eq!(chain.items, [0, 4, 5, 3]);
        assert!(!chain.flipped);
        assert!(graph.is_node(3) && !graph.is_node(4));
        assert_eq!(graph.down[0], [(1, 0), (4, 3)]);
        assert_eq!(graph.up[3], [(2, 2), (5, 3)]);
        assert_eq!(graph.up[5], [(4, 3)]);
    }

    #[test]
    fn a_reversed_edge_keeps_its_ends_and_says_it_is_flipped() {
        let graph = layered(3, &[(0, 1), (1, 2), (2, 0), (1, 1)]);
        assert_eq!(graph.layer, [0, 1, 2, 1]);
        let chain = graph.chains[2].as_ref().unwrap();
        // From the lowest layer to the highest: the target first.
        assert_eq!(chain.items, [0, 3, 2]);
        assert!(chain.flipped);
        // The loop has no chain.
        assert!(graph.chains[3].is_none());
        assert!(graph.up[1].iter().all(|&(_, edge)| edge != 3));
    }

    #[test]
    fn an_empty_graph_has_no_layer() {
        let graph = layered(0, &[]);
        assert!(graph.layers.is_empty() && graph.chains.is_empty());
    }
}
