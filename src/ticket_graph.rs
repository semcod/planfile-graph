use ahash::{AHashMap, AHashSet};
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;

use crate::dag::{detect_cycles, execution_layers, topological_sort, transitive_dependencies, transitive_dependents};

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct TicketItem {
    pub id: String,
    pub status: String,
    pub blocked_by: Vec<String>,
    pub children: Vec<String>,
}

#[pyclass]
pub struct TicketGraph {
    tickets: AHashMap<String, TicketItem>,
    // adjacency for dependency edges: (dependent, dependency)
    edges: Vec<(String, String)>,
}

#[pymethods]
impl TicketGraph {
    #[new]
    pub fn new() -> Self {
        Self {
            tickets: AHashMap::new(),
            edges: Vec::new(),
        }
    }

    pub fn add_ticket(
        &mut self,
        id: String,
        status: String,
        blocked_by: Vec<String>,
        children: Vec<String>,
    ) {
        for blocker in &blocked_by {
            self.edges.push((id.clone(), blocker.clone()));
        }
        self.tickets.insert(
            id.clone(),
            TicketItem {
                id,
                status,
                blocked_by,
                children,
            },
        );
    }

    pub fn update_status(&mut self, id: &str, new_status: &str) -> bool {
        if let Some(t) = self.tickets.get_mut(id) {
            t.status = new_status.to_string();
            true
        } else {
            false
        }
    }

    pub fn get_ticket_status(&self, id: &str) -> Option<String> {
        self.tickets.get(id).map(|t| t.status.clone())
    }

    pub fn ticket_count(&self) -> usize {
        self.tickets.len()
    }

    pub fn edge_count(&self) -> usize {
        self.edges.len()
    }

    #[pyo3(signature = (open_status=None, done_statuses=None))]
    pub fn get_runnable(
        &self,
        open_status: Option<&str>,
        done_statuses: Option<Vec<String>>,
    ) -> Vec<String> {
        let open_st = open_status.unwrap_or("open");
        let default_done = vec![
            "done".to_string(),
            "canceled".to_string(),
            "completed".to_string(),
            "resolved".to_string(),
        ];
        let done_set: AHashSet<&str> = match &done_statuses {
            Some(list) => list.iter().map(|s| s.as_str()).collect(),
            None => default_done.iter().map(|s| s.as_str()).collect(),
        };

        let mut runnable = Vec::new();
        for (id, ticket) in &self.tickets {
            if ticket.status != open_st {
                continue;
            }

            // Check if all blockers are done/canceled
            let mut all_blockers_done = true;
            for blocker_id in &ticket.blocked_by {
                if let Some(blocker) = self.tickets.get(blocker_id) {
                    if !done_set.contains(blocker.status.as_str()) {
                        all_blockers_done = false;
                        break;
                    }
                }
                // If blocker is unknown / not in tickets, does it block?
                // By default, unknown blocker blocks until ghost cleaned
            }

            if all_blockers_done {
                runnable.push(id.clone());
            }
        }

        runnable.sort_unstable();
        runnable
    }

    #[pyo3(signature = (id, done_statuses=None))]
    pub fn is_blocked(&self, id: &str, done_statuses: Option<Vec<String>>) -> bool {
        let default_done = vec![
            "done".to_string(),
            "canceled".to_string(),
            "completed".to_string(),
            "resolved".to_string(),
        ];
        let done_set: AHashSet<&str> = match &done_statuses {
            Some(list) => list.iter().map(|s| s.as_str()).collect(),
            None => default_done.iter().map(|s| s.as_str()).collect(),
        };

        if let Some(ticket) = self.tickets.get(id) {
            for blocker_id in &ticket.blocked_by {
                if let Some(blocker) = self.tickets.get(blocker_id) {
                    if !done_set.contains(blocker.status.as_str()) {
                        return true;
                    }
                } else {
                    return true;
                }
            }
        }
        false
    }

    #[pyo3(signature = (id, done_statuses=None))]
    pub fn get_active_blockers(&self, id: &str, done_statuses: Option<Vec<String>>) -> Vec<String> {
        let default_done = vec![
            "done".to_string(),
            "canceled".to_string(),
            "completed".to_string(),
            "resolved".to_string(),
        ];
        let done_set: AHashSet<&str> = match &done_statuses {
            Some(list) => list.iter().map(|s| s.as_str()).collect(),
            None => default_done.iter().map(|s| s.as_str()).collect(),
        };

        let mut blockers = Vec::new();
        if let Some(ticket) = self.tickets.get(id) {
            for blocker_id in &ticket.blocked_by {
                if let Some(blocker) = self.tickets.get(blocker_id) {
                    if !done_set.contains(blocker.status.as_str()) {
                        blockers.push(blocker_id.clone());
                    }
                } else {
                    blockers.push(blocker_id.clone());
                }
            }
        }
        blockers.sort_unstable();
        blockers
    }

    pub fn validate_dag(&self) -> (bool, Vec<String>) {
        let nodes: Vec<String> = self.tickets.keys().cloned().collect();
        detect_cycles(&nodes, &self.edges, true)
    }

    pub fn topological_sort(&self) -> PyResult<Vec<String>> {
        let nodes: Vec<String> = self.tickets.keys().cloned().collect();
        topological_sort(&nodes, &self.edges, true).map_err(|cycle| {
            PyValueError::new_err(format!(
                "Dependency cycle detected among tickets: {:?}",
                cycle
            ))
        })
    }

    pub fn execution_layers(&self) -> PyResult<Vec<Vec<String>>> {
        let nodes: Vec<String> = self.tickets.keys().cloned().collect();
        execution_layers(&nodes, &self.edges, true).map_err(|cycle| {
            PyValueError::new_err(format!(
                "Dependency cycle detected among tickets: {:?}",
                cycle
            ))
        })
    }

    pub fn transitive_dependencies(&self, id: &str) -> Vec<String> {
        transitive_dependencies(&self.edges, id, true)
    }

    pub fn transitive_dependents(&self, id: &str) -> Vec<String> {
        transitive_dependents(&self.edges, id, true)
    }
}
