//! ADK运行器 - 实现ADK/Eino的异步事件驱动架构

use std::sync::Arc;
use tokio::sync::mpsc;
use tokio::sync::RwLock;
use serde_json::Value;
use crate::agent::{AgentEvent, AgentRunner};
use crate::state::AgentState;
use crate::tools::ToolRegistry;

/// 检查点存储接口 - 用于中断和恢复
pub trait CheckpointStore: Send + Sync {
    async fn save(&self, agent_id: &str, state: &AgentState) -> Result<(), String>;
    async fn load(&self, agent_id: &str) -> Result<AgentState, String>;
    async fn delete(&self, agent_id: &str) -> Result<(), String>;
}

/// 内存检查点存储实现
pub struct MemoryCheckpointStore {
    store: Arc<RwLock<HashMap<String, AgentState>>>,
}

impl MemoryCheckpointStore {
    pub fn new() -> Self {
        Self {
            store: Arc::new(RwLock::new(HashMap::new())),
        }
    }
}

#[async_trait::async_trait]
impl CheckpointStore for MemoryCheckpointStore {
    async fn save(&self, agent_id: &str, state: &AgentState) -> Result<(), String> {
        let mut store = self.store.write().await;
        store.insert(agent_id.to_string(), state.clone());
        Ok(())
    }
    
    async fn load(&self, agent_id: &str) -> Result<AgentState, String> {
        let store = self.store.read().await;
        if let Some(state) = store.get(agent_id) {
            Ok(state.clone())
        } else {
            Err(format!("检查点不存在: {}", agent_id))
        }
    }
    
    async fn delete(&self, agent_id: &str) -> Result<(), String> {
        let mut store = self.store.write().await;
        store.remove(agent_id);
        Ok(())
    }
}

/// 智能体运行器实现
pub struct AgentRunnerImpl {
    pub agent: Arc<dyn Agent>,
    pub checkpoint_store: Arc<dyn CheckpointStore>,
    pub session: Arc<RwLock<HashMap<String, Value>>>,
}

impl AgentRunnerImpl {
    pub fn new(agent: Arc<dyn Agent>, checkpoint_store: Arc<dyn CheckpointStore>) -> Self {
        Self {
            agent,
            checkpoint_store,
            session: Arc::new(RwLock::new(HashMap::new())),
        }
    }
    
    /// 执行智能体
    pub async fn execute(&self, input: &str) -> Result<AgentRunner, String> {
        let agent_runner = self.agent.run(input);
        
        // 将运行器与检查点存储和会话关联
        // 实际实现中需要更复杂的集成
        Ok(agent_runner)
    }
    
    /// 中断执行
    pub async fn interrupt(&self, agent_id: &str, reason: &str, data: Option<Value>) -> Result<(), String> {
        // 保存当前状态到检查点
        let state = self.get_current_state(agent_id).await?;
        self.checkpoint_store.save(agent_id, &state).await?;
        
        // 发送中断事件
        // 实际实现中需要通过事件流发送
        Ok(())
    }
    
    /// 恢复执行
    pub async fn resume(&self, agent_id: &str, input: &str) -> Result<AgentRunner, String> {
        // 从检查点加载状态
        let state = self.checkpoint_store.load(agent_id).await?;
        
        // 恢复会话状态
        let session = self.session.read().await.clone();
        
        // 重新创建智能体并加载状态
        // 实际实现中需要更复杂的逻辑
        let agent_runner = self.agent.run(input);
        Ok(agent_runner)
    }
    
    /// 获取当前状态
    async fn get_current_state(&self, agent_id: &str) -> Result<AgentState, String> {
        // 实际实现中需要从运行器获取状态
        // 这里简化实现
        Ok(AgentState::new())
    }
    
    /// 设置会话变量
    pub async fn set_session_var(&self, key: &str, value: Value) -> Result<(), String> {
        let mut session = self.session.write().await;
        session.insert(key.to_string(), value);
        Ok(())
    }
    
    /// 获取会话变量
    pub async fn get_session_var(&self, key: &str) -> Option<Value> {
        let session = self.session.read().await;
        session.get(key).cloned()
    }
    
    /// 清除会话
    pub async fn clear_session(&self) -> Result<(), String> {
        let mut session = self.session.write().await;
        session.clear();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    
    #[tokio::test]
    async fn test_agent_runner() {
        let tools = Arc::new(ToolRegistry::new());
        let agent = Arc::new(SimpleAgent::new(
            "test_agent".to_string(),
            "测试智能体".to_string(),
            AgentConfig::default(),
            tools,
        ));
        
        let checkpoint_store = Arc::new(MemoryCheckpointStore::new());
        let runner = AgentRunnerImpl::new(agent, checkpoint_store);
        
        let agent_runner = runner.execute("你好").await.unwrap();
        
        // 测试获取事件
        let event = agent_runner.next().await;
        assert!(event.is_some());
    }
    
    #[tokio::test]
    async fn test_session_management() {
        let tools = Arc::new(ToolRegistry::new());
        let agent = Arc::new(SimpleAgent::new(
            "test_agent".to_string(),
            "测试智能体".to_string(),
            AgentConfig::default(),
            tools,
        ));
        
        let checkpoint_store = Arc::new(MemoryCheckpointStore::new());
        let runner = AgentRunnerImpl::new(agent, checkpoint_store);
        
        // 设置会话变量
        runner.set_session_var("user_id", serde_json::json!("123")).await.unwrap();
        
        // 获取会话变量
        let value = runner.get_session_var("user_id").await;
        assert_eq!(value, Some(serde_json::json!("123")));
    }
}