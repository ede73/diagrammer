use crate::ast::{CompassWall, LayoutConfig, LayoutConstraint, OrderRelation};
use std::collections::{HashMap, HashSet, VecDeque};

/// Resolved, scope-filtered, orientation-projected layout constraints for a single container
/// (either the root `GraphCanvas` or a single `GraphGroup`, strictly non-recursive).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ResolvedLayoutConstraints {
    /// Strict flow-axis ordering pairs `(u, v)` meaning `rank(u) < rank(v)` (cycle-free).
    pub flow_edges: Vec<(String, String)>,
    /// Targets pinned to the leading extreme of the flow axis (`first`, plus `north` in TD / `west` in LR).
    pub first_nodes: Vec<String>,
    /// Targets pinned to the terminal extreme of the flow axis (`last`, plus `south` in TD / `east` in LR).
    pub last_nodes: Vec<String>,
    /// Targets pinned to the leading edge of the lateral axis (`west` in TD / `north` in LR).
    pub lateral_start_nodes: Vec<String>,
    /// Targets pinned to the terminal edge of the lateral axis (`east` in TD / `south` in LR).
    pub lateral_end_nodes: Vec<String>,
    /// Groups of 2+ targets that must share the same flow-axis rank (`align` and `adjacent`).
    pub aligned_groups: Vec<Vec<String>>,
    /// Ordered chains of 2+ targets that must sit consecutively in exact written order (`adjacent`).
    pub adjacent_chains: Vec<Vec<String>>,
    /// Soft proximity clusters of 2+ targets (`together`).
    pub together_groups: Vec<Vec<String>>,
    /// Non-fatal diagnostics: target IDs mentioned in `layout { ... }` that are not direct local members.
    pub ignored_targets: Vec<String>,
}

impl ResolvedLayoutConstraints {
    pub fn is_empty(&self) -> bool {
        self.flow_edges.is_empty()
            && self.first_nodes.is_empty()
            && self.last_nodes.is_empty()
            && self.lateral_start_nodes.is_empty()
            && self.lateral_end_nodes.is_empty()
            && self.aligned_groups.is_empty()
            && self.adjacent_chains.is_empty()
            && self.together_groups.is_empty()
    }

