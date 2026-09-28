"""Comprehensive test suite for planfile-graph."""

import pytest
from planfile_graph import (
    validate_dag,
    topological_sort,
    execution_layers,
    transitive_dependencies,
    transitive_dependents,
    build_tree,
    tree_progress,
    clean_ghost_dependencies,
    TicketGraph,
    HAS_RUST_GRAPH,
)


def test_validate_dag_linear_and_diamond():
    # Linear: T1 depends on T2, T2 depends on T3
    edges = [("T1", "T2"), ("T2", "T3")]
    is_dag, cycles = validate_dag(edges)
    assert is_dag is True
    assert cycles == []

    # Diamond: D depends on B & C, B depends on A, C depends on A
    edges_diamond = [("D", "B"), ("D", "C"), ("B", "A"), ("C", "A")]
    is_dag, cycles = validate_dag(edges_diamond)
    assert is_dag is True
    assert cycles == []


def test_validate_dag_cycle_detection():
    # Direct cycle: A depends on B, B depends on A
    edges = [("A", "B"), ("B", "A")]
    is_dag, cycles = validate_dag(edges)
    assert is_dag is False
    assert set(cycles) == {"A", "B"}

    # Self-loop: A depends on A
    is_dag_self, cycles_self = validate_dag([("A", "A")])
    assert is_dag_self is False
    assert "A" in cycles_self


def test_topological_sort_prerequisite_order():
    # T1 blocked by T2, T2 blocked by T3 -> execution order must be [T3, T2, T1]
    edges = [("T1", "T2"), ("T2", "T3")]
    order = topological_sort(edges)
    assert order.index("T3") < order.index("T2") < order.index("T1")

    # Diamond
    edges_diamond = [("D", "B"), ("D", "C"), ("B", "A"), ("C", "A")]
    order_diamond = topological_sort(edges_diamond)
    assert order_diamond.index("A") < order_diamond.index("B")
    assert order_diamond.index("A") < order_diamond.index("C")
    assert order_diamond.index("B") < order_diamond.index("D")
    assert order_diamond.index("C") < order_diamond.index("D")

    # Cycle raises ValueError
    with pytest.raises(ValueError):
        topological_sort([("X", "Y"), ("Y", "X")])


def test_execution_layers():
    # Diamond graph:
    # A has 0 blockers -> Layer 0: [A]
    # B and C only depend on A -> Layer 1: [B, C]
    # D depends on B and C -> Layer 2: [D]
    edges = [("D", "B"), ("D", "C"), ("B", "A"), ("C", "A")]
    layers = execution_layers(edges)
    assert len(layers) == 3
    assert layers[0] == ["A"]
    assert set(layers[1]) == {"B", "C"}
    assert layers[2] == ["D"]


def test_transitive_dependencies_and_dependents():
    # Graph: D -> C -> B -> A (D depends on C, C on B, B on A)
    edges = [("D", "C"), ("C", "B"), ("B", "A")]

    # Transitive dependencies of D: C, B, A
    upstream = transitive_dependencies(edges, "D")
    assert set(upstream) == {"A", "B", "C"}

    # Transitive dependents of A: B, C, D
    downstream = transitive_dependents(edges, "A")
    assert set(downstream) == {"B", "C", "D"}


def test_build_tree_and_tree_progress():
    nodes = {
        "epic-1": {
            "id": "epic-1",
            "name": "Epic 1",
            "status": "open",
            "children": ["sub-1", "sub-2"],
        },
        "sub-1": {
            "id": "sub-1",
            "name": "Subtask 1",
            "status": "done",
            "children": ["leaf-1"],
        },
        "leaf-1": {
            "id": "leaf-1",
            "name": "Leaf 1",
            "status": "done",
            "children": [],
        },
        "sub-2": {
            "id": "sub-2",
            "name": "Subtask 2",
            "status": "open",
            "children": [],
        },
    }

    tree = build_tree(nodes, "epic-1")
    assert tree["id"] == "epic-1"
    assert len(tree["children"]) == 2
    assert tree["children"][0]["id"] == "sub-1"
    assert tree["children"][0]["children"][0]["id"] == "leaf-1"

    # Progress: total subtasks = 3 (sub-1, leaf-1, sub-2). Done = 2 (sub-1, leaf-1).
    progress = tree_progress(nodes, "epic-1")
    assert progress["root"] == "epic-1"
    assert progress["subtasks"] == 3
    assert progress["done"] == 2
    assert progress["complete"] is False

    # Mark sub-2 as done
    nodes["sub-2"]["status"] = "done"
    progress2 = tree_progress(nodes, "epic-1")
    assert progress2["subtasks"] == 3
    assert progress2["done"] == 3
    assert progress2["complete"] is True


def test_tree_cycle_resilience():
    # Node references parent creating circular tree
    nodes = {
        "A": {"id": "A", "name": "A", "status": "open", "children": ["B"]},
        "B": {"id": "B", "name": "B", "status": "open", "children": ["A"]},
    }
    # Must not infinite loop or stack overflow
    tree = build_tree(nodes, "A")
    assert tree["id"] == "A"
    assert tree["children"][0]["id"] == "B"
    assert tree["children"][0]["children"] == []


def test_clean_ghost_dependencies():
    tickets = [
        {"id": "T1", "blocked_by": ["T2", "GHOST-1"]},
        {"id": "T2", "blocked_by": []},
        {"id": "T3", "blocked_by": ["GHOST-2"]},
    ]
    existing = {"T1", "T2", "T3"}
    res = clean_ghost_dependencies(tickets, existing)

    assert len(res["cleaned"]) == 2
    # T3 had only GHOST-2, so removing it leaves remaining=[] => unblocked!
    assert "T3" in res["unblocked"]


def test_ticket_graph_stateful():
    if not HAS_RUST_GRAPH:
        pytest.skip("Rust TicketGraph not loaded")

    tg = TicketGraph()
    tg.add_ticket("T1", "open", ["T2"], [])
    tg.add_ticket("T2", "open", [], [])
    tg.add_ticket("T3", "open", ["T2", "T4"], [])
    tg.add_ticket("T4", "done", [], [])

    # Initially, runnable tickets (open with all blockers done):
    # T2 has no blockers -> runnable!
    # T1 is blocked by T2 (open) -> NOT runnable
    # T3 is blocked by T2 (open) and T4 (done) -> NOT runnable
    runnable = tg.get_runnable()
    assert runnable == ["T2"]
    assert tg.is_blocked("T1") is True
    assert tg.get_active_blockers("T1") == ["T2"]

    # Now T2 completes
    tg.update_status("T2", "done")
    runnable2 = tg.get_runnable()
    # Now T1 and T3 both have all blockers done!
    assert set(runnable2) == {"T1", "T3"}
    assert tg.is_blocked("T1") is False
    assert tg.is_blocked("T3") is False

    # Check layers
    layers = tg.execution_layers()
    assert len(layers) >= 2
