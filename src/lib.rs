use std::collections::HashMap;
use ahash::AHashSet;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList};

mod dag;
mod batch;
mod ticket_graph;
mod tree;

use dag::{
    critical_path as rs_critical_path,
    detect_cycles as rs_detect_cycles,
    execution_layers as rs_execution_layers,
    topological_sort as rs_topological_sort,
    transitive_dependencies as rs_transitive_dependencies,
    transitive_dependents as rs_transitive_dependents,
};
use ticket_graph::TicketGraph;
use tree::{
    build_tree_ondemand, clean_ghost_deps, tree_progress_ondemand,
};

#[pyfunction]
#[pyo3(signature = (edges, all_nodes=None, prerequisite_first=true, max_reachability_bytes=67108864))]
fn analyze_graph(
    py: Python<'_>, edges: Vec<(String, String)>, all_nodes: Option<Vec<String>>,
    prerequisite_first: bool, max_reachability_bytes: usize,
) -> PyResult<(Vec<Vec<String>>, HashMap<String, usize>, String)> {
    let result = py.allow_threads(move || batch::analyze(
        edges, all_nodes, prerequisite_first, max_reachability_bytes,
    )).map_err(PyValueError::new_err)?;
    Ok((result.layers, result.counts, result.strategy.to_owned()))
}

#[pyfunction]
#[pyo3(signature = (edges, all_nodes=None, prerequisite_first=true))]
fn validate_dag(
    edges: Vec<(String, String)>,
    all_nodes: Option<Vec<String>>,
    prerequisite_first: bool,
) -> (bool, Vec<String>) {
    let nodes: Vec<String> = match all_nodes {
        Some(n) => n,
        None => {
            let mut set = AHashSet::new();
            for (u, v) in &edges {
                set.insert(u.clone());
                set.insert(v.clone());
            }
            set.into_iter().collect()
        }
    };
    rs_detect_cycles(&nodes, &edges, prerequisite_first)
}

#[pyfunction]
#[pyo3(signature = (edges, all_nodes=None, prerequisite_first=true))]
fn topological_sort(
    edges: Vec<(String, String)>,
    all_nodes: Option<Vec<String>>,
    prerequisite_first: bool,
) -> PyResult<Vec<String>> {
    let nodes: Vec<String> = match all_nodes {
        Some(n) => n,
        None => {
            let mut set = AHashSet::new();
            for (u, v) in &edges {
                set.insert(u.clone());
                set.insert(v.clone());
            }
            set.into_iter().collect()
        }
    };
    rs_topological_sort(&nodes, &edges, prerequisite_first).map_err(|cycle| {
        PyValueError::new_err(format!(
            "Dependency cycle detected among nodes: {:?}",
            cycle
        ))
    })
}

#[pyfunction]
#[pyo3(signature = (edges, all_nodes=None, prerequisite_first=true))]
fn execution_layers(
    edges: Vec<(String, String)>,
    all_nodes: Option<Vec<String>>,
    prerequisite_first: bool,
) -> PyResult<Vec<Vec<String>>> {
    let nodes: Vec<String> = match all_nodes {
        Some(n) => n,
        None => {
            let mut set = AHashSet::new();
            for (u, v) in &edges {
                set.insert(u.clone());
                set.insert(v.clone());
            }
            set.into_iter().collect()
        }
    };
    rs_execution_layers(&nodes, &edges, prerequisite_first).map_err(|cycle| {
        PyValueError::new_err(format!(
            "Dependency cycle detected among nodes: {:?}",
            cycle
        ))
    })
}

#[pyfunction]
#[pyo3(signature = (edges, target, prerequisite_first=true))]
fn transitive_dependencies(
    edges: Vec<(String, String)>,
    target: &str,
    prerequisite_first: bool,
) -> Vec<String> {
    rs_transitive_dependencies(&edges, target, prerequisite_first)
}

#[pyfunction]
#[pyo3(signature = (edges, target, prerequisite_first=true))]
fn transitive_dependents(
    edges: Vec<(String, String)>,
    target: &str,
    prerequisite_first: bool,
) -> Vec<String> {
    rs_transitive_dependents(&edges, target, prerequisite_first)
}

