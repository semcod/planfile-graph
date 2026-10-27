"""Ultra-fast DAG operations, cycle detection, topological sort and tree roll-up with Rust acceleration."""

from __future__ import annotations

from typing import Any
from .batch import analyze_graph

try:
    from .planfile_graph_rs import (
        validate_dag as _rs_validate_dag,
        topological_sort as _rs_topological_sort,
        execution_layers as _rs_execution_layers,
        transitive_dependencies as _rs_transitive_dependencies,
        transitive_dependents as _rs_transitive_dependents,
        critical_path as _rs_critical_path,
        build_tree as _rs_build_tree,
        tree_progress as _rs_tree_progress,
        clean_ghost_dependencies as _rs_clean_ghost_dependencies,
        TicketGraph,
    )
    HAS_RUST_GRAPH = True
except ImportError:
    try:
        from planfile_graph_rs import (
            validate_dag as _rs_validate_dag,
            topological_sort as _rs_topological_sort,
            execution_layers as _rs_execution_layers,
            transitive_dependencies as _rs_transitive_dependencies,
            transitive_dependents as _rs_transitive_dependents,
            critical_path as _rs_critical_path,
            build_tree as _rs_build_tree,
            tree_progress as _rs_tree_progress,
            clean_ghost_dependencies as _rs_clean_ghost_dependencies,
            TicketGraph,
        )
        HAS_RUST_GRAPH = True
    except ImportError:
        HAS_RUST_GRAPH = False
        TicketGraph = None  # type: ignore


def validate_dag(
    edges: list[tuple[str, str]],
    all_nodes: list[str] | None = None,
    prerequisite_first: bool = True,
) -> tuple[bool, list[str]]:
    """Check if the directed edges form a valid Directed Acyclic Graph (DAG).
    Returns (is_valid, cycle_nodes).
    """
    if HAS_RUST_GRAPH:
        return _rs_validate_dag(edges, all_nodes, prerequisite_first)

    # Pure Python fallback
    nodes = set(all_nodes or [])
    for u, v in edges:
        nodes.add(u)
        nodes.add(v)

    in_degree: dict[str, int] = {n: 0 for n in nodes}
    adj: dict[str, list[str]] = {n: [] for n in nodes}

    for f, t in edges:
        u, v = (t, f) if prerequisite_first else (f, t)
        adj[u].append(v)
        in_degree[v] += 1

    queue = [n for n, d in in_degree.items() if d == 0]
    visited = 0
    while queue:
        curr = queue.pop(0)
        visited += 1
        for nxt in adj[curr]:
            in_degree[nxt] -= 1
            if in_degree[nxt] == 0:
                queue.append(nxt)

    if visited == len(nodes):
        return True, []
    cycle_nodes = [n for n, d in in_degree.items() if d > 0]
    return False, cycle_nodes


def topological_sort(
    edges: list[tuple[str, str]],
    all_nodes: list[str] | None = None,
    prerequisite_first: bool = True,
) -> list[str]:
    """Compute topological sort of the graph.
    If prerequisite_first is True (default), dependencies appear before dependents.
    Raises ValueError if cycle is detected.
    """
    if HAS_RUST_GRAPH:
        return _rs_topological_sort(edges, all_nodes, prerequisite_first)

    is_dag, cycle = validate_dag(edges, all_nodes, prerequisite_first)
    if not is_dag:
        raise ValueError(f"Dependency cycle detected among nodes: {cycle}")

    nodes = sorted(set(all_nodes or [n for e in edges for n in e]))
    in_degree = {n: 0 for n in nodes}
    adj: dict[str, list[str]] = {n: [] for n in nodes}

    for f, t in edges:
        u, v = (t, f) if prerequisite_first else (f, t)
        adj[u].append(v)
        in_degree[v] += 1

    queue = sorted([n for n, d in in_degree.items() if d == 0])
    result = []
    while queue:
        curr = queue.pop(0)
        result.append(curr)
        newly_ready = []
        for nxt in adj[curr]:
            in_degree[nxt] -= 1
            if in_degree[nxt] == 0:
                newly_ready.append(nxt)
        newly_ready.sort()
        queue.extend(newly_ready)
    return result


def execution_layers(
    edges: list[tuple[str, str]],
    all_nodes: list[str] | None = None,
    prerequisite_first: bool = True,
) -> list[list[str]]:
    """Compute parallel execution layers (waves).
    Layer 0: independent tickets with 0 blockers (can run concurrently).
    Layer 1: tickets that depend only on Layer 0.
    """
    if HAS_RUST_GRAPH:
        return _rs_execution_layers(edges, all_nodes, prerequisite_first)

    is_dag, cycle = validate_dag(edges, all_nodes, prerequisite_first)
    if not is_dag:
        raise ValueError(f"Dependency cycle detected among nodes: {cycle}")

    nodes = sorted(set(all_nodes or [n for e in edges for n in e]))
    in_degree = {n: 0 for n in nodes}
    adj: dict[str, list[str]] = {n: [] for n in nodes}

    for f, t in edges:
        u, v = (t, f) if prerequisite_first else (f, t)
        adj[u].append(v)
        in_degree[v] += 1

    current_layer = sorted([n for n, d in in_degree.items() if d == 0])
    layers = []
    while current_layer:
        layers.append(current_layer)
        next_layer = []
        for curr in current_layer:
            for nxt in adj[curr]:
                in_degree[nxt] -= 1
                if in_degree[nxt] == 0:
                    next_layer.append(nxt)
        next_layer.sort()
        current_layer = next_layer
    return layers


