// ForegramPM — layout engine: order of the items across each layer.
// Copyright (C) 2026 Maxime MARCONATO (MaaaX / EPOCH84)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::layers::Layered;

/// How many times the layers are swept down then up.
const SWEEPS: usize = 8;

/// Orders the items of each layer so that few edges cross: each layer in
/// turn is sorted by the barycentre of the neighbours of its items in the
/// layer just swept, down the layers then up, a few times; the order with
/// the fewest crossings met is kept, the first one on a tie.
pub(crate) fn order(graph: &mut Layered) {
    if graph.layers.len() < 2 {
        return;
    }
    let mut rank = vec![0usize; graph.layer.len()];
    for layer in &graph.layers {
        number(layer, &mut rank);
    }
    let mut best = graph.layers.clone();
    let mut fewest = crossings(graph, &rank);
    for _ in 0..SWEEPS {
        if fewest == 0 {
            break;
        }
        for l in 1..graph.layers.len() {
            sort(&mut graph.layers[l], &graph.up, &mut rank);
        }
        for l in (0..graph.layers.len() - 1).rev() {
            sort(&mut graph.layers[l], &graph.down, &mut rank);
        }
        let count = crossings(graph, &rank);
        if count < fewest {
            fewest = count;
            best.clone_from(&graph.layers);
        }
    }
    graph.layers = best;
}

/// Writes the rank of each item of a layer.
fn number(layer: &[usize], rank: &mut [usize]) {
    for (place, &item) in layer.iter().enumerate() {
        rank[item] = place;
    }
}

/// Sorts a layer by the barycentre of the ranks of the neighbours of each
/// item, an item without a neighbour keeping its own rank as barycentre;
/// items of equal barycentre keep their order.
fn sort(layer: &mut [usize], neighbours: &[Vec<(usize, usize)>], rank: &mut [usize]) {
    // A barycentre is a sum over a count, compared without dividing.
    let key = |item: usize| -> (u128, u128) {
        let near = &neighbours[item];
        if near.is_empty() {
            (rank[item] as u128, 1)
        } else {
            let sum: usize = near.iter().map(|&(other, _)| rank[other]).sum();
            (sum as u128, near.len() as u128)
        }
    };
    let mut keyed: Vec<((u128, u128), usize)> =
        layer.iter().map(|&item| (key(item), item)).collect();
    keyed.sort_by(|(a, _), (b, _)| (a.0 * b.1).cmp(&(b.0 * a.1)));
    for (place, (_, item)) in keyed.into_iter().enumerate() {
        layer[place] = item;
    }
    number(layer, rank);
}

/// The number of crossings between the edges of consecutive layers, two
/// edges that share an end not crossing.
pub(crate) fn crossings(graph: &Layered, rank: &[usize]) -> u64 {
    let mut total = 0;
    for pair in graph.layers.windows(2) {
        let (layer, next) = (&pair[0], &pair[1]);
        let mut pairs: Vec<(usize, usize)> = layer
            .iter()
            .flat_map(|&item| {
                graph.down[item]
                    .iter()
                    .map(move |&(other, _)| (rank[item], rank[other]))
            })
            .collect();
        pairs.sort_unstable();
        // Edges taken by rank of their upper end: each one crosses the
        // edges already seen whose lower end stands after its own. A tree
        // of partial sums counts them.
        let mut tree = vec![0u64; next.len() + 1];
        for (seen, &(_, lower)) in pairs.iter().enumerate() {
            let mut before = 0;
            let mut i = lower + 1;
            while i > 0 {
                before += tree[i];
                i -= 1 << i.trailing_zeros();
            }
            total += seen as u64 - before;
            let mut i = lower + 1;
            while i < tree.len() {
                tree[i] += 1;
                i += 1 << i.trailing_zeros();
            }
        }
    }
    total
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layers::layered;

    fn ranks(graph: &Layered) -> Vec<usize> {
        let mut rank = vec![0; graph.layer.len()];
        for layer in &graph.layers {
            number(layer, &mut rank);
        }
        rank
    }

    #[test]
    fn crossings_are_counted_between_consecutive_layers() {
        // 0 and 1 above, 2 and 3 below: 0 → 3 and 1 → 2 cross.
        let graph = layered(4, &[(0, 3), (1, 2)]);
        assert_eq!(crossings(&graph, &ranks(&graph)), 1);
        // Parallel: none.
        let graph = layered(4, &[(0, 2), (1, 3)]);
        assert_eq!(crossings(&graph, &ranks(&graph)), 0);
        // Edges that share an end do not cross.
        let graph = layered(3, &[(0, 1), (0, 2), (0, 1)]);
        assert_eq!(crossings(&graph, &ranks(&graph)), 0);
        // A complete bipartite graph of 3 and 3: 3 × 3 pairs of pairs.
        let ends: Vec<(usize, usize)> = (0..3).flat_map(|a| (3..6).map(move |b| (a, b))).collect();
        let graph = layered(6, &ends);
        assert_eq!(crossings(&graph, &ranks(&graph)), 9);
    }

    #[test]
    fn the_sweeps_undo_a_crossing() {
        let mut graph = layered(4, &[(0, 3), (1, 2)]);
        order(&mut graph);
        assert_eq!(crossings(&graph, &ranks(&graph)), 0);
        assert_eq!(graph.layers, [vec![0, 1], vec![3, 2]]);
    }

    #[test]
    fn the_best_order_met_is_kept() {
        // Whatever the sweeps do, the result never has more crossings
        // than the order of the graph.
        let ends = [
            (0, 4),
            (0, 5),
            (1, 3),
            (2, 3),
            (1, 5),
            (2, 4),
            (3, 6),
            (5, 6),
            (4, 7),
        ];
        let mut graph = layered(8, &ends);
        let before = crossings(&graph, &ranks(&graph));
        order(&mut graph);
        let after = crossings(&graph, &ranks(&graph));
        assert!(after <= before, "{after} > {before}");
        // Every layer still holds the same items.
        let mut items: Vec<usize> = graph.layers.concat();
        items.sort_unstable();
        assert_eq!(items, (0..graph.layer.len()).collect::<Vec<_>>());
    }

    #[test]
    fn sweeps_that_gain_nothing_leave_the_order_of_the_graph() {
        // 1 → 2, 4 → 5, 6 → 7 and 6 → 2: one crossing as declared, and
        // one still after every sweep, though in another order. The first
        // order met with the fewest crossings is kept: that of the graph.
        let mut graph = layered(8, &[(4, 5), (6, 7), (1, 2), (7, 7), (6, 2)]);
        let declared = graph.layers.clone();
        assert_eq!(declared, [vec![0, 1, 3, 4, 6], vec![2, 5, 7]]);
        assert_eq!(crossings(&graph, &ranks(&graph)), 1);
        order(&mut graph);
        assert_eq!(crossings(&graph, &ranks(&graph)), 1);
        assert_eq!(graph.layers, declared);
    }

    #[test]
    fn an_item_without_a_neighbour_keeps_its_place() {
        // 1 has no edge: it stays between 0 and 2.
        let mut graph = layered(5, &[(0, 3), (2, 4)]);
        order(&mut graph);
        assert_eq!(graph.layers[0], [0, 1, 2]);
    }
}
