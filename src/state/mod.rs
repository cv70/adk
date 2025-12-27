//! 智能体状态管理模块

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use chrono::{DateTime, Utc, NaiveDateTime};

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct AgentState {
    pub memory: HashMap<String, serde_json::Value>,
    pub goals: Vec<String>,
    pub current_task: Option<String>,
    pub context: HashMap<String, String>,
    pub timestamp: NaiveDateTime,
}

impl AgentState {
    pub fn new() -> Self {
        Self {
            memory: HashMap::new(),
            goals: vec![],
            current_task: None,
            context: HashMap::new(),
            timestamp: Utc::now().naive_utc(),
        }
    }

    pub fn add_memory(&mut self, key: String, value: serde_json::Value) {
        self.memory.insert(key, value);
    }

    pub fn get_memory(&self, key: &str) -> Option<&serde_json::Value> {
        self.memory.get(key)
    }

    pub fn add_goal(&mut self, goal: String) {
        self.goals.push(goal);
    }

    pub fn set_current_task(&mut self, task: String) {
        self.current_task = Some(task);
    }

    pub fn add_context(&mut self, key: String, value: String) {
        self.context.insert(key, value);
    }
}