#[pyfunction]
#[pyo3(signature = (edges, durations, all_nodes=None, prerequisite_first=true))]
fn critical_path(
    edges: Vec<(String, String)>,
    durations: HashMap<String, f64>,
    all_nodes: Option<Vec<String>>,
    prerequisite_first: bool,
) -> PyResult<(f64, Vec<String>)> {
    let nodes: Vec<String> = match all_nodes {
        Some(n) => n,
        None => {
            let mut set = AHashSet::new();
            for (u, v) in &edges {
                set.insert(u.clone());
                set.insert(v.clone());
            }
            for k in durations.keys() {
                set.insert(k.clone());
            }
            set.into_iter().collect()
        }
    };
    rs_critical_path(&nodes, &edges, &durations, prerequisite_first).map_err(|cycle| {
        PyValueError::new_err(format!(
            "Dependency cycle detected among nodes: {:?}",
            cycle
        ))
    })
}

#[pyfunction]
fn build_tree<'py>(
    py: Python<'py>,
    nodes: &Bound<'py, PyDict>,
    root_id: &str,
) -> PyResult<PyObject> {
    let mut seen = AHashSet::new();
    if let Some(tree_dict) = build_tree_ondemand(py, nodes, root_id, &mut seen)? {
        Ok(tree_dict.into_py(py))
    } else {
        Err(PyValueError::new_err(format!(
            "Root ticket {} not found in nodes",
            root_id
        )))
    }
}

#[pyfunction]
#[pyo3(signature = (nodes, root_id, terminal_statuses=None))]
fn tree_progress<'py>(
    py: Python<'py>,
    nodes: &Bound<'py, PyDict>,
    root_id: &str,
    terminal_statuses: Option<Vec<String>>,
) -> PyResult<PyObject> {
    let mut seen = AHashSet::new();
    let default_terminal = ["done", "canceled", "completed", "resolved"];
    let term_set: AHashSet<&str> = match &terminal_statuses {
        Some(list) => list.iter().map(|s| s.as_str()).collect(),
        None => default_terminal.iter().copied().collect(),
    };

    let mut total = 0;
    let mut done = 0;

    let tree_dict = match tree_progress_ondemand(
        py,
        nodes,
        root_id,
        &term_set,
        &mut seen,
        &mut total,
        &mut done,
    )? {
        Some(t) => t,
        None => {
            return Err(PyValueError::new_err(format!(
                "Root ticket {} not found in nodes",
                root_id
            )))
        }
    };

    let py_dict = PyDict::new_bound(py);
    py_dict.set_item("root", root_id)?;
    py_dict.set_item("subtasks", total)?;
    py_dict.set_item("done", done)?;
    py_dict.set_item("complete", total > 0 && done == total)?;
    py_dict.set_item("tree", tree_dict)?;

    Ok(py_dict.into_py(py))
}

#[pyfunction]
fn clean_ghost_dependencies<'py>(
    py: Python<'py>,
    tickets: Vec<(String, Vec<String>)>,
    existing_ids: Vec<String>,
) -> PyResult<PyObject> {
    let id_set: AHashSet<String> = existing_ids.into_iter().collect();
    let (cleaned_records, unblocked_ids) = clean_ghost_deps(&tickets, &id_set);

    let result = PyDict::new_bound(py);
    let cleaned_list = PyList::empty_bound(py);

    for c in cleaned_records {
        let item = PyDict::new_bound(py);
        item.set_item("ticket", c.ticket)?;
        item.set_item("removed", c.removed)?;
        item.set_item("remaining", c.remaining)?;
        item.set_item("unblocked", c.unblocked)?;
        cleaned_list.append(item)?;
    }

    result.set_item("cleaned", cleaned_list)?;
    result.set_item("unblocked", unblocked_ids)?;

    Ok(result.into_py(py))
}

#[pymodule]
fn planfile_graph_rs(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(analyze_graph, m)?)?;
    m.add_function(wrap_pyfunction!(validate_dag, m)?)?;
    m.add_function(wrap_pyfunction!(topological_sort, m)?)?;
    m.add_function(wrap_pyfunction!(execution_layers, m)?)?;
    m.add_function(wrap_pyfunction!(transitive_dependencies, m)?)?;
    m.add_function(wrap_pyfunction!(transitive_dependents, m)?)?;
    m.add_function(wrap_pyfunction!(critical_path, m)?)?;
    m.add_function(wrap_pyfunction!(build_tree, m)?)?;
    m.add_function(wrap_pyfunction!(tree_progress, m)?)?;
    m.add_function(wrap_pyfunction!(clean_ghost_dependencies, m)?)?;
    m.add_class::<TicketGraph>()?;
    Ok(())
}