    /// Resolve a container's `LayoutConfig` against its direct local member IDs and active orientation.
    ///
    /// - Out-of-scope or unknown targets are silently filtered out (recorded in `ignored_targets`),
    ///   never causing an error.
    /// - Compass walls (`north`/`south`/`east`/`west`) are projected onto the flow and lateral axes
    ///   according to `is_landscape` (`true` = LR, `false` = TD).
    /// - Contradictory ordering edges that would form a cycle are gracefully dropped.
    pub fn resolve(
        layout: Option<&LayoutConfig>,
        local_members: &HashSet<String>,
        is_landscape: bool,
    ) -> Self {
        let mut resolved = Self::default();
        let Some(cfg) = layout else {
            return resolved;
        };

        let mut ignored_set: HashSet<String> = HashSet::new();
        let mut filter_targets = |targets: &[String], ignored_out: &mut Vec<String>| -> Vec<String> {
            let mut kept = Vec::new();
            let mut seen = HashSet::new();
            for t in targets {
                if local_members.contains(t) {
                    if seen.insert(t.clone()) {
                        kept.push(t.clone());
                    }
                } else if ignored_set.insert(t.clone()) {
                    ignored_out.push(t.clone());
                }
            }
            kept
        };

        let push_unique = |vec: &mut Vec<String>, items: Vec<String>| {
            for item in items {
                if !vec.contains(&item) {
                    vec.push(item);
                }
            }
        };

        // Track reachability for cycle prevention in `flow_edges`
        let mut adj: HashMap<String, Vec<String>> = HashMap::new();
        let mut edge_set: HashSet<(String, String)> = HashSet::new();

        for constraint in &cfg.constraints {
            match constraint {
                LayoutConstraint::Order { lhs, relation, rhs } => {
                    let lhs_local = filter_targets(lhs, &mut resolved.ignored_targets);
                    let rhs_local = filter_targets(rhs, &mut resolved.ignored_targets);
                    let (sources, targets) = match relation {
                        OrderRelation::Before => (&lhs_local, &rhs_local),
                        OrderRelation::After => (&rhs_local, &lhs_local),
                    };
                    for u in sources {
                        for v in targets {
                            if u == v || edge_set.contains(&(u.clone(), v.clone())) {
                                continue;
                            }
                            // Only insert (u, v) if v cannot already reach u (prevents cycles)
                            if !can_reach(&adj, v, u) {
                                edge_set.insert((u.clone(), v.clone()));
                                adj.entry(u.clone()).or_default().push(v.clone());
                                resolved.flow_edges.push((u.clone(), v.clone()));
                            }
                        }
                    }
                }
                LayoutConstraint::First { targets } => {
                    let kept = filter_targets(targets, &mut resolved.ignored_targets);
                    push_unique(&mut resolved.first_nodes, kept);
                }
                LayoutConstraint::Last { targets } => {
                    let kept = filter_targets(targets, &mut resolved.ignored_targets);
                    push_unique(&mut resolved.last_nodes, kept);
                }
                LayoutConstraint::Align { targets } => {
                    let kept = filter_targets(targets, &mut resolved.ignored_targets);
                    if kept.len() >= 2 {
                        resolved.aligned_groups.push(kept);
                    }
                }
                LayoutConstraint::Adjacent { targets } => {
                    let kept = filter_targets(targets, &mut resolved.ignored_targets);
                    if kept.len() >= 2 {
                        resolved.aligned_groups.push(kept.clone());
                        resolved.adjacent_chains.push(kept);
                    }
                }
                LayoutConstraint::Together { targets } => {
                    let kept = filter_targets(targets, &mut resolved.ignored_targets);
                    if kept.len() >= 2 {
                        resolved.together_groups.push(kept);
                    }
                }
                LayoutConstraint::Wall { wall, targets } => {
                    let kept = filter_targets(targets, &mut resolved.ignored_targets);
                    match (is_landscape, wall) {
                        // Vertical (TD): North=first rank, South=last rank, West=left slot, East=right slot
                        (false, CompassWall::North) => push_unique(&mut resolved.first_nodes, kept),
                        (false, CompassWall::South) => push_unique(&mut resolved.last_nodes, kept),
                        (false, CompassWall::West) => push_unique(&mut resolved.lateral_start_nodes, kept),
                        (false, CompassWall::East) => push_unique(&mut resolved.lateral_end_nodes, kept),
                        // Horizontal (LR): West=first rank, East=last rank, North=top slot, South=bottom slot
                        (true, CompassWall::West) => push_unique(&mut resolved.first_nodes, kept),
                        (true, CompassWall::East) => push_unique(&mut resolved.last_nodes, kept),
                        (true, CompassWall::North) => push_unique(&mut resolved.lateral_start_nodes, kept),
                        (true, CompassWall::South) => push_unique(&mut resolved.lateral_end_nodes, kept),
                    }
                }
            }
        }

        // Prevent a node from being pinned to both `first` and `last` simultaneously (`first` wins)
        let first_set: HashSet<&String> = resolved.first_nodes.iter().collect();
        resolved.last_nodes.retain(|n| !first_set.contains(n));

        // Prevent a node from being pinned to both lateral extremes simultaneously (`lateral_start` wins)
        let lat_start_set: HashSet<&String> = resolved.lateral_start_nodes.iter().collect();
        resolved.lateral_end_nodes.retain(|n| !lat_start_set.contains(n));

        resolved
    }

