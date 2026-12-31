# planfile-graph Documentation

This index organizes user-facing and operational documentation for `semcod/planfile-graph`.

## Overview

- [README](../README.md) — features, installation, and Python usage examples for DAG validation, topological sorting, execution layers, transitive impact analysis, tree roll-up, and `TicketGraph`.
- [Error Catalog](../errors/README.md) — documented `ValueError` conditions emitted by the Python fallback and PyO3 native extension.
- [GitHub Integration Binding](../.planfile/github.planfile.yaml) — Planfile tracker binding for `semcod/planfile-graph`.

## Scope Note

Dependency manifests (`Cargo.toml`, `Cargo.lock`, `pyproject.toml`) and vendored crates are pinned by the offline verifier in `subactor/onedev-agent` (`docker/pr/check-planfile-graph.py`).
