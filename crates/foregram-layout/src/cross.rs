// ForegramPM — layout engine: coordinates of the items across their layer.
// Copyright (C) 2026 Maxime MARCONATO (MaaaX / EPOCH84)
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::layers::Layered;

/// What an item takes across its layer.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Room {
    /// Its size; none for a dummy.
    pub size: i64,
    /// Room kept free before and after it, for the loops of a node.
    pub before: i64,
    /// See `before`.
    pub after: i64,
}

/// How many times the layers are swept down then up.
const SWEEPS: usize = 2;

/// The coordinate of each item across its layer, where its size starts.
///
/// The order of each layer is kept, two nodes at least `node_gap` apart,
/// an edge that crosses the layer at least `edge_gap` from its neighbours.
/// Each layer is first packed and centred; then, down the layers and up, a
/// few times, each item is moved as close to the middle of its neighbours
/// in the layer just placed as the others allow, and at last to the middle
/// of all its neighbours.
pub(crate) fn place(graph: &Layered, rooms: &[Room], node_gap: i64, edge_gap: i64) -> Vec<i64> {
    let mut at = vec![0i64; rooms.len()];
    // The start of each item from the start of its layer, when packed.
    let mut offset = vec![0i64; rooms.len()];
    for layer in &graph.layers {
        let mut cursor = 0;
        let mut last: Option<usize> = None;
        for &item in layer {
            if let Some(last) = last {
                let both_nodes = graph.is_node(last) && graph.is_node(item);
                cursor += if both_nodes { node_gap } else { edge_gap };
            }
            cursor += rooms[item].before;
            offset[item] = cursor;
            cursor += rooms[item].size + rooms[item].after;
            last = Some(item);
        }
        for &item in layer {
            at[item] = offset[item] - cursor.div_euclid(2);
        }
    }
    let count = graph.layers.len();
    for _ in 0..SWEEPS {
        for l in 1..count {
            settle(&graph.layers[l], &[&graph.up], rooms, &offset, &mut at);
        }
        for l in (0..count.max(1) - 1).rev() {
            settle(&graph.layers[l], &[&graph.down], rooms, &offset, &mut at);
        }
    }
    let both = [&graph.up, &graph.down];
    for l in 0..count {
        settle(&graph.layers[l], &both, rooms, &offset, &mut at);
    }
    for l in (0..count).rev() {
        settle(&graph.layers[l], &both, rooms, &offset, &mut at);
    }
    at
}

/// Moves the items of a layer, in their order and no closer than packed,
/// as near as the sum of squares allows to where each would like to be:
/// its middle on the mean of the middles of its neighbours, or where it is
/// when it has none.
fn settle(
    layer: &[usize],
    sides: &[&Vec<Vec<(usize, usize)>>],
    rooms: &[Room],
    offset: &[i64],
    at: &mut [i64],
) {
    // Twice the middle of an item, so that an odd size stays exact.
    let middle = |item: usize| 2 * at[item] + rooms[item].size;
    let wished: Vec<i64> = layer
        .iter()
        .map(|&item| {
            let near = sides.iter().flat_map(|side| side[item].iter());
            let (sum, count) = near.fold((0i128, 0i128), |(sum, count), &(other, _)| {
                (sum + i128::from(middle(other)), count + 1)
            });
            if count == 0 {
                at[item]
            } else {
                let mean = narrow(sum.div_euclid(count));
                (mean - rooms[item].size).div_euclid(2)
            }
        })
        .collect();
    // Seen from the packed layer, the wishes must only not decrease:
    // neighbours whose wishes are out of order are pooled on their mean.
    let mut pools: Vec<(i128, i128)> = Vec::new();
    for (&item, &wish) in layer.iter().zip(&wished) {
        let mut pool = (i128::from(wish - offset[item]), 1i128);
        while let Some(&(sum, count)) = pools.last() {
            if sum * pool.1 <= pool.0 * count {
                break;
            }
            pool = (pool.0 + sum, pool.1 + count);
            pools.pop();
        }
        pools.push(pool);
    }
    let mut items = layer.iter();
    for (sum, count) in pools {
        let start = narrow(sum.div_euclid(count));
        for _ in 0..count {
            if let Some(&item) = items.next() {
                at[item] = start + offset[item];
            }
        }
    }
}

/// A mean of coordinates, back in their type.
fn narrow(value: i128) -> i64 {
    // fallback: a mean of i64 values is an i64
    i64::try_from(value).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layers::layered;

    fn rooms(sizes: &[i64]) -> Vec<Room> {
        sizes
            .iter()
            .map(|&size| Room {
                size,
                ..Room::default()
            })
            .collect()
    }

    #[test]
    fn a_layer_alone_is_packed_around_zero() {
        let graph = layered(3, &[]);
        let at = place(&graph, &rooms(&[100, 200, 100]), 50, 10);
        // 100 + 50 + 200 + 50 + 100 = 500, centred.
        assert_eq!(at, [-250, -100, 150]);
    }

    #[test]
    fn a_node_stands_in_the_middle_of_its_neighbours() {
        // 0 and 1 lead to 2: its middle is between theirs.
        let graph = layered(3, &[(0, 2), (1, 2)]);
        let at = place(&graph, &rooms(&[100, 100, 40]), 50, 10);
        assert_eq!(at[1] - at[0], 150);
        assert_eq!(2 * at[2] + 40, (2 * at[0] + 100 + 2 * at[1] + 100) / 2);
    }

    #[test]
    fn two_nodes_that_wish_the_same_place_share_it() {
        // 1 and 2 both follow 0: they cannot both face it, and stand
        // packed, their pair centred on it.
        let graph = layered(3, &[(0, 1), (0, 2)]);
        let at = place(&graph, &rooms(&[100, 100, 100]), 50, 10);
        assert_eq!(at[2] - at[1], 150);
        assert_eq!(2 * at[0] + 100, (2 * at[1] + 100 + 2 * at[2] + 100) / 2);
    }

    #[test]
    fn a_long_edge_shares_its_layer_with_the_node_it_skips() {
        // 0 → 1 → 2 and 0 → 2: the node 1 and the crossing of its layer
        // by the long edge both wish to face 0 and 2. They stand packed,
        // an edge gap apart, their pair centred on that wish.
        let graph = layered(3, &[(0, 1), (1, 2), (0, 2)]);
        let at = place(&graph, &rooms(&[100, 100, 100, 0]), 50, 10);
        assert_eq!(at, [-50, -80, -50, 30]);
    }

    #[test]
    fn the_room_of_a_loop_is_kept_free() {
        let graph = layered(2, &[]);
        let mut rooms = rooms(&[100, 100]);
        rooms[0].after = 30;
        rooms[1].before = 20;
        let at = place(&graph, &rooms, 50, 10);
        assert_eq!(at[1] - at[0], 100 + 30 + 50 + 20);
    }

    #[test]
    fn the_order_and_the_gaps_hold_whatever_the_wishes() {
        // A bipartite graph whose wishes all conflict.
        let ends = [
            (0, 5),
            (1, 5),
            (2, 5),
            (3, 4),
            (3, 5),
            (0, 4),
            (2, 6),
            (1, 6),
        ];
        let graph = layered(7, &ends);
        let sizes = [300, 100, 500, 100, 200, 700, 100];
        let at = place(&graph, &rooms(&sizes), 50, 10);
        for layer in &graph.layers {
            for pair in layer.windows(2) {
                let (a, b) = (pair[0], pair[1]);
                assert!(at[b] >= at[a] + sizes[a] + 50, "{a} and {b}: {at:?}");
            }
        }
    }
}
