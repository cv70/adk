//! 插件系统实现

use std::path::Path;
use std::fs;
use std::sync::Arc;
use std::collections::HashMap;
use serde::{Deserialize, Serialize};
use crate::utils::service_container::{ServiceContainer, ServiceRegistry};

/// 插件接口
pub trait Plugin: Send + Sync {
    /// 插件名称
    fn name(&self) -> &str;
    
    /// 插件版本
    fn version(&self) -> &str;
    
    /// 插件描述
    fn description(&self) -> &str;
    
    /// 初始化插件
    fn init(&self, context: &PluginContext) -> Result<(), String>;
    
    /// 关闭插件
    fn shutdown(&self) -> Result<(), String>;
}

/// 插件上下文
pub struct PluginContext {
    pub service_container: Arc<ServiceRegistry>,
    pub config: Arc<serde_json::Value>,
}

/// 插件元数据
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginMetadata {
    pub name: String,
    pub version: String,
    pub description: String,
    pub author: String,
    pub dependencies: Vec<String>,
}

/// 插件管理器
pub struct PluginManager {
    plugins: HashMap<String, Box<dyn Plugin>>,
    plugin_paths: Vec<String>,
    metadata: HashMap<String, PluginMetadata>,
}

impl PluginManager {
    /// 创建新的插件管理器
    pub fn new() -> Self {
        Self {
            plugins: HashMap::new(),
            plugin_paths: vec![
                "plugins".to_string(),
                "target/plugins".to_string(),
                "./plugins".to_string(),
            ],
            metadata: HashMap::new(),
        }
    }
    
    /// 添加插件搜索路径
    pub fn add_plugin_path(&mut self, path: String) {
        self.plugin_paths.push(path);
    }
    
    /// 加载所有插件
    pub fn load_all_plugins(&mut self) -> Result<(), String> {
        for path in &self.plugin_paths {
            if let Err(e) = self.load_plugins_from_path(path) {
                eprintln!("加载插件路径 {} 失败: {}", path, e);
            }
        }
        Ok(())
    }
    
    /// 从指定路径加载插件
    fn load_plugins_from_path(&mut self, path: &str) -> Result<(), String> {
        let path = Path::new(path);
        if !path.exists() {
            return Ok(());
        }
        
        if !path.is_dir() {
            return Err(format!("插件路径不是目录: {}", path.display()));
        }
        
        for entry in fs::read_dir(path).map_err(|e| format!("读取目录失败: {}", e))? {
            let entry = entry.map_err(|e| format!("读取目录项失败: {}", e))?;
            let file_path = entry.path();
            
            if file_path.is_file() && file_path.extension().map_or(false, |e| e == "so" || e == "dylib") {
                self.load_plugin_from_file(&file_path)?;
            }
        }
        
        Ok(())
    }
    
    /// 从文件加载插件（简化版：实际应用中需要动态加载）
    fn load_plugin_from_file(&mut self, file_path: &Path) -> Result<(), String> {
        // 在实际应用中，这里会使用动态链接库加载
        // 由于Rust的动态加载复杂，这里使用模拟插件
        let plugin_name = file_path.file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("unknown");
        
        // 创建一个模拟插件
        let plugin = MockPlugin {
            name: plugin_name.to_string(),
            version: "1.0.0".to_string(),
            description: "模拟插件".to_string(),
            author: "Rust Agent".to_string(),
        };
        
        self.plugins.insert(plugin_name.to_string(), Box::new(plugin));
        Ok(())
    }
    
    /// 注册插件
    pub fn register_plugin<P: Plugin + 'static>(&mut self, plugin: P) {
        let name = plugin.name().to_string();
        self.plugins.insert(name.clone(), Box::new(plugin));
        
        // 记录元数据
        self.metadata.insert(
            name.clone(),
            PluginMetadata {
                name: name.clone(),
                version: plugin.version().to_string(),
                description: plugin.description().to_string(),
                author: "unknown".to_string(),
                dependencies: vec![],
            },
        );
    }
    
    /// 获取插件
    pub fn get_plugin(&self, name: &str) -> Option<&dyn Plugin> {
        self.plugins.get(name).map(|p| p.as_ref())
    }
    
    /// 获取所有插件名称
    pub fn list_plugins(&self) -> Vec<&str> {
        self.plugins.keys().map(|k| k.as_str()).collect()
    }
    
    /// 获取插件元数据
    pub fn get_plugin_metadata(&self, name: &str) -> Option<&PluginMetadata> {
        self.metadata.get(name)
    }
    
    /// 初始化所有插件
    pub fn init_all_plugins(&self, context: &PluginContext) -> Result<(), String> {
        for (name, plugin) in &self.plugins {
            println!("初始化插件: {}", name);
            plugin.init(context)?;
        }
        Ok(())
    }
    
    /// 关闭所有插件
    pub fn shutdown_all_plugins(&self) -> Result<(), String> {
        for (name, plugin) in &self.plugins {
            println!("关闭插件: {}", name);
            plugin.shutdown()?;
        }
        Ok(())
    }
}

/// 模拟插件实现
struct MockPlugin {
    name: String,
    version: String,
    description: String,
    author: String,
}

impl Plugin for MockPlugin {
    fn name(&self) -> &str {
        &self.name
    }
    
    fn version(&self) -> &str {
        &self.version
    }
    
    fn description(&self) -> &str {
        &self.description
    }
    
    fn init(&self, _context: &PluginContext) -> Result<(), String> {
        println!("插件 {} 已初始化", self.name);
        Ok(())
    }
    
    fn shutdown(&self) -> Result<(), String> {
        println!("插件 {} 已关闭", self.name);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    
    #[test]
    fn test_plugin_manager_basic() {
        let mut manager = PluginManager::new();
        
        // 注册模拟插件
        let plugin = MockPlugin {
            name: "test_plugin".to_string(),
            version: "1.0.0".to_string(),
            description: "测试插件".to_string(),
            author: "test".to_string(),
        };
        
        manager.register_plugin(plugin);
        
        // 验证插件
        assert_eq!(manager.list_plugins().len(), 1);
        assert!(manager.get_plugin("test_plugin").is_some());
    }
}