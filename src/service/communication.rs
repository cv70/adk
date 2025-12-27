//! 智能体间通信协议标准化 - 参考Eino的通信协议设计理念

use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tokio::sync::RwLock;
use crate::agent::{AgentCommand, AgentResponse};
use crate::utils::service_container::ServiceContainer;

/// 智能体通信协议接口
pub trait AgentCommunicationProtocol: Send + Sync {
    async fn send(&self, to: &str, command: &AgentCommand) -> Result<AgentResponse, String>;
    async fn receive(&self) -> Result<AgentCommand, String>;
    async fn register_service(&self, service_name: &str, endpoint: &str) -> Result<(), String>;
    async fn unregister_service(&self, service_name: &str) -> Result<(), String>;
}

/// 通信消息格式
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentMessage {
    pub from: String,
    pub to: String,
    pub command: AgentCommand,
    pub response: Option<AgentResponse>,
    pub timestamp: chrono::NaiveDateTime,
    pub correlation_id: String,
    pub metadata: Option<serde_json::Value>,
}

/// HTTP通信协议实现
pub struct HttpProtocol {
    pub base_url: String,
    pub client: reqwest::Client,
}

impl HttpProtocol {
    pub fn new(base_url: String) -> Self {
        Self {
            base_url,
            client: reqwest::Client::new(),
        }
    }
}

#[async_trait::async_trait]
impl AgentCommunicationProtocol for HttpProtocol {
    async fn send(&self, to: &str, command: &AgentCommand) -> Result<AgentResponse, String> {
        let url = format!("{}/services/{}/invoke", self.base_url, to);
        
        let response = self.client
            .post(&url)
            .json(command)
            .send()
            .await
            .map_err(|e| format!("HTTP请求失败: {}", e))?;
        
        if !response.status().is_success() {
            return Err(format!("服务调用失败: {}", response.status()));
        }
        
        let agent_response: AgentResponse = response.json()
            .await
            .map_err(|e| format!("解析响应失败: {}", e))?;
        
        Ok(agent_response)
    }
    
    async fn receive(&self) -> Result<AgentCommand, String> {
        // HTTP协议通常不支持主动接收，这里返回错误
        Err("HTTP协议不支持主动接收消息".to_string())
    }
    
    async fn register_service(&self, service_name: &str, endpoint: &str) -> Result<(), String> {
        let url = format!("{}/services/register", self.base_url);
        
        let payload = serde_json::json!({
            "service": service_name,
            "endpoint": endpoint
        });
        
        let response = self.client
            .post(&url)
            .json(&payload)
            .send()
            .await
            .map_err(|e| format!("注册服务失败: {}", e))?;
        
        if !response.status().is_success() {
            return Err(format!("服务注册失败: {}", response.status()));
        }
        
        Ok(())
    }
    
    async fn unregister_service(&self, service_name: &str) -> Result<(), String> {
        let url = format!("{}/services/unregister", self.base_url);
        
        let payload = serde_json::json!({
            "service": service_name
        });
        
        let response = self.client
            .post(&url)
            .json(&payload)
            .send()
            .await
            .map_err(|e| format!("注销服务失败: {}", e))?;
        
        if !response.status().is_success() {
            return Err(format!("服务注销失败: {}", response.status()));
        }
        
        Ok(())
    }
}

/// WebSocket通信协议实现
pub struct WebSocketProtocol {
    pub ws_url: String,
    pub connections: Arc<RwLock<HashMap<String, tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>>>>,
}

impl WebSocketProtocol {
    pub fn new(ws_url: String) -> Self {
        Self {
            ws_url,
            connections: Arc::new(RwLock::new(HashMap::new())),
        }
    }
}

