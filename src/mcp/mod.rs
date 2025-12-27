//! MCP服务器集成模块

use serde_json::Value;
use std::sync::Arc;
use tokio::sync::RwLock;
use crate::tools::ToolRegistry;

/// MCP客户端：连接到远程MCP服务器并动态发现工具
pub struct McpClient {
    pub server_url: String,
    pub client: reqwest::Client,
    pub tools: Arc<RwLock<ToolRegistry>>,
}

impl McpClient {
    pub fn new(server_url: String) -> Self {
        Self {
            server_url,
            client: reqwest::Client::new(),
            tools: Arc::new(RwLock::new(ToolRegistry::new())),
        }
    }

    /// 从MCP服务器获取工具列表并注册
    pub async fn discover_tools(&self) -> Result<(), String> {
        let response = self.client
            .get(&format!("{}/tools", self.server_url))
            .send()
            .await
            .map_err(|e| format!("请求MCP服务器失败: {}", e))?;

        if !response.status().is_success() {
            return Err(format!("MCP服务器返回错误状态: {}", response.status()));
        }

        let tools: Value = response.json().await.map_err(|e| format!("解析工具列表失败: {}", e))?;
        
        if let Some(tool_array) = tools.as_array() {
            for tool in tool_array {
                if let Some(name) = tool.get("name").and_then(|n| n.as_str()) {
                    if let Some(description) = tool.get("description").and_then(|d| d.as_str()) {
                        // 注册一个代理工具，将调用转发到MCP服务器
                        let tool_name = name.to_string();
                        let tool_description = description.to_string();
                        let server_url = self.server_url.clone();
                        
                        self.tools.write().await.register(McpToolProxy {
                            name: tool_name.clone(),
                            description: tool_description.clone(),
                            server_url: server_url.clone(),
                        });
                    }
                }
            }
        }
        
        Ok(())
    }

    /// 调用MCP服务器上的工具
    pub async fn call_tool(&self, name: &str, args: Value) -> Result<Value, String> {
        let response = self.client
            .post(&format!("{}/tools/{}/call", self.server_url, name))
            .json(&args)
            .send()
            .await
            .map_err(|e| format!("调用MCP工具失败: {}", e))?;

        if !response.status().is_success() {
            let error_text = response.text().await.unwrap_or_default();
            return Err(format!("MCP工具调用失败: {}", error_text));
        }

        let result: Value = response.json().await.map_err(|e| format!("解析工具结果失败: {}", e))?;
        Ok(result)
    }
}

/// MCP工具代理：将工具调用转发到MCP服务器
struct McpToolProxy {
    name: String,
    description: String,
    server_url: String,
}

impl crate::tools::Tool for McpToolProxy {
    fn name(&self) -> &str {
        &self.name
    }

    fn description(&self) -> &str {
        &self.description
    }

    async fn execute(&self, args: Value) -> Result<Value, String> {
        // 创建一个临时的MCP客户端来调用服务器
        let client = McpClient::new(self.server_url.clone());
        client.call_tool(&self.name, args).await
    }
}

/// MCP工具注册器：自动从MCP服务器加载工具
pub struct McpToolRegistrar {
    pub client: McpClient,
}

impl McpToolRegistrar {
    pub fn new(server_url: String) -> Self {
        Self {
            client: McpClient::new(server_url),
        }
    }

    pub async fn register_all(&self) -> Result<Arc<tokio::sync::RwLock<ToolRegistry>>, String> {
        self.client.discover_tools().await?;
        Ok(self.client.tools.clone())
    }
}