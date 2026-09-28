use ahash::AHashSet;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyList};
use serde::{Deserialize, Serialize};

#[inline]
fn extract_status(item: &Bound<'_, PyAny>) -> String {
    if let Ok(s) = item.get_item("status") {
        if let Ok(st) = s.extract::<String>() {
            st
        } else if let Ok(val) = s.getattr("value") {
            val.extract().unwrap_or_default()
        } else {
            s.to_string()
        }
    } else if let Ok(s) = item.getattr("status") {
        if let Ok(st) = s.extract::<String>() {
            st
        } else if let Ok(val) = s.getattr("value") {
            val.extract().unwrap_or_default()
        } else {
            s.to_string()
        }
    } else {
        String::new()
    }
}

#[inline]
fn extract_name(item: &Bound<'_, PyAny>) -> String {
    if let Ok(n) = item.get_item("name") {
        n.extract().unwrap_or_default()
    } else if let Ok(n) = item.getattr("name") {
        n.extract().unwrap_or_default()
    } else {
        String::new()
    }
}

#[inline]
fn extract_children(item: &Bound<'_, PyAny>) -> Vec<String> {
    if let Ok(c) = item.get_item("children") {
        c.extract().unwrap_or_default()
    } else if let Ok(c) = item.getattr("children") {
        c.extract().unwrap_or_default()
    } else {
        Vec::new()
    }
}

pub fn build_tree_ondemand<'py>(
    py: Python<'py>,
    nodes: &Bound<'py, PyDict>,
    root_id: &str,
    seen: &mut AHashSet<String>,
) -> PyResult<Option<Bound<'py, PyDict>>> {
    if !seen.insert(root_id.to_string()) {
        return Ok(None);
    }

    let node_item = match nodes.get_item(root_id)? {
        Some(item) => item,
        None => return Ok(None),
    };

    let name = extract_name(&node_item);
    let status = extract_status(&node_item);
    let child_ids = extract_children(&node_item);

    let children_list = PyList::empty_bound(py);
    for cid in &child_ids {
        if seen.contains(cid) {
            continue;
        }
        if let Some(child_dict) = build_tree_ondemand(py, nodes, cid, seen)? {
            children_list.append(child_dict)?;
        }
    }

    let res = PyDict::new_bound(py);
    res.set_item("id", root_id)?;
    res.set_item("name", name)?;
    res.set_item("status", status)?;
    res.set_item("children", children_list)?;

    Ok(Some(res))
}

pub fn tree_progress_ondemand<'py>(
    py: Python<'py>,
    nodes: &Bound<'py, PyDict>,
    root_id: &str,
    term_set: &AHashSet<&str>,
    seen: &mut AHashSet<String>,
    total: &mut usize,
    done: &mut usize,
) -> PyResult<Option<Bound<'py, PyDict>>> {
    if !seen.insert(root_id.to_string()) {
        return Ok(None);
    }

    let node_item = match nodes.get_item(root_id)? {
        Some(item) => item,
        None => return Ok(None),
    };

    let name = extract_name(&node_item);
    let status = extract_status(&node_item);
    let child_ids = extract_children(&node_item);

    let children_list = PyList::empty_bound(py);
    for cid in &child_ids {
        if seen.contains(cid) {
            continue;
        }
        *total += 1;
        if let Some(child_item) = nodes.get_item(cid)? {
            let child_st = extract_status(&child_item);
            if term_set.contains(child_st.as_str()) {
                *done += 1;
            }
        }
        if let Some(child_dict) =
            tree_progress_ondemand(py, nodes, cid, term_set, seen, total, done)?
        {
            children_list.append(child_dict)?;
        }
    }

    let res = PyDict::new_bound(py);
    res.set_item("id", root_id)?;
    res.set_item("name", name)?;
    res.set_item("status", status)?;
    res.set_item("children", children_list)?;

    Ok(Some(res))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CleanGhostResult {
    pub ticket: String,
    pub removed: Vec<String>,
    pub remaining: Vec<String>,
    pub unblocked: bool,
}

pub fn clean_ghost_deps(
    tickets: &[(String, Vec<String>)],
    existing_ids: &AHashSet<String>,
) -> (Vec<CleanGhostResult>, Vec<String>) {
    let mut cleaned = Vec::new();
    let mut unblocked = Vec::new();

    for (tid, deps) in tickets {
        let mut ghosts = Vec::new();
        let mut kept = Vec::new();

        for dep in deps {
            if existing_ids.contains(dep) {
                kept.push(dep.clone());
            } else {
                ghosts.push(dep.clone());
            }
        }

        if !ghosts.is_empty() {
            let is_unblocked = kept.is_empty();
            if is_unblocked {
                unblocked.push(tid.clone());
            }
            cleaned.push(CleanGhostResult {
                ticket: tid.clone(),
                removed: ghosts,
                remaining: kept,
                unblocked: is_unblocked,
            });
        }
    }

    (cleaned, unblocked)
}
