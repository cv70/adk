//! 智能体服务声明式配置 - 参考Eino的声明式配置理念

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use crate::config::AgentConfig;

/// 智能体服务声明式配置
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentServiceConfig {
    pub services: HashMap<String, ServiceDefinition>,
    pub orchestrations: HashMap<String, OrchestrationDefinition>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServiceDefinition {
    pub name: String,
    pub description: String,
    pub version: String,
    pub config: AgentConfig,
    pub capabilities: Vec<String>,
    pub dependencies: Vec<String>,
    pub lifecycle: LifecycleConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LifecycleConfig {
    pub auto_start: bool,
    pub restart_policy: RestartPolicy,
    pub timeout: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RestartPolicy {
    Never,
    OnFailure,
    Always,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrchestrationDefinition {
    pub name: String,
    pub description: String,
    pub steps: Vec<OrchestrationStep>,
    pub timeout: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrchestrationStep {
    pub service: String,
    pub capability: String,
    pub input_mapping: HashMap<String, String>,
    pub output_key: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServiceRegistryConfig {
    pub service_config_path: String,
    pub auto_load: bool,
    pub reload_interval: u64,
}

impl Default for AgentServiceConfig {
    fn default() -> Self {
        Self {
            services: HashMap::new(),
            orchestrations: HashMap::new(),
        }
    }
}

impl Default for ServiceDefinition {
    fn default() -> Self {
        Self {
            name: "default_service".to_string(),
            description: "默认服务".to_string(),
            version: "1.0.0".to_string(),
            config: AgentConfig::default(),
            capabilities: vec![],
            dependencies: vec![],
            lifecycle: LifecycleConfig {
                auto_start: false,
                restart_policy: RestartPolicy::Never,
                timeout: 30,
            },
        }
    }
}

impl Default for LifecycleConfig {
    fn default() -> Self {
        Self {
            auto_start: false,
            restart_policy: RestartPolicy::Never,
            timeout: 30,
        }
    }
}

impl Default for OrchestrationDefinition {
    fn default() -> Self {
        Self {
            name: "default_orchestration".to_string(),
            description: "默认编排".to_string(),
            steps: vec![],
            timeout: 60,
        }
    }
}

impl Default for OrchestrationStep {
    fn default() -> Self {
        Self {
            service: "".to_string(),
            capability: "".to_string(),
            input_mapping: HashMap::new(),
            output_key: None,
        }
    }
}

/// 服务配置加载器
pub struct ServiceConfigLoader {
    pub config_path: String,
}

impl ServiceConfigLoader {
    pub fn new(config_path: String) -> Self {
        Self { config_path }
    }

    pub async fn load(&self) -> Result<AgentServiceConfig, String> {
        // 读取配置文件
        let content = tokio::fs::read_to_string(&self.config_path)
            .await
            .map_err(|e| format!("读取配置文件失败: {}", e))?;
        
        // 解析YAML配置
        let config: AgentServiceConfig = serde_yaml::from_str(&content)
            .map_err(|e| format!("解析配置文件失败: {}", e))?;
        
        Ok(config)
    }

    pub async fn save(&self, config: &AgentServiceConfig) -> Result<(), String> {
        let yaml = serde_yaml::to_string(config)
            .map_err(|e| format!("序列化配置失败: {}", e))?;
        
        tokio::fs::write(&self.config_path, yaml)
            .await
            .map_err(|e| format!("写入配置文件失败: {}", e))?;
        
        Ok(())
    }
}