#[async_trait::async_trait]
impl AgentCommunicationProtocol for WebSocketProtocol {
    async fn send(&self, to: &str, command: &AgentCommand) -> Result<AgentResponse, String> {
        let mut connections = self.connections.write().await;
        
        if let Some(ws) = connections.get(to) {
            // 发送消息
            let message = serde_json::to_string(&AgentMessage {
                from: "client".to_string(),
                to: to.to_string(),
                command: command.clone(),
                response: None,
                timestamp: chrono::Utc::now().naive_utc(),
                correlation_id: uuid::Uuid::new_v4().to_string(),
                metadata: None,
            })
            .map_err(|e| format!("序列化消息失败: {}", e))?;
            
            ws.send(tokio_tungstenite::tungstenite::Message::Text(message))
                .await
                .map_err(|e| format!("发送消息失败: {}", e))?;
            
            // 等待响应（简化实现）
            // 实际应用中需要更复杂的响应处理机制
            Ok(AgentResponse {
                content: "消息已发送".to_string(),
                metadata: None,
            })
        } else {
            Err(format!("未找到服务连接: {}", to))
        }
    }
    
    async fn receive(&self) -> Result<AgentCommand, String> {
        // WebSocket协议需要在连接建立后监听消息
        // 这里返回错误，实际应用中需要在连接建立后监听
        Err("WebSocket协议需要在连接建立后监听消息".to_string())
    }
    
    async fn register_service(&self, service_name: &str, endpoint: &str) -> Result<(), String> {
        // 连接到服务端点
        let (ws_stream, _) = tokio_tungstenite::connect_async(endpoint)
            .await
            .map_err(|e| format!("连接WebSocket失败: {}", e))?;
        
        let mut connections = self.connections.write().await;
        connections.insert(service_name.to_string(), ws_stream);
        
        Ok(())
    }
    
    async fn unregister_service(&self, service_name: &str) -> Result<(), String> {
        let mut connections = self.connections.write().await;
        connections.remove(service_name);
        Ok(())
    }
}

/// gRPC通信协议实现
pub struct GrpcProtocol {
    pub client: agent_proto::agent_client::AgentClient<tonic::transport::Channel>,
}

#[async_trait::async_trait]
impl AgentCommunicationProtocol for GrpcProtocol {
    async fn send(&self, to: &str, command: &AgentCommand) -> Result<AgentResponse, String> {
        // gRPC调用
        let request = agent_proto::AgentRequest {
            service: to.to_string(),
            command: serde_json::to_string(command)
                .map_err(|e| format!("序列化命令失败: {}", e))?,
        };
        
        let response = self.client
            .invoke(request)
            .await
            .map_err(|e| format!("gRPC调用失败: {}", e))?;
        
        let agent_response: AgentResponse = serde_json::from_str(&response.response)
            .map_err(|e| format!("反序列化响应失败: {}", e))?;
        
        Ok(agent_response)
    }
    
    async fn receive(&self) -> Result<AgentCommand, String> {
        // gRPC通常不支持主动接收，这里返回错误
        Err("gRPC协议不支持主动接收消息".to_string())
    }
    
    async fn register_service(&self, service_name: &str, endpoint: &str) -> Result<(), String> {
        // gRPC服务注册通常在服务启动时完成
        // 这里简化实现
        Ok(())
    }
    
    async fn unregister_service(&self, service_name: &str) -> Result<(), String> {
        // gRPC服务注销通常在服务停止时完成
        // 这里简化实现
        Ok(())
    }
}

/// 通信协议管理器
pub struct CommunicationProtocolManager {
    pub protocols: HashMap<String, Arc<dyn AgentCommunicationProtocol>>,
}

impl CommunicationProtocolManager {
    pub fn new() -> Self {
        Self {
            protocols: HashMap::new(),
        }
    }
    
    pub fn register_protocol(&mut self, name: String, protocol: Arc<dyn AgentCommunicationProtocol>) {
        self.protocols.insert(name, protocol);
    }
    
    pub fn get_protocol(&self, name: &str) -> Option<&Arc<dyn AgentCommunicationProtocol>> {
        self.protocols.get(name)
    }
    
    pub fn get_protocol_mut(&mut self, name: &str) -> Option<&mut Arc<dyn AgentCommunicationProtocol>> {
        self.protocols.get_mut(name)
    }
    
    pub fn send(&self, protocol_name: &str, to: &str, command: &AgentCommand) -> Result<AgentResponse, String> {
        if let Some(protocol) = self.protocols.get(protocol_name) {
            protocol.send(to, command).await
        } else {
            Err(format!("协议 {} 不存在", protocol_name))
        }
    }
}