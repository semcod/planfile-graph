# planfile-graph

Ultra-fast Directed Acyclic Graph (DAG) operations, cycle detection, topological sorting, and decomposition tree roll-up with Rust acceleration for `planfile`.

## Features
- **Zero-copy Cycle Detection**: Rapid detection of dependency cycles across thousands of tickets.
- **Topological Sorting**: Order tickets by prerequisite dependencies.
- **Execution Layers (Waves)**: Identify independent batches of tickets runnable in parallel.
- **Transitive Impact Analysis**: Trace all upstream blockers or downstream affected tickets.
- **Tree Decompositions**: Instant hierarchical tree building (`build_tree`) and progress roll-up (`tree_progress`) with cycle protection.
- **Stateful `TicketGraph`**: In-memory ticket tracker with instant `get_runnable()` queries.
- **PyO3 `abi3` Native Wheel**: High speed with Python 3.10–3.13 compatibility.

## Installation
```bash
pip install planfile-graph
```

## Usage
```python
from planfile_graph import validate_dag, topological_sort, execution_layers, TicketGraph

edges = [("T1", "T2"), ("T2", "T3")]  # T1 blocked by T2, T2 blocked by T3
is_dag, cycles = validate_dag(edges)
assert is_dag is True

order = topological_sort(edges)
# ['T3', 'T2', 'T1']

layers = execution_layers(edges)
# [['T3'], ['T2'], ['T1']]
```

## Documentation

- [Documentation Index](docs/README.md)
- [Error Catalog](errors/README.md)
