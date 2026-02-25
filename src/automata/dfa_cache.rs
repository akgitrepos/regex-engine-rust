use std::collections::{HashMap, VecDeque};

use super::StateId;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CacheMetrics {
    pub hits: u64,
    pub misses: u64,
    pub inserts: u64,
    pub evictions: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CacheKey {
    pub states: Vec<StateId>,
    pub ch: char,
}

#[derive(Debug, Clone)]
pub struct DfaCache {
    max_entries: usize,
    map: HashMap<CacheKey, Vec<StateId>>,
    order: VecDeque<CacheKey>,
    metrics: CacheMetrics,
}

impl DfaCache {
    pub fn new(max_entries: usize) -> Self {
        Self {
            max_entries: max_entries.max(1),
            map: HashMap::new(),
            order: VecDeque::new(),
            metrics: CacheMetrics::default(),
        }
    }

    pub fn get(&mut self, key: &CacheKey) -> Option<Vec<StateId>> {
        if let Some(value) = self.map.get(key) {
            self.metrics.hits += 1;
            return Some(value.clone());
        }
        self.metrics.misses += 1;
        None
    }

    pub fn insert(&mut self, key: CacheKey, value: Vec<StateId>) {
        if self.map.contains_key(&key) {
            self.map.insert(key, value);
            return;
        }

        if self.map.len() >= self.max_entries {
            while let Some(oldest) = self.order.pop_front() {
                if self.map.remove(&oldest).is_some() {
                    self.metrics.evictions += 1;
                    break;
                }
            }
        }

        self.order.push_back(key.clone());
        self.map.insert(key, value);
        self.metrics.inserts += 1;
    }

    pub fn metrics(&self) -> CacheMetrics {
        self.metrics
    }

    pub fn clear(&mut self) {
        self.map.clear();
        self.order.clear();
        self.metrics = CacheMetrics::default();
    }
}
