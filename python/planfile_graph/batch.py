"""One graph analysis per snapshot, with native or bounded Python computation."""
try:
    from .planfile_graph_rs import analyze_graph as _native
except ImportError:
    try:
        from planfile_graph_rs import analyze_graph as _native
    except ImportError:
        _native = None


def analyze_graph(edges, all_nodes=None, prerequisite_first=True, max_reachability_bytes=67_108_864):
    """Return exact parallel layers and distinct downstream counts in one call.

    Edges are (dependent, prerequisite) by default. An explicit all_nodes list
    is a complete snapshot: missing endpoints and duplicate IDs are errors.
    max_reachability_bytes bounds the closure matrix, not graph input/output.
    A zero budget uses shared-adjacency traversal with O(V+E) scratch space.
    """
    if type(max_reachability_bytes) is not int or max_reachability_bytes < 0:
        raise ValueError("max_reachability_bytes must be a nonnegative integer")
    if _native is not None:
        layers, counts, strategy = _native(edges, all_nodes, prerequisite_first, max_reachability_bytes)
        return {"layers": layers, "downstream_dependents": counts,
                "backend": "rust-batch", "memory_strategy": strategy}
    edges = list(edges)
    names = list(all_nodes) if all_nodes is not None else list({n for edge in edges for n in edge})
    if len(set(names)) != len(names):
        raise ValueError("duplicate node in snapshot")
    names.sort()
    positions = {name: i for i, name in enumerate(names)}
    n = len(names)
    successors = [set() for _ in names]
    for a, b in edges:
        parent, child = (b, a) if prerequisite_first else (a, b)
        if parent not in positions or child not in positions:
            raise ValueError("edge endpoint outside snapshot")
        successors[positions[parent]].add(positions[child])
    indegree = [0] * n
    for children in successors:
        for child in children:
            indegree[child] += 1
    wave = [i for i in range(n) if not indegree[i]]
    layers, order = [], []
    while wave:
        wave.sort()
        layers.append([names[i] for i in wave])
        following = []
        for vertex in wave:
            order.append(vertex)
            for child in successors[vertex]:
                indegree[child] -= 1
                if not indegree[child]:
                    following.append(child)
        wave = following
    if len(order) != n:
        raise ValueError("Dependency cycle detected in snapshot")
    # CPython integers have object/limb overhead beyond the raw n*n bit count.
    # Use a conservative worst-case allocation estimate, including temporary ORs.
    bytes_per_mask = 32 + 4 * ((n + 29) // 30)
    bitset = max_reachability_bytes > 0 and (n + 3) * bytes_per_mask + n * 8 <= max_reachability_bytes
    if bitset:
        reach = [0] * n
        for vertex in reversed(order):
            mask = 0
            for child in successors[vertex]:
                mask |= (1 << child) | reach[child]
            reach[vertex] = mask
        counts = [mask.bit_count() for mask in reach]
    else:
        marks = [0] * n
        counts = []
        for vertex in range(n):
            pending, count = [vertex], 0
            while pending:
                for child in successors[pending.pop()]:
                    if marks[child] != vertex + 1:
                        marks[child] = vertex + 1
                        count += 1
                        pending.append(child)
            counts.append(count)
    return {"layers": layers, "downstream_dependents": dict(zip(names, counts)),
            "backend": "python-batch", "memory_strategy": "bitset" if bitset else "traversal"}
