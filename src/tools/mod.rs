//! 工具注册与调用模块

use serde_json::Value;
use std::collections::HashMap;
use std::sync::Arc;

pub trait Tool: Send + Sync {
    fn name(&self) -> &str;
    fn description(&self) -> &str;
    async fn execute(&self, args: Value) -> Result<Value, String>;
}

pub struct ToolRegistry {
    tools: HashMap<String, Box<dyn Tool>>,
}

impl ToolRegistry {
    pub fn new() -> Self {
        Self {
            tools: HashMap::new(),
        }
    }

    pub fn register<T: Tool + 'static>(&mut self, tool: T) {
        self.tools.insert(tool.name().to_string(), Box::new(tool));
    }

    pub async fn call(&self, name: &str, args: Value) -> Result<Value, String> {
        if let Some(tool) = self.tools.get(name) {
            tool.execute(args).await
        } else {
            Err(format!("工具 '{}' 未注册", name))
        }
    }

    pub fn list_tools(&self) -> Vec<&str> {
        self.tools.keys().map(|k| k.as_str()).collect()
    }
}

// 示例工具：文本处理工具
pub struct TextTool;

impl Tool for TextTool {
    fn name(&self) -> &str {
        "text_processor"
    }

    fn description(&self) -> &str {
        "处理文本输入，如转换大小写、去除空格等"
    }

    async fn execute(&self, args: Value) -> Result<Value, String> {
        match args {
            Value::Object(map) => {
                if let Some(input) = map.get("input").and_then(|v| v.as_str()) {
                    let operation = map.get("operation")
                        .and_then(|v| v.as_str())
                        .unwrap_or("uppercase");
                    
                    let result = match operation {
                        "uppercase" => input.to_uppercase(),
                        "lowercase" => input.to_lowercase(),
                        "trim" => input.trim().to_string(),
                        _ => return Err(format!("不支持的操作: {}", operation)),
                    };
                    
                    Ok(Value::String(result))
                } else {
                    Err("缺少 'input' 参数".to_string())
                }
            }
            _ => Err("参数必须是JSON对象".to_string()),
        }
    }
}

// 示例工具：时间工具
pub struct TimeTool;

impl Tool for TimeTool {
    fn name(&self) -> &str {
        "get_time"
    }

    fn description(&self) -> &str {
        "获取当前时间"
    }

    async fn execute(&self, _args: Value) -> Result<Value, String> {
        let now = chrono::Utc::now();
        Ok(serde_json::to_value(now.to_rfc3339()).map_err(|e| e.to_string())?)
    }
}