"""Batch results must match existing traversal and work without native code."""
import random

import pytest
import planfile_graph as graph
import planfile_graph.batch as batch


def oracle(edges, nodes, direction):
    return {
        "layers": graph.execution_layers(edges, nodes, direction),
        "downstream_dependents": {
            node: len(graph.transitive_dependents(edges, node, direction)) for node in nodes
        },
    }


@pytest.mark.parametrize("python_only", [False, True])
@pytest.mark.parametrize("budget", [0, 1, 1_048_576])
@pytest.mark.parametrize("direction", [False, True])
def test_seeded_dags_match_existing_contract(monkeypatch, python_only, budget, direction):
    if python_only:
        monkeypatch.setattr(batch, "_native", None)
    rng = random.Random(116)
    for size in [0, 1, 7, 65, 128]:
        nodes = [f"PLF-{i}" for i in range(size)]
        rng.shuffle(nodes)
        edges = [(nodes[i], nodes[j]) for i in range(size) for j in range(i + 1, size)
                 if rng.random() < 0.04]
        if edges:
            edges += edges[:2]  # duplicate declarations are idempotent
        expected = oracle(edges, nodes, direction)
        result = batch.analyze_graph(edges, nodes, direction, budget)
        for key in expected:
            assert result[key] == expected[key]
        if budget == 0:
            assert result["memory_strategy"] == "traversal"
        assert result["backend"] == ("python-batch" if python_only or batch._native is None else "rust-batch")


@pytest.mark.parametrize("python_only", [False, True])
@pytest.mark.parametrize("edges,nodes,error", [
    ([("a", "a")], ["a"], "cycle"),
    ([("a", "b"), ("b", "a")], ["a", "b"], "cycle"),
    ([("a", "b")], ["a"], "outside snapshot"),
    ([("a", "b")], [], "outside snapshot"),
    ([], ["a", "a"], "duplicate"),
])
def test_invalid_snapshots_fail(monkeypatch, python_only, edges, nodes, error):
    if python_only:
        monkeypatch.setattr(batch, "_native", None)
    with pytest.raises(ValueError, match=error):
        batch.analyze_graph(edges, nodes)


@pytest.mark.parametrize("budget", [-1, True, 1.5])
def test_invalid_memory_budget(budget):
    with pytest.raises(ValueError, match="nonnegative integer"):
        batch.analyze_graph([], max_reachability_bytes=budget)


def test_inferred_nodes_and_disconnected_snapshot():
    result = batch.analyze_graph([("d", "b"), ("b", "a"), ("d", "c"), ("c", "a")])
    assert result["downstream_dependents"] == {"a": 3, "b": 1, "c": 1, "d": 0}
    assert result["layers"] == [["a"], ["b", "c"], ["d"]]
    assert batch.analyze_graph([], ["z", "a"])["layers"] == [["a", "z"]]


def test_public_api_is_exported():
    assert graph.analyze_graph is batch.analyze_graph
    assert "analyze_graph" in graph.__all__
