//! 服务化智能体架构 - 参考CloudWeGo Eino设计理念

use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::collections::HashMap;
use tokio::sync::RwLock;
use crate::utils::service_container::{ServiceContainer, ServiceRegistry};
use crate::agent::{Agent, AgentState, AgentCommand, AgentResponse};
use crate::tools::ToolRegistry;
use crate::config::AgentConfig;

/// 智能体服务定义
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentServiceDefinition {
    pub name: String,
    pub description: String,
    pub version: String,
    pub config: AgentConfig,
    pub capabilities: Vec<String>, // 支持的能力列表
}

/// 智能体服务实例
pub struct AgentService {
    pub definition: AgentServiceDefinition,
    pub agent: Arc<Agent>,
    pub status: ServiceStatus,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ServiceStatus {
    Stopped,
    Starting,
    Running,
    Stopping,
    Error,
}

impl AgentService {
    pub fn new(definition: AgentServiceDefinition, agent: Arc<Agent>) -> Self {
        Self {
            definition,
            agent,
            status: ServiceStatus::Stopped,
        }
    }

    pub async fn start(&mut self) -> Result<(), String> {
        self.status = ServiceStatus::Starting;
        // 启动智能体
        self.status = ServiceStatus::Running;
        Ok(())
    }

    pub async fn stop(&mut self) -> Result<(), String> {
        self.status = ServiceStatus::Stopping;
        // 停止智能体
        self.status = ServiceStatus::Stopped;
        Ok(())
    }

    pub async fn is_ready(&self) -> bool {
        self.status == ServiceStatus::Running
    }
}

/// 智能体服务注册表
pub struct AgentServiceRegistry {
    services: Arc<RwLock<HashMap<String, AgentService>>>,
    service_container: Arc<ServiceRegistry>,
}

impl AgentServiceRegistry {
    pub fn new(service_container: Arc<ServiceRegistry>) -> Self {
        Self {
            services: Arc::new(RwLock::new(HashMap::new())),
            service_container,
        }
    }

    pub async fn register(&self, service: AgentService) -> Result<(), String> {
        let mut services = self.services.write().await;
        if services.contains_key(&service.definition.name) {
            return Err(format!("服务 {} 已存在", service.definition.name));
        }
        services.insert(service.definition.name.clone(), service);
        Ok(())
    }

    pub async fn get(&self, name: &str) -> Option<Arc<AgentService>> {
        let services = self.services.read().await;
        services.get(name).map(|s| Arc::new(s.clone()))
    }

    pub async fn get_mut(&self, name: &str) -> Option<Arc<AgentService>> {
        let mut services = self.services.write().await;
        services.get_mut(name).map(|s| Arc::new(s.clone()))
    }

    pub async fn list(&self) -> Vec<String> {
        let services = self.services.read().await;
        services.keys().cloned().collect()
    }

    pub async fn start_all(&self) -> Result<(), String> {
        let mut services = self.services.write().await;
        for service in services.values_mut() {
            service.start().await?;
        }
        Ok(())
    }

    pub async fn stop_all(&self) -> Result<(), String> {
        let mut services = self.services.write().await;
        for service in services.values_mut() {
            service.stop().await?;
        }
        Ok(())
    }

    pub async fn get_by_capability(&self, capability: &str) -> Vec<String> {
        let services = self.services.read().await;
        services
            .iter()
            .filter(|(_, service)| {
                service.definition.capabilities.contains(&capability.to_string())
            })
            .map(|(name, _)| name.clone())
            .collect()
    }
}

/// 智能体服务编排器
pub struct AgentServiceOrchestrator {
    pub registry: Arc<AgentServiceRegistry>,
}

impl AgentServiceOrchestrator {
    pub fn new(registry: Arc<AgentServiceRegistry>) -> Self {
        Self { registry }
    }

    /// 声明式编排：根据能力需求自动选择和组合服务
    pub async fn orchestrate(&self, capabilities: &[&str]) -> Result<Vec<String>, String> {
        let mut selected_services = Vec::new();
        
        for capability in capabilities {
            let services = self.registry.get_by_capability(capability).await;
            if services.is_empty() {
                return Err(format!("未找到支持能力 {} 的服务", capability));
            }
            // 选择第一个可用的服务
            selected_services.push(services[0].clone());
        }
        
        Ok(selected_services)
    }

    /// 执行编排的服务链
    pub async fn execute_chain(&self, capabilities: &[&str]) -> Result<Vec<AgentResponse>, String> {
        let service_names = self.orchestrate(capabilities).await?;
        let mut results = Vec::new();
        
        for service_name in service_names {
            if let Some(service) = self.registry.get(&service_name).await {
                if service.is_ready().await {
                    // 这里应该通过服务间的通信机制调用
                    // 简化实现：直接调用智能体
                    let response = AgentResponse {
                        content: format!("执行能力: {}", service_name),
                        metadata: None,
                    };
                    results.push(response);
                }
            }
        }
        
        Ok(results)
    }
}

/// 智能体服务生命周期管理器
pub struct AgentServiceLifecycleManager {
    pub registry: Arc<AgentServiceRegistry>,
    pub orchestrator: AgentServiceOrchestrator,
}

impl AgentServiceLifecycleManager {
    pub fn new(registry: Arc<AgentServiceRegistry>) -> Self {
        Self {
            registry,
            orchestrator: AgentServiceOrchestrator::new(registry.clone()),
        }
    }

    /// 创建并注册智能体服务
    pub async fn create_service(&self, definition: AgentServiceDefinition) -> Result<(), String> {
        // 创建智能体
        let tools = Arc::new(ToolRegistry::new());
        let (tx, rx) = tokio::sync::mpsc::channel(100);
        let channels = AgentChannel {
            input: rx,
            output: tx,
        };
        
        let agent = Arc::new(Agent::new(
            definition.config.clone(),
            tools,
            channels,
        ));
        
        let service = AgentService::new(definition, agent);
        self.registry.register(service).await?;
        
        Ok(())
    }

    /// 启动服务
    pub async fn start_service(&self, name: &str) -> Result<(), String> {
        if let Some(mut service) = self.registry.get_mut(name).await {
            service.start().await?;
        } else {
            return Err(format!("服务 {} 不存在", name));
        }
        Ok(())
    }

    /// 停止服务
    pub async fn stop_service(&self, name: &str) -> Result<(), String> {
        if let Some(mut service) = self.registry.get_mut(name).await {
            service.stop().await?;
        } else {
            return Err(format!("服务 {} 不存在", name));
        }
        Ok(())
    }

    /// 重启服务
    pub async fn restart_service(&self, name: &str) -> Result<(), String> {
        self.stop_service(name).await?;
        self.start_service(name).await?;
        Ok(())
    }

    /// 获取服务状态
    pub async fn get_service_status(&self, name: &str) -> Option<ServiceStatus> {
        if let Some(service) = self.registry.get(name).await {
            Some(service.status.clone())
        } else {
            None
        }
    }
}