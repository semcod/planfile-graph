use std::collections::{HashMap, VecDeque};
use ahash::{AHashMap, AHashSet};

/// Detects if there is a cycle in the given directed edges.
/// Returns (is_dag, cycle_nodes).
pub fn detect_cycles(
    all_nodes: &[String],
    edges: &[(String, String)],
    prerequisite_first: bool,
) -> (bool, Vec<String>) {
    let mut adj: AHashMap<&str, Vec<&str>> = AHashMap::with_capacity(all_nodes.len());
    let mut in_degree: AHashMap<&str, usize> = AHashMap::with_capacity(all_nodes.len());

    for node in all_nodes {
        adj.entry(node.as_str()).or_default();
        in_degree.entry(node.as_str()).or_insert(0);
    }

    for (from, to) in edges {
        let (u, v) = if prerequisite_first {
            (to.as_str(), from.as_str())
        } else {
            (from.as_str(), to.as_str())
        };
        adj.entry(u).or_default().push(v);
        *in_degree.entry(v).or_insert(0) += 1;
        in_degree.entry(u).or_insert(0);
    }

    let mut queue = VecDeque::new();
    for (&node, &deg) in &in_degree {
        if deg == 0 {
            queue.push_back(node);
        }
    }

    let mut visited_count = 0;
    while let Some(node) = queue.pop_front() {
        visited_count += 1;
        if let Some(neighbors) = adj.get(node) {
            for &next in neighbors {
                if let Some(deg) = in_degree.get_mut(next) {
                    *deg -= 1;
                    if *deg == 0 {
                        queue.push_back(next);
                    }
                }
            }
        }
    }

    if visited_count == in_degree.len() {
        (true, Vec::new())
    } else {
        let cycle_nodes: Vec<String> = in_degree
            .into_iter()
            .filter(|(_, deg)| *deg > 0)
            .map(|(node, _)| node.to_string())
            .collect();
        (false, cycle_nodes)
    }
}

/// Computes topological sort of the graph.
/// Returns sorted node IDs, or Err with the cycle nodes if a cycle exists.
pub fn topological_sort(
    all_nodes: &[String],
    edges: &[(String, String)],
    prerequisite_first: bool,
) -> Result<Vec<String>, Vec<String>> {
    let mut adj: AHashMap<&str, Vec<&str>> = AHashMap::with_capacity(all_nodes.len());
    let mut in_degree: AHashMap<&str, usize> = AHashMap::with_capacity(all_nodes.len());

    for node in all_nodes {
        adj.entry(node.as_str()).or_default();
        in_degree.entry(node.as_str()).or_insert(0);
    }

    for (from, to) in edges {
        let (u, v) = if prerequisite_first {
            (to.as_str(), from.as_str())
        } else {
            (from.as_str(), to.as_str())
        };
        adj.entry(u).or_default().push(v);
        *in_degree.entry(v).or_insert(0) += 1;
        in_degree.entry(u).or_insert(0);
    }

    let mut queue = VecDeque::new();
    let mut zero_deg: Vec<&str> = in_degree
        .iter()
        .filter(|(_, &deg)| deg == 0)
        .map(|(&node, _)| node)
        .collect();
    zero_deg.sort_unstable();
    for node in zero_deg {
        queue.push_back(node);
    }

    let mut sorted = Vec::with_capacity(in_degree.len());
    while let Some(node) = queue.pop_front() {
        sorted.push(node.to_string());
        if let Some(neighbors) = adj.get(node) {
            let mut newly_ready = Vec::new();
            for &next in neighbors {
                if let Some(deg) = in_degree.get_mut(next) {
                    *deg -= 1;
                    if *deg == 0 {
                        newly_ready.push(next);
                    }
                }
            }
            newly_ready.sort_unstable();
            for ready in newly_ready {
                queue.push_back(ready);
            }
        }
    }

    if sorted.len() == in_degree.len() {
        Ok(sorted)
    } else {
        let cycle_nodes: Vec<String> = in_degree
            .into_iter()
            .filter(|(_, deg)| *deg > 0)
            .map(|(node, _)| node.to_string())
            .collect();
        Err(cycle_nodes)
    }
}