    /// Apply flow-axis constraints (`first`, `last`, `align`, `before`/`after`) to an initial rank map.
    ///
    /// Runs bounded relaxation so ranks stay compact (0-based contiguous integers) and never diverge
    /// even if `align` and `flow_edges` interact.
    pub fn apply_to_ranks(&self, node_ids: &[String], ranks: &mut HashMap<String, usize>) {
        if self.is_empty() || node_ids.is_empty() {
            return;
        }

        // Ensure every node has an entry
        for id in node_ids {
            ranks.entry(id.clone()).or_insert(0);
        }

        // 1. Pin `first` nodes to rank 0; shift others down by +1 if any non-first node sits at 0
        //    so `first` nodes genuinely occupy the very first rank.
        if !self.first_nodes.is_empty() {
            let first_set: HashSet<&String> = self.first_nodes.iter().collect();
            let any_non_first_at_zero = node_ids
                .iter()
                .any(|id| !first_set.contains(id) && ranks.get(id).copied().unwrap_or(0) == 0);
            if any_non_first_at_zero {
                for id in node_ids {
                    if !first_set.contains(id) {
                        if let Some(r) = ranks.get_mut(id) {
                            *r += 1;
                        }
                    }
                }
            }
            for id in &self.first_nodes {
                if ranks.contains_key(id) {
                    ranks.insert(id.clone(), 0);
                }
            }
        }

        // 1b. Collapse `together` groups onto their earliest shared rank unless explicit `flow_edges`
        //     or `first`/`last` pins separate them.
        if !self.together_groups.is_empty() {
            let mut flow_adj: HashMap<String, Vec<String>> = HashMap::new();
            for (u, v) in &self.flow_edges {
                flow_adj.entry(u.clone()).or_default().push(v.clone());
            }
            let first_set: HashSet<&String> = self.first_nodes.iter().collect();
            let last_set: HashSet<&String> = self.last_nodes.iter().collect();

            for group in &self.together_groups {
                // Only collapse when no pair in the group has an explicit flow_edge ordering between them
                let mut has_explicit_order = false;
                for i in 0..group.len() {
                    for j in 0..group.len() {
                        if i != j && can_reach(&flow_adj, &group[i], &group[j]) {
                            has_explicit_order = true;
                            break;
                        }
                    }
                    if has_explicit_order {
                        break;
                    }
                }
                if has_explicit_order {
                    continue;
                }

                // Choose target rank = minimum rank among members (excluding pinned-last nodes if mixed)
                let collapsible: Vec<&String> = group
                    .iter()
                    .filter(|id| ranks.contains_key(*id) && !last_set.contains(*id) && !first_set.contains(*id))
                    .collect();
                if collapsible.len() >= 2 {
                    let min_r = collapsible
                        .iter()
                        .filter_map(|id| ranks.get(*id).copied())
                        .min()
                        .unwrap_or(0);
                    for id in collapsible {
                        ranks.insert(id.clone(), min_r);
                    }
                }
            }
        }

        // 2. Iteratively satisfy `align` (same rank) and `flow_edges` (rank(v) >= rank(u) + 1)
        let first_set: HashSet<&String> = self.first_nodes.iter().collect();
        let max_iters = node_ids.len().saturating_mul(4).max(8);
        for _ in 0..max_iters {
            let mut changed = false;

            // Enforce alignment groups: lift all members of an aligned group to their max rank
            // (unless any member is explicitly pinned `first`, in which case align to rank 0)
            for group in &self.aligned_groups {
                let pinned_first = group.iter().any(|id| first_set.contains(id));
                let target_r = if pinned_first {
                    0
                } else {
                    group
                        .iter()
                        .filter_map(|id| ranks.get(id).copied())
                        .max()
                        .unwrap_or(0)
                };
                for id in group {
                    if let Some(r) = ranks.get_mut(id) {
                        if *r != target_r {
                            *r = target_r;
                            changed = true;
                        }
                    }
                }
            }

            // Enforce strict flow ordering: rank(v) >= rank(u) + 1
            // Skip edges targeting a `first`-pinned node so `first` and `last` behave symmetrically
            // as hard extreme pins when a contradictory `u before first_node` is present.
            for (u, v) in &self.flow_edges {
                if first_set.contains(v) {
                    continue;
                }
                if let (Some(&ru), Some(&rv)) = (ranks.get(u), ranks.get(v)) {
                    if rv <= ru {
                        ranks.insert(v.clone(), ru + 1);
                        changed = true;
                    }
                }
            }

            if !changed {
                break;
            }
        }

        // 3. Pin `last` nodes strictly to the terminal rank
        if !self.last_nodes.is_empty() {
            let last_set: HashSet<&String> = self.last_nodes.iter().collect();
            let max_non_last = node_ids
                .iter()
                .filter(|id| !last_set.contains(id))
                .filter_map(|id| ranks.get(id).copied())
                .max();
            let terminal_rank = match max_non_last {
                Some(m) => m + 1,
                None => 0,
            };
            for id in &self.last_nodes {
                if ranks.contains_key(id) {
                    ranks.insert(id.clone(), terminal_rank);
                }
            }
        }

        // 4. Compact empty rank gaps while preserving relative ordering
        let mut distinct: Vec<usize> = ranks.values().copied().collect();
        distinct.sort_unstable();
        distinct.dedup();
        let remap: HashMap<usize, usize> = distinct
            .into_iter()
            .enumerate()
            .map(|(new_r, old_r)| (old_r, new_r))
            .collect();
        for r in ranks.values_mut() {
            if let Some(&mapped) = remap.get(r) {
                *r = mapped;
            }
        }
    }

