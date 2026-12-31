# Error Catalog

`planfile-graph` raises standard Python `ValueError` exceptions (mapped from `PyValueError` in the Rust extension) rather than custom prefixed runtime error codes.

| Condition | Where emitted | Cause | Remediation |
| --- | --- | --- | --- |
| Dependency cycle detected | `python/planfile_graph/__init__.py`, `python/planfile_graph/batch.py`, `src/lib.rs`, `src/ticket_graph.rs` | One or more dependency edges form a cycle during topological sort, layering, or batch analysis. | Inspect the cycle nodes reported in the message and remove or split the cyclic edge. |
| Ticket not found | `python/planfile_graph/__init__.py` | `root_id` passed to tree traversal/roll-up does not exist in the input ticket map. | Ensure the root ticket ID is present before querying. |
| Invalid `max_reachability_bytes` | `python/planfile_graph/batch.py` | Negative or non-integer bound supplied to batch reachability analysis. | Pass a nonnegative integer byte bound. |
| Duplicate node in snapshot | `python/planfile_graph/batch.py` | Input node snapshot lists the same node ID more than once. | Deduplicate the node list before calling batch analysis. |
| Edge endpoint outside snapshot | `python/planfile_graph/batch.py` | An edge references a node ID missing from the provided node snapshot. | Include every edge endpoint in the snapshot or filter stale edges. |
