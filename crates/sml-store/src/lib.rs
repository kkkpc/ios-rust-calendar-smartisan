#![deny(unsafe_op_in_unsafe_fn)]

use std::ops::Range;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Instance {
    pub start_ms: i64,
    pub end_ms: i64,
    pub event_id: u64,
}

pub trait InstanceStore {
    /// Returns instances overlapping a half-open range in milliseconds.
    fn query_instances(&self, range: Range<i64>) -> Vec<Instance>;
}

#[derive(Debug, Default)]
pub struct MemoryStore {
    instances: Vec<Instance>,
}

impl MemoryStore {
    pub fn new(instances: Vec<Instance>) -> Self {
        Self { instances }
    }

    pub fn insert(&mut self, instance: Instance) {
        self.instances.push(instance);
    }
}

impl InstanceStore for MemoryStore {
    fn query_instances(&self, range: Range<i64>) -> Vec<Instance> {
        if range.is_empty() {
            return Vec::new();
        }
        self.instances
            .iter()
            .filter(|instance| {
                instance.start_ms < instance.end_ms
                    && instance.start_ms < range.end
                    && range.start < instance.end_ms
            })
            .cloned()
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_overlaps_and_excludes_touching_boundaries() {
        let earlier = Instance { start_ms: 0, end_ms: 10, event_id: 1 };
        let middle = Instance { start_ms: 10, end_ms: 20, event_id: 2 };
        let later = Instance { start_ms: 20, end_ms: 30, event_id: 3 };
        let mut store = MemoryStore::new(vec![earlier, middle.clone()]);
        store.insert(later);
        assert_eq!(store.query_instances(10..20), vec![middle]);
    }

    #[test]
    fn empty_range_and_empty_store_have_no_matches() {
        assert!(MemoryStore::default().query_instances(0..10).is_empty());
        let store = MemoryStore::new(vec![Instance { start_ms: 0, end_ms: 10, event_id: 1 }]);
        assert!(store.query_instances(5..5).is_empty());
    }
}