    /// Apply lateral ordering constraints (`west`/`east` in TD or `north`/`south` in LR,
    /// `adjacent` contiguous chains, and soft `together` grouping) to a single layer's node order.
    pub fn apply_to_layer_order(&self, layer: &mut Vec<String>) {
        if layer.len() <= 1 || self.is_empty() {
            return;
        }

        let layer_set: HashSet<String> = layer.iter().cloned().collect();

        // 1. Soft `together` grouping: pull members of a together group next to their first member
        //    (preserving their relative barycenter order).
        for group in &self.together_groups {
            let present: Vec<String> = layer
                .iter()
                .filter(|id| group.contains(id))
                .cloned()
                .collect();
            if present.len() >= 2 {
                let present_set: HashSet<&String> = present.iter().collect();
                let anchor_pos = layer
                    .iter()
                    .position(|id| present_set.contains(id))
                    .unwrap_or(0);
                layer.retain(|id| !present_set.contains(id));
                let insert_at = anchor_pos.min(layer.len());
                for (offset, item) in present.into_iter().enumerate() {
                    layer.insert(insert_at + offset, item);
                }
            }
        }

        // 2. Strict `adjacent` chains: glue present chain members contiguously in exact written order.
        for chain in &self.adjacent_chains {
            let present: Vec<String> = chain
                .iter()
                .filter(|id| layer_set.contains(*id))
                .cloned()
                .collect();
            if present.len() >= 2 {
                let present_set: HashSet<&String> = present.iter().collect();
                // Anchor at the earliest current index of any chain member
                let anchor_pos = layer
                    .iter()
                    .position(|id| present_set.contains(id))
                    .unwrap_or(0);
                layer.retain(|id| !present_set.contains(id));
                let insert_at = anchor_pos.min(layer.len());
                for (offset, item) in present.into_iter().enumerate() {
                    layer.insert(insert_at + offset, item);
                }
            }
        }

        // 3. Pin `lateral_start_nodes` to index 0 (in declared order)
        let mut pinned_start = Vec::new();
        for id in &self.lateral_start_nodes {
            if let Some(pos) = layer.iter().position(|x| x == id) {
                pinned_start.push(layer.remove(pos));
            }
        }
        if !pinned_start.is_empty() {
            pinned_start.append(layer);
            *layer = pinned_start;
        }

        // 4. Pin `lateral_end_nodes` to the trailing edge (in declared order)
        let mut pinned_end = Vec::new();
        for id in &self.lateral_end_nodes {
            if let Some(pos) = layer.iter().position(|x| x == id) {
                pinned_end.push(layer.remove(pos));
            }
        }
        layer.extend(pinned_end);
    }
}

