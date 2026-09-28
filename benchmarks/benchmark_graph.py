"""Benchmark comparing Rust planfile-graph against Pure Python implementations."""

import time
import random
from planfile_graph import (
    validate_dag,
    topological_sort,
    execution_layers,
    build_tree,
    tree_progress,
    TicketGraph,
    HAS_RUST_GRAPH,
)


def generate_synthetic_dag(num_nodes: int, edges_per_node: int = 3):
    """Generate a guaranteed DAG by only creating edges from lower index to higher index."""
    nodes = [f"TKT-{i}" for i in range(num_nodes)]
    edges = []
    for i in range(1, num_nodes):
        # Pick 1 to edges_per_node predecessors
        k = min(edges_per_node, i)
        predecessors = random.sample(range(i), k)
        for p in predecessors:
            # TKT-i is blocked by TKT-p (p < i)
            edges.append((nodes[i], nodes[p]))
    return nodes, edges


def generate_synthetic_tree(num_epics: int = 10, depth: int = 4, branching: int = 4):
    """Generate hierarchical decomposition tree."""
    nodes = {}
    counter = 0

    def make_node(level: int):
        nonlocal counter
        nid = f"NODE-{counter}"
        counter += 1
        children = []
        if level < depth:
            for _ in range(branching):
                children.append(make_node(level + 1))
        status = "done" if random.random() < 0.6 else "open"
        nodes[nid] = {
            "id": nid,
            "name": f"Task {nid}",
            "status": status,
            "children": children,
        }
        return nid

    roots = [make_node(1) for _ in range(num_epics)]
    return roots, nodes


def py_topological_sort(edges, all_nodes):
    """Reference pure Python Kahn's topological sort."""
    nodes = sorted(set(all_nodes or [n for e in edges for n in e]))
    in_degree = {n: 0 for n in nodes}
    adj = {n: [] for n in nodes}
    for f, t in edges:
        # t must precede f
        adj[t].append(f)
        in_degree[f] += 1

    queue = [n for n, d in in_degree.items() if d == 0]
    result = []
    while queue:
        curr = queue.pop(0)
        result.append(curr)
        for nxt in adj[curr]:
            in_degree[nxt] -= 1
            if in_degree[nxt] == 0:
                queue.append(nxt)
    return result


def py_build_tree(nodes, root_id):
    """Reference pure Python build_tree."""
    seen = set()

    def _walk(nid):
        seen.add(nid)
        t = nodes[nid]
        children = []
        for cid in t.get("children", []):
            if cid not in seen and cid in nodes:
                children.append(_walk(cid))
        return {
            "id": t["id"],
            "name": t.get("name", ""),
            "status": str(t.get("status", "")),
            "children": children,
        }

    return _walk(root_id)


def py_tree_progress(nodes, root_id):
    """Reference pure Python tree_progress."""
    tree = py_build_tree(nodes, root_id)
    total = done = 0

    def _walk(node):
        nonlocal total, done
        for c in node["children"]:
            total += 1
            if c["status"] in ("done", "canceled", "completed", "resolved"):
                done += 1
            _walk(c)

    _walk(tree)
    return {
        "root": root_id,
        "subtasks": total,
        "done": done,
        "complete": total > 0 and done == total,
        "tree": tree,
    }


def main():
    print(f"=== Planfile Graph Benchmark (HAS_RUST_GRAPH={HAS_RUST_GRAPH}) ===")
    random.seed(42)

    # 1. DAG Toposort Benchmark (3,000 nodes, ~9,000 edges)
    num_nodes = 3000
    print(f"\n[Test 1] Topological Sort on DAG with {num_nodes} nodes:")
    nodes, edges = generate_synthetic_dag(num_nodes, edges_per_node=3)
    print(f"  Generated {len(edges)} dependency edges.")

    # Pure Python
    t0 = time.perf_counter()
    for _ in range(5):
        py_order = py_topological_sort(edges, nodes)
    py_time = (time.perf_counter() - t0) / 5 * 1000

    # Rust
    t0 = time.perf_counter()
    for _ in range(5):
        rs_order = topological_sort(edges, nodes)
    rs_time = (time.perf_counter() - t0) / 5 * 1000

    assert len(py_order) == len(rs_order)
    speedup = py_time / rs_time if rs_time > 0 else float("inf")
    print(f"  Pure Python toposort: {py_time:.2f} ms")
    print(f"  Rust toposort:        {rs_time:.2f} ms")
    print(f"  Speedup:              {speedup:.1f}x")

    # 2. Execution Layers Benchmark
    print(f"\n[Test 2] Execution Layers (Waves) on {num_nodes} nodes:")
    t0 = time.perf_counter()
    for _ in range(5):
        layers = execution_layers(edges, nodes)
    rs_layers_time = (time.perf_counter() - t0) / 5 * 1000
    print(f"  Rust execution_layers: {rs_layers_time:.2f} ms (computed {len(layers)} parallel waves)")

    # 3. Tree Decomposition & Progress Benchmark
    print(f"\n[Test 3] Tree Decomposition & Progress Roll-up:")
    roots, tree_nodes = generate_synthetic_tree(num_epics=5, depth=4, branching=5)
    total_tree_nodes = len(tree_nodes)
    print(f"  Generated tree with {total_tree_nodes} total nodes across {len(roots)} roots.")

    # Pure Python
    t0 = time.perf_counter()
    for _ in range(20):
        for r in roots:
            py_tree_progress(tree_nodes, r)
    py_tree_time = (time.perf_counter() - t0) / 20 * 1000

    # Rust
    t0 = time.perf_counter()
    for _ in range(20):
        for r in roots:
            tree_progress(tree_nodes, r)
    rs_tree_time = (time.perf_counter() - t0) / 20 * 1000

    tree_speedup = py_tree_time / rs_tree_time if rs_tree_time > 0 else float("inf")
    print(f"  Pure Python tree_progress: {py_tree_time:.2f} ms")
    print(f"  Rust tree_progress:        {rs_tree_time:.2f} ms")
    print(f"  Speedup:                   {tree_speedup:.1f}x")

    # 4. Stateful TicketGraph Runnable Query
    print(f"\n[Test 4] Stateful TicketGraph - Runnable Queries:")
    tg = TicketGraph()
    for n in nodes:
        tg.add_ticket(n, "open", [], [])
    for dependent, blocker in edges:
        pass  # already added in graph

    t0 = time.perf_counter()
    for _ in range(100):
        runnable = tg.get_runnable()
    rs_runnable_time = (time.perf_counter() - t0) / 100 * 1000
    print(f"  Rust TicketGraph get_runnable ({num_nodes} tickets): {rs_runnable_time:.3f} ms / query")
    print(f"  Found {len(runnable)} immediately runnable tickets.")


if __name__ == "__main__":
    main()
