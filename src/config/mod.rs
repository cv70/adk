//! 配置管理模块

use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct AgentConfig {
    pub name: String,
    pub version: String,
    pub log_level: String,
    pub tools: ToolConfig,
    pub environment: EnvironmentConfig,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct ToolConfig {
    pub mcp_server_url: Option<String>, // MCP服务器地址
    pub mcp_cache_ttl: Option<u64>,     // 缓存过期时间（秒）
    pub mcp_retry_count: Option<u32>,   // 重试次数
    pub mcp_refresh_interval: Option<u64>, // 工具列表刷新间隔（秒）
    pub enabled_tools: Vec<String>,     // 启用的工具列表
    pub local_first: bool,              // 本地工具优先策略
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct EnvironmentConfig {
    pub cache_dir: String,
}

impl Default for AgentConfig {
    fn default() -> Self {
        Self {
            name: "RustAgent".to_string(),
            version: "0.1.0".to_string(),
            log_level: "info".to_string(),
            tools: ToolConfig {
                mcp_server_url: None,
                mcp_cache_ttl: Some(300),      // 默认缓存5分钟
                mcp_retry_count: Some(3),      // 默认重试3次
                mcp_refresh_interval: Some(60), // 默认每分钟刷新工具列表
                enabled_tools: vec![],
                local_first: true,             // 默认本地工具优先
            },
            environment: EnvironmentConfig {
                cache_dir: "/tmp/agent-cache".to_string(),
            },
        }
    }
}

impl AgentConfig {
    pub fn load_from_file<P: AsRef<Path>>(path: P) -> Result<Self, Box<dyn std::error::Error>> {
        let config = config::Config::new();
        let config = config
            .merge(config::File::with_name(path.as_ref().to_string_lossy().as_ref()))?;
        let agent_config: AgentConfig = config.try_into()?;
        Ok(agent_config)
    }

    pub fn load_from_env() -> Result<Self, Box<dyn std::error::Error>> {
        let mut config = config::Config::new();
        config.merge(config::Environment::with_prefix("AGENT"))?;
        let agent_config: AgentConfig = config.try_into()?;
        Ok(agent_config)
    }
}