//! 多智能体协作模块

use serde_json::Value;
use std::sync::Arc;
use tokio::sync::RwLock;
use crate::agent::{Agent, AgentState, AgentChannel, AgentCommand, AgentResponse};
use crate::tools::ToolRegistry;
use crate::config::AgentConfig;

/// 智能体通信协议
#[derive(Debug, Clone)]
pub struct AgentMessage {
    pub from: String,
    pub to: String,
    pub content: String,
    pub metadata: Option<Value>,
    pub timestamp: chrono::NaiveDateTime,
}

/// 消息总线：智能体间通信的中心枢纽
pub struct MessageBus {
    pub channels: Arc<RwLock<Vec<tokio::sync::mpsc::Sender<AgentMessage>>>>,
}

impl MessageBus {
    pub fn new() -> Self {
        Self {
            channels: Arc::new(RwLock::new(Vec::new())),
        }
    }

    pub async fn register(&self, sender: tokio::sync::mpsc::Sender<AgentMessage>) {
        let mut channels = self.channels.write().await;
        channels.push(sender);
    }

    pub async fn broadcast(&self, message: AgentMessage) -> Result<(), String> {
        let channels = self.channels.read().await;
        let mut failed = Vec::new();
        
        for sender in channels.iter() {
            if sender.send(message.clone()).await.is_err() {
                failed.push(sender.clone());
            }
        }
        
        // 清理失败的通道
        if !failed.is_empty() {
            let mut channels = self.channels.write().await;
            channels.retain(|s| !failed.contains(s));
        }
        
        Ok(())
    }
}

/// 多智能体系统
pub struct MultiAgentSystem {
    pub agents: Vec<Agent>,
    pub message_bus: Arc<MessageBus>,
    pub config: AgentConfig,
}

impl MultiAgentSystem {
    pub fn new(config: AgentConfig) -> Self {
        Self {
            agents: Vec::new(),
            message_bus: Arc::new(MessageBus::new()),
            config,
        }
    }

    pub fn add_agent(&mut self, agent: Agent) {
        self.agents.push(agent);
    }

    pub async fn start(&self) -> Result<(), Box<dyn std::error::Error>> {
        // 启动所有智能体
        let mut handles = Vec::new();
        
        for agent in &self.agents {
            let message_bus = self.message_bus.clone();
            let handle = tokio::spawn(async move {
                agent.run().await.map_err(|e| e.to_string())
            });
            handles.push(handle);
        }
        
        // 启动消息总线监听器
        let message_bus_clone = self.message_bus.clone();
        let listener_handle = tokio::spawn(async move {
            Self::listen_to_messages(message_bus_clone).await
        });
        
        // 等待所有智能体完成
        for handle in handles {
            if let Err(e) = handle.await {
                eprintln!("智能体运行出错: {}", e);
            }
        }
        
        // 取消监听器
        listener_handle.abort();
        Ok(())
    }

    async fn listen_to_messages(message_bus: Arc<MessageBus>) {
        // 创建一个接收通道
        let (tx, mut rx) = tokio::sync::mpsc::channel(100);
        
        // 注册到消息总线
        message_bus.register(tx).await;
        
        // 监听消息
        while let Some(message) = rx.recv().await {
            // 将消息分发给目标智能体
            if let Some(target_agent) = Self::find_agent_by_name(&message.to) {
                // 将消息转换为AgentCommand
                if let Err(e) = target_agent.channels.input.send(AgentCommand::UserInput(message.content)).await {
                    eprintln!("无法将消息发送给目标智能体 {}: {}", message.to, e);
                }
            }
        }
    }

    fn find_agent_by_name(&self, name: &str) -> Option<&Agent> {
        self.agents.iter().find(|agent| {
            // 简化：假设AgentConfig中有name字段
            agent.config.name == name
        })
    }

    /// 发送消息给特定智能体
    pub async fn send_message(&self, from: &str, to: &str, content: &str) -> Result<(), String> {
        let message = AgentMessage {
            from: from.to_string(),
            to: to.to_string(),
            content: content.to_string(),
            metadata: None,
            timestamp: chrono::Utc::now().naive_utc(),
        };
        
        self.message_bus.broadcast(message).await?;
        Ok(())
    }

    /// 发送消息给所有智能体
    pub async fn broadcast_message(&self, from: &str, content: &str) -> Result<(), String> {
        let message = AgentMessage {
            from: from.to_string(),
            to: "all".to_string(),
            content: content.to_string(),
            metadata: None,
            timestamp: chrono::Utc::now().naive_utc(),
        };
        
        self.message_bus.broadcast(message).await?;
        Ok(())
    }
}