//! Analyze a single owned snapshot; never allocate an unbounded closure matrix.
use std::collections::{BTreeSet, HashMap};

pub struct Analysis {
    pub layers: Vec<Vec<String>>,
    pub counts: HashMap<String, usize>,
    pub strategy: &'static str,
}

pub fn analyze(
    edges: Vec<(String, String)>,
    all_nodes: Option<Vec<String>>,
    prerequisite_first: bool,
    budget: usize,
) -> Result<Analysis, String> {
    let explicit = all_nodes.is_some();
    let mut names = BTreeSet::new();
    for name in all_nodes.unwrap_or_default() {
        if !names.insert(name) {
            return Err("duplicate node in snapshot".into());
        }
    }
    if !explicit {
        for (a, b) in &edges {
            names.insert(a.clone());
            names.insert(b.clone());
        }
    }
    let names: Vec<_> = names.into_iter().collect();
    let n = names.len();
    let positions: HashMap<_, _> = names.iter().enumerate().map(|(i, s)| (s.as_str(), i)).collect();
    let mut successors = vec![Vec::new(); n];
    for (a, b) in &edges {
        let (parent, child) = if prerequisite_first { (b, a) } else { (a, b) };
        let parent = *positions.get(parent.as_str()).ok_or("edge endpoint outside snapshot")?;
        let child = *positions.get(child.as_str()).ok_or("edge endpoint outside snapshot")?;
        successors[parent].push(child);
    }
    let mut indegree = vec![0usize; n];
    for children in &mut successors {
        children.sort_unstable();
        children.dedup();
        for &child in children.iter() { indegree[child] += 1; }
    }
    let mut wave: Vec<_> = (0..n).filter(|&v| indegree[v] == 0).collect();
    let mut order = Vec::with_capacity(n);
    let mut layers = Vec::new();
    while !wave.is_empty() {
        wave.sort_unstable();
        layers.push(wave.iter().map(|&v| names[v].clone()).collect());
        let mut next = Vec::new();
        for v in wave {
            order.push(v);
            for &child in &successors[v] {
                indegree[child] -= 1;
                if indegree[child] == 0 { next.push(child); }
            }
        }
        wave = next;
    }
    if order.len() != n { return Err("Dependency cycle detected in snapshot".into()); }

    // A zero budget explicitly selects O(V+E) scratch space. Allocation failure
    // also uses traversal, preserving exact counts without changing authority.
    let words = n / 64 + usize::from(n % 64 != 0);
    let cells = n.checked_mul(words);
    let bytes = cells.and_then(|c| c.checked_mul(std::mem::size_of::<u64>()));
    let mut reach = Vec::<u64>::new();
    let bitset = budget > 0 && bytes.is_some_and(|b| b <= budget)
        && reach.try_reserve_exact(cells.unwrap_or(0)).is_ok();
    let counts: Vec<usize> = if bitset {
        reach.resize(cells.unwrap_or(0), 0);
        for &v in order.iter().rev() {
            for &child in &successors[v] {
                reach[v * words + child / 64] |= 1u64 << (child % 64);
                for word in 0..words {
                    let inherited = reach[child * words + word];
                    reach[v * words + word] |= inherited;
                }
            }
        }
        (0..n).map(|v| reach[v * words..(v + 1) * words].iter()
            .map(|word| word.count_ones() as usize).sum()).collect()
    } else {
        let mut marks = vec![0usize; n];
        let mut stack = Vec::new();
        (0..n).map(|v| {
            stack.clear();
            stack.push(v);
            let generation = v + 1;
            let mut count = 0;
            while let Some(current) = stack.pop() {
                for &child in &successors[current] {
                    if marks[child] != generation {
                        marks[child] = generation;
                        count += 1;
                        stack.push(child);
                    }
                }
            }
            count
        }).collect()
    };
    Ok(Analysis {
        layers, counts: names.into_iter().zip(counts).collect(),
        strategy: if bitset { "bitset" } else { "traversal" },
    })
}

#[cfg(test)]
mod tests {
    use super::analyze;
    #[test]
    fn bounded_strategies_agree_on_diamond() {
        let edges = vec![("b".into(), "a".into()), ("c".into(), "a".into()),
                         ("d".into(), "b".into()), ("d".into(), "c".into())];
        let fast = analyze(edges.clone(), None, true, 1024).unwrap();
        let bounded = analyze(edges, None, true, 0).unwrap();
        assert_eq!(fast.counts["a"], 3);
        assert_eq!(fast.counts, bounded.counts);
        assert_eq!(fast.layers, bounded.layers);
        assert_eq!(fast.strategy, "bitset");
        assert_eq!(bounded.strategy, "traversal");
    }
    #[test]
    fn validates_snapshot_and_cycles() {
        assert!(analyze(vec![("a".into(), "a".into())], None, true, 0).is_err());
        assert!(analyze(vec![("b".into(), "a".into())], Some(vec!["a".into()]), true, 0).is_err());
        assert!(analyze(vec![], Some(vec!["a".into(), "a".into()]), true, 0).is_err());
        assert!(analyze(vec![], None, true, 0).unwrap().counts.is_empty());
    }
}