/// Computes execution layers (parallel waves of execution).
pub fn execution_layers(
    all_nodes: &[String],
    edges: &[(String, String)],
    prerequisite_first: bool,
) -> Result<Vec<Vec<String>>, Vec<String>> {
    let mut adj: AHashMap<&str, Vec<&str>> = AHashMap::with_capacity(all_nodes.len());
    let mut in_degree: AHashMap<&str, usize> = AHashMap::with_capacity(all_nodes.len());

    for node in all_nodes {
        adj.entry(node.as_str()).or_default();
        in_degree.entry(node.as_str()).or_insert(0);
    }

    for (from, to) in edges {
        let (u, v) = if prerequisite_first {
            (to.as_str(), from.as_str())
        } else {
            (from.as_str(), to.as_str())
        };
        adj.entry(u).or_default().push(v);
        *in_degree.entry(v).or_insert(0) += 1;
        in_degree.entry(u).or_insert(0);
    }

    let mut current_layer: Vec<&str> = in_degree
        .iter()
        .filter(|(_, &deg)| deg == 0)
        .map(|(&node, _)| node)
        .collect();
    current_layer.sort_unstable();

    let mut layers = Vec::new();
    let mut total_processed = 0;

    while !current_layer.is_empty() {
        total_processed += current_layer.len();
        let mut next_layer = Vec::new();

        for &node in &current_layer {
            if let Some(neighbors) = adj.get(node) {
                for &next in neighbors {
                    if let Some(deg) = in_degree.get_mut(next) {
                        *deg -= 1;
                        if *deg == 0 {
                            next_layer.push(next);
                        }
                    }
                }
            }
        }

        layers.push(current_layer.into_iter().map(String::from).collect());
        next_layer.sort_unstable();
        current_layer = next_layer;
    }

    if total_processed == in_degree.len() {
        Ok(layers)
    } else {
        let cycle_nodes: Vec<String> = in_degree
            .into_iter()
            .filter(|(_, deg)| *deg > 0)
            .map(|(node, _)| node.to_string())
            .collect();
        Err(cycle_nodes)
    }
}

/// Find all transitive dependencies for a given node (upstream prerequisites).
pub fn transitive_dependencies(
    edges: &[(String, String)],
    target: &str,
    prerequisite_first: bool,
) -> Vec<String> {
    let mut adj: AHashMap<&str, Vec<&str>> = AHashMap::new();
    for (from, to) in edges {
        if prerequisite_first {
            adj.entry(from.as_str()).or_default().push(to.as_str());
        } else {
            adj.entry(to.as_str()).or_default().push(from.as_str());
        }
    }

    let mut visited = AHashSet::new();
    let mut stack = vec![target];

    while let Some(current) = stack.pop() {
        if let Some(deps) = adj.get(current) {
            for &dep in deps {
                if visited.insert(dep) {
                    stack.push(dep);
                }
            }
        }
    }

    let mut result: Vec<String> = visited.into_iter().map(String::from).collect();
    result.sort_unstable();
    result
}

/// Find all transitive dependents for a given node (downstream affected nodes).
pub fn transitive_dependents(
    edges: &[(String, String)],
    target: &str,
    prerequisite_first: bool,
) -> Vec<String> {
    let mut adj: AHashMap<&str, Vec<&str>> = AHashMap::new();
    for (from, to) in edges {
        if prerequisite_first {
            adj.entry(to.as_str()).or_default().push(from.as_str());
        } else {
            adj.entry(from.as_str()).or_default().push(to.as_str());
        }
    }

    let mut visited = AHashSet::new();
    let mut stack = vec![target];

    while let Some(current) = stack.pop() {
        if let Some(dependents) = adj.get(current) {
            for &dep in dependents {
                if visited.insert(dep) {
                    stack.push(dep);
                }
            }
        }
    }

    let mut result: Vec<String> = visited.into_iter().map(String::from).collect();
    result.sort_unstable();
    result
}

/// Calculates the critical path through the DAG using task durations.
pub fn critical_path(
    all_nodes: &[String],
    edges: &[(String, String)],
    durations: &HashMap<String, f64>,
    prerequisite_first: bool,
) -> Result<(f64, Vec<String>), Vec<String>> {
    let sorted = topological_sort(all_nodes, edges, prerequisite_first)?;

    let mut adj: AHashMap<&str, Vec<&str>> = AHashMap::new();
    for (from, to) in edges {
        let (u, v) = if prerequisite_first {
            (to.as_str(), from.as_str())
        } else {
            (from.as_str(), to.as_str())
        };
        adj.entry(u).or_default().push(v);
    }

    let mut dist: AHashMap<&str, f64> = AHashMap::new();
    let mut prev: AHashMap<&str, &str> = AHashMap::new();

    for node in all_nodes {
        let d = durations.get(node).copied().unwrap_or(1.0);
        dist.insert(node.as_str(), d);
    }

    for u_str in &sorted {
        let u = u_str.as_str();
        let u_dist = dist[u];

        if let Some(neighbors) = adj.get(u) {
            for &v in neighbors {
                let v_dur = durations.get(v).copied().unwrap_or(1.0);
                let candidate = u_dist + v_dur;
                if candidate > dist[v] {
                    dist.insert(v, candidate);
                    prev.insert(v, u);
                }
            }
        }
    }

    let mut max_node = "";
    let mut max_dist = 0.0;
    for (&node, &d) in &dist {
        if d >= max_dist {
            max_dist = d;
            max_node = node;
        }
    }

    if max_node.is_empty() {
        return Ok((0.0, Vec::new()));
    }

    let mut path = Vec::new();
    let mut curr = Some(max_node);
    while let Some(node) = curr {
        path.push(node.to_string());
        curr = prev.get(node).copied();
    }
    path.reverse();

    Ok((max_dist, path))
}