def transitive_dependencies(
    edges: list[tuple[str, str]],
    target: str,
    prerequisite_first: bool = True,
) -> list[str]:
    """Find all upstream tickets that target depends on."""
    if HAS_RUST_GRAPH:
        return _rs_transitive_dependencies(edges, target, prerequisite_first)

    adj: dict[str, list[str]] = {}
    for f, t in edges:
        u, v = (f, t) if prerequisite_first else (t, f)
        adj.setdefault(u, []).append(v)

    visited = set()
    stack = [target]
    while stack:
        curr = stack.pop()
        for dep in adj.get(curr, []):
            if dep not in visited:
                visited.add(dep)
                stack.append(dep)
    return sorted(visited)


def transitive_dependents(
    edges: list[tuple[str, str]],
    target: str,
    prerequisite_first: bool = True,
) -> list[str]:
    """Find all downstream tickets blocked by target."""
    if HAS_RUST_GRAPH:
        return _rs_transitive_dependents(edges, target, prerequisite_first)

    adj: dict[str, list[str]] = {}
    for f, t in edges:
        u, v = (t, f) if prerequisite_first else (f, t)
        adj.setdefault(u, []).append(v)

    visited = set()
    stack = [target]
    while stack:
        curr = stack.pop()
        for dep in adj.get(curr, []):
            if dep not in visited:
                visited.add(dep)
                stack.append(dep)
    return sorted(visited)


def build_tree(nodes: dict[str, Any], root_id: str) -> dict:
    """Build nested decomposition tree {id, name, status, children:[...]} (cycle-safe)."""
    if HAS_RUST_GRAPH:
        return _rs_build_tree(nodes, root_id)

    root = nodes.get(root_id)
    if not root:
        raise ValueError(f"ticket {root_id} not found")

    seen = set()

    def _walk(t: Any) -> dict:
        t_id = t["id"] if isinstance(t, dict) else t.id
        seen.add(t_id)
        children = []
        raw_children = t.get("children", []) if isinstance(t, dict) else (t.children or [])
        for cid in raw_children:
            if cid in seen:
                continue
            child = nodes.get(cid)
            if child:
                children.append(_walk(child))
        name = t.get("name", "") if isinstance(t, dict) else getattr(t, "name", "")
        status = t.get("status", "") if isinstance(t, dict) else getattr(t, "status", "")
        if hasattr(status, "value"):
            status = status.value
        return {"id": t_id, "name": name, "status": str(status), "children": children}

    return _walk(root)


def tree_progress(
    nodes: dict[str, Any],
    root_id: str,
    terminal_statuses: list[str] | None = None,
) -> dict:
    """Roll-up completion metrics of a decomposition."""
    if HAS_RUST_GRAPH:
        return _rs_tree_progress(nodes, root_id, terminal_statuses)

    tree = build_tree(nodes, root_id)
    terminal = set(terminal_statuses or ["done", "canceled", "completed", "resolved"])
    total = done = 0

    def _walk(node: dict) -> None:
        nonlocal total, done
        for c in node["children"]:
            total += 1
            if c["status"] in terminal:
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


def clean_ghost_dependencies(
    tickets: list[dict[str, Any]],
    existing_ids: set[str] | list[str],
) -> dict:
    """Detect and clean ghost dependencies."""
    if HAS_RUST_GRAPH:
        raw_pairs = [
            (t["id"] if isinstance(t, dict) else t.id,
             list(t.get("blocked_by") or [] if isinstance(t, dict) else (t.blocked_by or [])))
            for t in tickets
        ]
        return _rs_clean_ghost_dependencies(raw_pairs, list(existing_ids))

    existing = set(existing_ids)
    cleaned = []
    unblocked = []
    for t in tickets:
        t_id = t["id"] if isinstance(t, dict) else t.id
        deps = list(t.get("blocked_by") or [] if isinstance(t, dict) else (t.blocked_by or []))
        ghosts = [d for d in deps if d not in existing]
        if ghosts:
            kept = [d for d in deps if d not in ghosts]
            is_unblocked = not kept
            if is_unblocked:
                unblocked.append(t_id)
            cleaned.append({
                "ticket": t_id,
                "removed": ghosts,
                "remaining": kept,
                "unblocked": is_unblocked,
            })
    return {"cleaned": cleaned, "unblocked": unblocked}


__all__ = [
    "analyze_graph",
    "validate_dag",
    "topological_sort",
    "execution_layers",
    "transitive_dependencies",
    "transitive_dependents",
    "build_tree",
    "tree_progress",
    "clean_ghost_dependencies",
    "TicketGraph",
    "HAS_RUST_GRAPH",
]
