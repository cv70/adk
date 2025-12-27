//! 统一工具注册中心 - 支持本地工具与MCP工具的混合注册

use serde_json::Value;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;
use crate::tools::Tool;
use crate::mcp::{McpClient, McpToolProxy};
use crate::config::ToolConfig;
use crate::utils::service_container::ServiceRegistry;
use crate::utils::object_pool::ObjectPool;

/// 统一工具注册中心
/// 支持本地工具与MCP工具的混合注册，实现本地优先、缓存优化和重试机制
pub struct UnifiedToolRegistry {
    /// 本地工具集合
    local_tools: HashMap<String, Box<dyn Tool>>,
    /// MCP客户端
    mcp_client: McpClient,
    /// MCP工具集合（代理）
    mcp_tools: Arc<RwLock<HashMap<String, McpToolProxy>>>,
    /// 工具调用结果缓存
    cache: Arc<RwLock<HashMap<String, Value>>>,
    /// 配置参数
    config: ToolConfig,
    /// 服务注册表
    service_registry: Arc<ServiceRegistry>,
    /// 对象池，用于复用工具调用上下文
    context_pool: ObjectPool<ToolCallContext>,
}

/// 工具调用上下文，用于复用以减少内存分配
#[derive(Default)]
struct ToolCallContext {
    cache_key: String,
    args: Value,
}

impl UnifiedToolRegistry {
    /// 创建新的统一工具注册中心
    pub fn new(config: ToolConfig, mcp_client: McpClient, service_registry: Arc<ServiceRegistry>) -> Self {
        Self {
            local_tools: HashMap::new(),
            mcp_client,
            mcp_tools: Arc::new(RwLock::new(HashMap::new())),
            cache: Arc::new(RwLock::new(HashMap::new())),
            config,
            service_registry,
            context_pool: ObjectPool::new(100), // 预分配100个上下文对象
        }
    }

    /// 注册本地工具
    pub fn register_local<T: Tool + 'static>(&mut self, tool: T) {
        self.local_tools.insert(tool.name().to_string(), Box::new(tool));
    }

    /// 注册MCP工具（通过MCP客户端自动发现）
    pub async fn register_mcp_tools(&self) -> Result<(), String> {
        self.mcp_client.discover_tools().await?;
        Ok(())
    }

    /// 调用工具 - 实现本地优先、缓存、重试和降级策略
    pub async fn call(&self, name: &str, args: Value) -> Result<Value, String> {
        // 1. 检查本地工具是否存在
        if let Some(tool) = self.local_tools.get(name) {
            // 如果配置为本地优先，直接调用本地工具
            if self.config.local_first {
                return tool.execute(args).await;
            }
        }

        // 2. 从对象池获取调用上下文
        let mut context = self.context_pool.get();
        context.cache_key = format!("{}:{}", name, serde_json::to_string(&args).unwrap_or_default());
        context.args = args.clone();

        // 3. 检查缓存
        {
            let cache = self.cache.read().await;
            if let Some(cached_result) = cache.get(&context.cache_key) {
                // 将上下文放回池中
                self.context_pool.put(context);
                return Ok(cached_result.clone());
            }
        }

        // 4. 检查MCP工具是否存在
        let mcp_tools = self.mcp_tools.read().await;
        if let Some(mcp_tool) = mcp_tools.get(name) {
            // 5. 调用MCP工具
            let result = self.call_mcp_tool(mcp_tool, context.args.clone()).await?;
            
            // 6. 缓存结果
            let mut cache = self.cache.write().await;
            let ttl = self.config.mcp_cache_ttl.unwrap_or(300); // 默认5分钟
            cache.insert(context.cache_key.clone(), result.clone());
            drop(cache); // 释放写锁
            
            // 将上下文放回池中
            self.context_pool.put(context);
            
            return Ok(result);
        }

        // 7. 如果MCP工具不存在，尝试调用MCP服务器（动态发现）
        let mcp_proxy = McpToolProxy {
            name: name.to_string(),
            description: format!("远程工具: {}", name),
            server_url: self.mcp_client.server_url.clone(),
        };

        let result = self.call_mcp_tool(&mcp_proxy, context.args.clone()).await?;
        
        // 8. 缓存结果
        let mut cache = self.cache.write().await;
        let ttl = self.config.mcp_cache_ttl.unwrap_or(300);
        cache.insert(context.cache_key.clone(), result.clone());
        drop(cache); // 释放写锁
        
        // 将上下文放回池中
        self.context_pool.put(context);
        
        Ok(result)
    }

    /// 调用MCP工具，支持重试机制
    async fn call_mcp_tool(&self, mcp_proxy: &McpToolProxy, args: Value) -> Result<Value, String> {
        let retry_count = self.config.mcp_retry_count.unwrap_or(3);
        let mut last_error = None;

        for attempt in 1..=retry_count {
            match self.mcp_client.call_tool(&mcp_proxy.name, args.clone()).await {
                Ok(result) => return Ok(result),
                Err(e) => {
                    last_error = Some(e.clone());
                    if attempt < retry_count {
                        // 简单的指数退避
                        tokio::time::sleep(tokio::time::Duration::from_millis(100 * attempt * attempt)).await;
                    }
                }
            }
        }

        // 如果所有重试都失败，返回最后一个错误
        Err(last_error.unwrap_or("MCP工具调用失败".to_string()))
    }

    /// 获取所有可用工具名称
    pub fn list_tools(&self) -> Vec<&str> {
        let mut tools: Vec<&str> = self.local_tools.keys().map(|k| k.as_str()).collect();
        let mcp_tools = self.mcp_tools.read().await;
        tools.extend(mcp_tools.keys().map(|k| k.as_str()));
        tools
    }

    /// 清除缓存
    pub async fn clear_cache(&self) {
        let mut cache = self.cache.write().await;
        cache.clear();
    }

    /// 刷新MCP工具列表
    pub async fn refresh_mcp_tools(&self) -> Result<(), String> {
        self.mcp_client.discover_tools().await?;
        Ok(())
    }

    /// 获取服务注册表
    pub fn get_service_registry(&self) -> &Arc<ServiceRegistry> {
        &self.service_registry
    }

    /// 获取对象池使用统计
    pub fn get_pool_stats(&self) -> (usize, usize) {
        (self.context_pool.len(), self.context_pool.capacity())
    }
