//! A* pathfinding on the tile grid (8-directional, no corner cutting).

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use crate::map::Map;
use crate::math::{Rect, TilePos};

const STRAIGHT: i32 = 10;
const DIAGONAL: i32 = 14;
const MAX_EXPANSIONS: usize = 30_000;

/// Admissible octile heuristic to the region "within `reach` of `goal`".
fn heuristic(goal: &Rect, reach: i32, t: TilePos) -> i32 {
    let (dx, dy) = goal.axis_dist(t);
    let (dx, dy) = ((dx - reach).max(0), (dy - reach).max(0));
    STRAIGHT * dx.max(dy) + (DIAGONAL - STRAIGHT) * dx.min(dy)
}

/// Finds a path from `start` to any walkable tile within Chebyshev distance
/// `reach` of `goal`. If the goal is unreachable the path leads to the closest
/// reachable tile instead (it may be empty if `start` is already the closest).
///
/// The returned tiles exclude `start` and are ordered start → goal.
pub fn find_path(map: &Map, start: TilePos, goal: Rect, reach: i32) -> Vec<TilePos> {
    if !map.in_bounds(start) || goal.cheb_dist(start) <= reach {
        return Vec::new();
    }
    let w = map.width;
    let n = (map.width * map.height) as usize;
    let idx = |t: TilePos| (t.y * w + t.x) as usize;
    let pos = |i: usize| TilePos::new(i as i32 % w, i as i32 / w);

    let mut g = vec![i32::MAX; n];
    let mut came = vec![u32::MAX; n];
    let mut closed = vec![false; n];
    let mut open = BinaryHeap::new();

    let s = idx(start);
    g[s] = 0;
    let h0 = heuristic(&goal, reach, start);
    open.push(Reverse((h0, h0, s)));
    let mut best = (h0, 0, s);
    let mut expansions = 0;

    while let Some(Reverse((_, h, i))) = open.pop() {
        if closed[i] {
            continue;
        }
        closed[i] = true;
        if (h, g[i]) < (best.0, best.1) {
            best = (h, g[i], i);
        }
        if h == 0 {
            break;
        }
        expansions += 1;
        if expansions > MAX_EXPANSIONS {
            break;
        }
        let t = pos(i);
        for dy in -1..=1 {
            for dx in -1..=1 {
                if dx == 0 && dy == 0 {
                    continue;
                }
                let nt = TilePos::new(t.x + dx, t.y + dy);
                if !map.is_walkable(nt) {
                    continue;
                }
                let diagonal = dx != 0 && dy != 0;
                if diagonal
                    && (!map.is_walkable(TilePos::new(t.x + dx, t.y))
                        || !map.is_walkable(TilePos::new(t.x, t.y + dy)))
                {
                    continue;
                }
                let ni = idx(nt);
                if closed[ni] {
                    continue;
                }
                let ng = g[i] + if diagonal { DIAGONAL } else { STRAIGHT };
                if ng < g[ni] {
                    g[ni] = ng;
                    came[ni] = i as u32;
                    let nh = heuristic(&goal, reach, nt);
                    open.push(Reverse((ng + nh, nh, ni)));
                }
            }
        }
    }

    let mut path = Vec::new();
    let mut cur = best.2;
    while cur != s {
        path.push(pos(cur));
        cur = came[cur] as usize;
    }
    path.reverse();
    path
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::Terrain;

    #[test]
    fn straight_path() {
        let map = Map::new(10, 10);
        let p = find_path(&map, TilePos::new(0, 0), Rect::tile(TilePos::new(5, 0)), 0);
        assert_eq!(p.len(), 5);
        assert_eq!(*p.last().unwrap(), TilePos::new(5, 0));
    }

    #[test]
    fn goes_around_wall() {
        let mut map = Map::new(10, 10);
        for y in 0..9 {
            map.set_terrain(TilePos::new(5, y), Terrain::Water);
        }
        let p = find_path(&map, TilePos::new(0, 0), Rect::tile(TilePos::new(9, 0)), 0);
        assert_eq!(*p.last().unwrap(), TilePos::new(9, 0));
        assert!(p.iter().all(|&t| map.is_walkable(t)));
        assert!(p.contains(&TilePos::new(5, 9)));
    }

    #[test]
    fn unreachable_goal_gets_closest() {
        let mut map = Map::new(10, 10);
        for y in 0..10 {
            map.set_terrain(TilePos::new(5, y), Terrain::Water);
        }
        let p = find_path(&map, TilePos::new(0, 0), Rect::tile(TilePos::new(9, 0)), 0);
        assert_eq!(*p.last().unwrap(), TilePos::new(4, 0));
    }

    #[test]
    fn reach_stops_adjacent() {
        let map = Map::new(10, 10);
        let p = find_path(&map, TilePos::new(0, 0), Rect::new(6, 0, 2, 2), 1);
        assert_eq!(*p.last().unwrap(), TilePos::new(5, 0));
    }
}