fn can_reach(adj: &HashMap<String, Vec<String>>, start: &str, goal: &str) -> bool {
    if start == goal {
        return true;
    }
    let mut visited = HashSet::new();
    let mut queue = VecDeque::new();
    visited.insert(start.to_string());
    queue.push_back(start.to_string());
    while let Some(curr) = queue.pop_front() {
        if let Some(neighbors) = adj.get(&curr) {
            for next in neighbors {
                if next == goal {
                    return true;
                }
                if visited.insert(next.clone()) {
                    queue.push_back(next.clone());
                }
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::builder::AstBuilder;

    fn members(names: &[&str]) -> HashSet<String> {
        names.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn test_resolve_filters_out_of_scope_targets_silently() {
        let input = r#"
a
{G
    a > b, c
    layout {
        adjacent a, b, c
        west a, b
        a before c
    }
}
"#;
        let canvas = AstBuilder::new().build(input).expect("parse");
        let grp = canvas
            .objects
            .iter()
            .find_map(|o| match o {
                crate::ast::GraphObject::Group(g) if g.name == "G" => Some(g),
                _ => None,
            })
            .expect("G");

        // Only b and c are local members of G (a belongs to root)
        let local = members(&["b", "c"]);
        let resolved = ResolvedLayoutConstraints::resolve(grp.layout.as_ref(), &local, false);

        assert_eq!(resolved.adjacent_chains, vec![vec!["b".to_string(), "c".to_string()]]);
        assert_eq!(resolved.lateral_start_nodes, vec!["b".to_string()]);
        assert!(resolved.flow_edges.is_empty());
        assert_eq!(resolved.ignored_targets, vec!["a".to_string()]);
    }

    #[test]
    fn test_resolve_compass_projection_td_vs_lr() {
        let input = r#"
layout {
    north n_node
    south s_node
    west w_node
    east e_node
}
n_node > s_node
w_node > e_node
"#;
        let canvas = AstBuilder::new().build(input).expect("parse");
        let local = members(&["n_node", "s_node", "w_node", "e_node"]);

        // Vertical (TD): North/South = flow extremes, West/East = lateral extremes
        let td = ResolvedLayoutConstraints::resolve(canvas.layout.as_ref(), &local, false);
        assert_eq!(td.first_nodes, vec!["n_node"]);
        assert_eq!(td.last_nodes, vec!["s_node"]);
        assert_eq!(td.lateral_start_nodes, vec!["w_node"]);
        assert_eq!(td.lateral_end_nodes, vec!["e_node"]);

        // Horizontal (LR): West/East = flow extremes, North/South = lateral extremes
        let lr = ResolvedLayoutConstraints::resolve(canvas.layout.as_ref(), &local, true);
        assert_eq!(lr.first_nodes, vec!["w_node"]);
        assert_eq!(lr.last_nodes, vec!["e_node"]);
        assert_eq!(lr.lateral_start_nodes, vec!["n_node"]);
        assert_eq!(lr.lateral_end_nodes, vec!["s_node"]);
    }

    #[test]
    fn test_resolve_breaks_contradictory_cycles_safely() {
        let input = r#"
layout {
    a before b
    b before c
    c before a
}
a > b > c
"#;
        let canvas = AstBuilder::new().build(input).expect("parse");
        let local = members(&["a", "b", "c"]);
        let resolved = ResolvedLayoutConstraints::resolve(canvas.layout.as_ref(), &local, false);

        assert_eq!(
            resolved.flow_edges,
            vec![
                ("a".into(), "b".into()),
                ("b".into(), "c".into()),
            ]
        );
    }

    #[test]
    fn test_apply_to_ranks_and_layer_order() {
        let input = r#"
layout {
    first entry
    last exit
    align mid_a, mid_b, mid_c
    adjacent mid_c, mid_a
    west mid_b
    east mid_a
    entry before mid_a
    mid_b before exit
}
entry > mid_a
"#;
        let canvas = AstBuilder::new().build(input).expect("parse");
        let nodes = vec![
            "entry".to_string(),
            "mid_a".to_string(),
            "mid_b".to_string(),
            "mid_c".to_string(),
            "exit".to_string(),
        ];
        let local: HashSet<String> = nodes.iter().cloned().collect();
        let resolved = ResolvedLayoutConstraints::resolve(canvas.layout.as_ref(), &local, false);

        let mut ranks: HashMap<String, usize> = HashMap::from([
            ("entry".into(), 2),
            ("mid_a".into(), 0),
            ("mid_b".into(), 1),
            ("mid_c".into(), 0),
            ("exit".into(), 0),
        ]);
        resolved.apply_to_ranks(&nodes, &mut ranks);

        assert_eq!(ranks["entry"], 0, "first node must be rank 0");
        assert_eq!(ranks["mid_a"], ranks["mid_b"], "aligned nodes must share rank");
        assert_eq!(ranks["mid_b"], ranks["mid_c"], "aligned nodes must share rank");
        assert!(ranks["entry"] < ranks["mid_a"]);
        assert!(ranks["mid_b"] < ranks["exit"]);

        let mut layer = vec!["mid_a".to_string(), "mid_b".to_string(), "mid_c".to_string()];
        resolved.apply_to_layer_order(&mut layer);
        // west pins mid_b to index 0, east pins mid_a to last index
        assert_eq!(layer.first().map(String::as_str), Some("mid_b"));
        assert_eq!(layer.last().map(String::as_str), Some("mid_a"));
    }

    #[test]
    fn test_adjacent_preserves_exact_order_and_contiguity() {
        let input = r#"
layout {
    adjacent c, a, d
}
a > b
"#;
        let canvas = AstBuilder::new().build(input).expect("parse");
        let local = members(&["a", "b", "c", "d", "e"]);
        let resolved = ResolvedLayoutConstraints::resolve(canvas.layout.as_ref(), &local, false);

        let mut layer = vec![
            "b".to_string(),
            "a".to_string(),
            "e".to_string(),
            "d".to_string(),
            "c".to_string(),
        ];
        resolved.apply_to_layer_order(&mut layer);
        assert_eq!(layer, vec!["b", "c", "a", "d", "e"]);
    }
}
