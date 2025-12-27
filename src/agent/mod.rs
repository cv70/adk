//! ADK核心接口 - 完全遵循ADK/Eino设计理念

use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tokio::sync::mpsc;
use crate::state::AgentState;
use crate::tools::ToolRegistry;
use crate::config::AgentConfig;

/// 智能体事件 - 用于异步事件流
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum AgentEvent {
    /// 智能体回复
    Reply {
        content: String,
        metadata: Option<serde_json::Value>,
    },
    /// 工具调用
    ToolCall {
        name: String,
        args: serde_json::Value,
        id: String,
    },
    /// 工具调用结果
    ToolResult {
        id: String,
        result: serde_json::Value,
        error: Option<String>,
    },
    /// 状态更新
    StateUpdate {
        key: String,
        value: serde_json::Value,
    },
    /// 中断请求
    Interrupt {
        reason: String,
        data: Option<serde_json::Value>,
    },
    /// 完成
    Done,
}

/// 智能体接口 - 统一的Agent抽象
pub trait Agent: Send + Sync {
    /// 智能体名称
    fn name(&self) -> &str;
    
    /// 智能体描述
    fn description(&self) -> &str;
    
    /// 执行智能体 - 返回事件流
    fn run(&self, input: &str) -> AgentRunner;
}

/// 智能体运行器 - 负责管理智能体执行流程
pub struct AgentRunner {
    pub events: mpsc::Receiver<AgentEvent>,
    pub state: Arc<tokio::sync::RwLock<AgentState>>,
    pub config: AgentConfig,
}

impl AgentRunner {
    /// 获取下一个事件
    pub async fn next(&mut self) -> Option<AgentEvent> {
        self.events.recv().await
    }
    
    /// 检查是否完成
    pub async fn is_done(&self) -> bool {
        // 检查事件流是否已关闭
        self.events.is_closed()
    }
    
    /// 中断执行
    pub async fn interrupt(&self, reason: &str, data: Option<serde_json::Value>) -> Result<(), String> {
        // 通过事件流发送中断信号
        // 实际实现中需要更复杂的中断机制
        Ok(())
    }
    
    /// 恢复执行
    pub async fn resume(&self, input: &str) -> Result<(), String> {
        // 恢复执行逻辑
        // 实际实现中需要从检查点恢复状态
        Ok(())
    }
}

/// 智能体实现
pub struct SimpleAgent {
    pub name: String,
    pub description: String,
    pub config: AgentConfig,
    pub tools: Arc<ToolRegistry>,
    pub state: Arc<tokio::sync::RwLock<AgentState>>,
}

impl SimpleAgent {
    pub fn new(name: String, description: String, config: AgentConfig, tools: Arc<ToolRegistry>) -> Self {
        Self {
            name,
            description,
            config,
            tools,
            state: Arc::new(tokio::sync::RwLock::new(AgentState::new())),
        }
    }
}

impl Agent for SimpleAgent {
    fn name(&self) -> &str {
        &self.name
    }
    
    fn description(&self) -> &str {
        &self.description
    }
    
    fn run(&self, input: &str) -> AgentRunner {
        let (tx, rx) = mpsc::channel(100);
        
        // 创建一个克隆的智能体状态
        let state_clone = self.state.clone();
        let tools_clone = self.tools.clone();
        let name_clone = self.name.clone();
        
        // 启动异步任务
        tokio::spawn(async move {
            // 发送初始事件
            tx.send(AgentEvent::Reply {
                content: format!("收到输入: {}", input),
                metadata: None,
            }).await.unwrap();
            
            // 模拟工具调用
            if input.contains("搜索") {
                tx.send(AgentEvent::ToolCall {
                    name: "search".to_string(),
                    args: serde_json::json!({"query": input}),
                    id: "tool_1".to_string(),
                }).await.unwrap();
                
                // 模拟工具结果
                tokio::time::sleep(tokio::time::Duration::from_millis(100)).await;
                tx.send(AgentEvent::ToolResult {
                    id: "tool_1".to_string(),
                    result: serde_json::json!({"results": ["结果1", "结果2"]}),
                    error: None,
                }).await.unwrap();
            }
            
            // 发送状态更新
            state_clone.write().await.add_memory("input".to_string(), serde_json::json!(input));
            tx.send(AgentEvent::StateUpdate {
                key: "input".to_string(),
                value: serde_json::json!(input),
            }).await.unwrap();
            
            // 发送完成事件
            tx.send(AgentEvent::Done).await.unwrap();
        });
        
        AgentRunner {
            events: rx,
            state: self.state.clone(),
            config: self.config.clone(),
        }
    }
}

/// 智能体工厂
pub struct AgentFactory {
    pub tools: Arc<ToolRegistry>,
}

impl AgentFactory {
    pub fn new(tools: Arc<ToolRegistry>) -> Self {
        Self { tools }
    }
    
    pub fn create_agent(&self, name: &str, description: &str, config: AgentConfig) -> Arc<dyn Agent> {
        Arc::new(SimpleAgent::new(
            name.to_string(),
            description.to_string(),
            config,
            self.tools.clone(),
        ))
    }
}