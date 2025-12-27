//! 工作流配置加载器 - 支持JSON/YAML动态加载

use std::path::Path;
use std::fs;
use serde::{Deserialize, Serialize};
use serde_json;
use std::collections::HashMap;

/// 工作流配置加载器
pub struct WorkflowConfigLoader {
    pub search_paths: Vec<String>,
}

impl WorkflowConfigLoader {
    pub fn new() -> Self {
        Self {
            search_paths: vec![
                "workflows".to_string(),
                "config/workflows".to_string(),
                "./".to_string(),
            ],
        }
    }

    pub fn add_search_path(&mut self, path: String) {
        self.search_paths.push(path);
    }

    /// 从文件加载工作流配置
    pub fn load_from_file<P: AsRef<Path>>(&self, file_path: P) -> Result<WorkflowConfig, String> {
        let file_path = file_path.as_ref();
        
        if !file_path.exists() {
            return Err(format!("文件不存在: {}", file_path.display()));
        }
        
        let content = fs::read_to_string(file_path)
            .map_err(|e| format!("读取文件失败: {}", e))?;
        
        self.parse_config(&content, file_path.extension().and_then(|e| e.to_str()))
    }

    /// 从字符串加载工作流配置（自动检测格式）
    pub fn load_from_string(&self, content: &str) -> Result<WorkflowConfig, String> {
        self.parse_config(content, None)
    }

    /// 在搜索路径中查找并加载工作流配置
    pub fn find_and_load(&self, name: &str) -> Result<WorkflowConfig, String> {
        let extensions = ["json", "yaml", "yml"];
        
        for search_path in &self.search_paths {
            for ext in &extensions {
                let path = format!("{}/{}.{}", search_path, name, ext);
                if Path::new(&path).exists() {
                    return self.load_from_file(path);
                }
            }
        }
        
        Err(format!("在搜索路径中未找到工作流配置: {}", name))
    }

    /// 解析配置内容
    fn parse_config(&self, content: &str, extension: Option<&str>) -> Result<WorkflowConfig, String> {
        match extension {
            Some("json") | None if content.trim().starts_with('{') => {
                // JSON格式
                let config: WorkflowConfig = serde_json::from_str(content)
                    .map_err(|e| format!("JSON解析失败: {}", e))?;
                Ok(config)
            },
            Some("yaml") | Some("yml") | None => {
                // YAML格式
                let config: WorkflowConfig = serde_yaml::from_str(content)
                    .map_err(|e| format!("YAML解析失败: {}", e))?;
                Ok(config)
            },
            _ => Err("不支持的文件格式。请使用.json、.yaml或.yml扩展名".to_string()),
        }
    }

    /// 加载所有工作流配置
    pub fn load_all(&self) -> Result<HashMap<String, WorkflowConfig>, String> {
        let mut configs = HashMap::new();
        
        for search_path in &self.search_paths {
            let path = Path::new(search_path);
            if path.exists() && path.is_dir() {
                for entry in fs::read_dir(path)
                    .map_err(|e| format!("读取目录失败: {}", e))?
                {
                    let entry = entry.map_err(|e| format!("读取目录项失败: {}", e))?;
                    let file_path = entry.path();
                    
                    if file_path.is_file() {
                        let extension = file_path.extension()
                            .and_then(|e| e.to_str())
                            .unwrap_or("");
                        
                        if ["json", "yaml", "yml"].contains(&extension) {
                            let file_name = file_path.file_stem()
                                .and_then(|s| s.to_str())
                                .unwrap_or("");
                            
                            if !file_name.is_empty() {
                                match self.load_from_file(&file_path) {
                                    Ok(config) => {
                                        configs.insert(file_name.to_string(), config);
                                    },
                                    Err(e) => {
                                        eprintln!("加载工作流 {} 失败: {}", file_name, e);
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        
        Ok(configs)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkflowConfig {
    pub name: String,
    pub description: String,
    pub nodes: HashMap<String, NodeConfig>,
    pub edges: Vec<Edge>,
    pub input_node: String,
    pub output_node: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NodeConfig {
    pub node_type: NodeType,
    pub config: Option<serde_json::Value>,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Edge {
    pub from: String,
    pub to: String,
    pub condition: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum NodeType {
    Tool(String),
    Skill(String),
    Agent(String),
    Condition(String),
    Input,
    Output,
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_json_config_parsing() {
        let json_content = r#"
        {
            "name": "test_workflow",
            "description": "测试工作流",
            "nodes": {
                "input": {
                    "node_type": "Input",
                    "description": "输入节点"
                },
                "tool_node": {
                    "node_type": "Tool",
                    "config": {
                        "input": "input",
                        "operation": "uppercase"
                    },
                    "description": "文本处理工具"
                },
                "output": {
                    "node_type": "Output",
                    "description": "输出节点"
                }
            },
            "edges": [
                {
                    "from": "input",
                    "to": "tool_node"
                },
                {
                    "from": "tool_node",
                    "to": "output"
                }
            ],
            "input_node": "input",
            "output_node": "output"
        }
        "#;
        
        let loader = WorkflowConfigLoader::new();
        let config = loader.parse_config(json_content, Some("json")).unwrap();
        
        assert_eq!(config.name, "test_workflow");
        assert_eq!(config.nodes.len(), 3);
    }
    
    #[test]
    fn test_yaml_config_parsing() {
        let yaml_content = r#"
        name: test_workflow
        description: 测试工作流
        nodes:
          input:
            node_type: Input
            description: 输入节点
          tool_node:
            node_type: Tool
            config:
              input: input
              operation: uppercase
            description: 文本处理工具
          output:
            node_type: Output
            description: 输出节点
        edges:
          - from: input
            to: tool_node
          - from: tool_node
            to: output
        input_node: input
        output_node: output
        "#;
        
        let loader = WorkflowConfigLoader::new();
        let config = loader.parse_config(yaml_content, Some("yaml")).unwrap();
        
        assert_eq!(config.name, "test_workflow");
        assert_eq!(config.nodes.len(), 3);
    }
}