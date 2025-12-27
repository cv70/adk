//! 工具链编排模块 - 类似LangChain的Chain实现

use serde_json::Value;
use std::collections::HashMap;
use std::sync::Arc;
use crate::tools::ToolRegistry;
use crate::state::AgentState;

/// 链式执行器：将多个工具按顺序串联执行
pub struct Chain {
    pub steps: Vec<ChainStep>,
    pub tools: Arc<ToolRegistry>,
}

#[derive(Debug, Clone)]
pub struct ChainStep {
    pub name: String,
    pub tool_name: String,
    pub input_mapping: HashMap<String, String>, // 从上一步输出映射到当前工具输入
    pub output_key: Option<String>, // 将工具输出存储到状态中的键
}

impl Chain {
    pub fn new(tools: Arc<ToolRegistry>) -> Self {
        Self {
            steps: Vec::new(),
            tools,
        }
    }

    pub fn add_step(&mut self, step: ChainStep) -> &mut Self {
        self.steps.push(step);
        self
    }

    pub async fn execute(&self, state: &mut AgentState, input: &str) -> Result<Value, String> {
        let mut current_input = serde_json::to_value(input).map_err(|e| e.to_string())?;
        
        for step in &self.steps {
            // 准备工具输入
            let tool_input = self.prepare_tool_input(&step, &current_input, state).await?;
            
            // 执行工具
            let tool_result = self.tools.call(&step.tool_name, tool_input).await.map_err(|e| e.to_string())?;
            
            // 存储输出
            if let Some(output_key) = &step.output_key {
                state.add_memory(output_key.clone(), tool_result.clone());
            }
            
            // 更新当前输入为工具输出，用于下一步
            current_input = tool_result;
        }
        
        Ok(current_input)
    }

    async fn prepare_tool_input(&self, step: &ChainStep, current_input: &Value, state: &AgentState) -> Result<Value, String> {
        let mut tool_input = serde_json::Map::new();
        
        for (tool_param, source) in &step.input_mapping {
            let value = match source.as_str() {
                "input" => current_input.clone(),
                "state" => {
                    // 从状态中获取所有记忆
                    let mut memory_map = serde_json::Map::new();
                    for (key, value) in &state.memory {
                        memory_map.insert(key.clone(), value.clone());
                    }
                    Value::Object(memory_map)
                }
                _ => {
                    // 尝试从状态中获取特定键
                    if let Some(value) = state.get_memory(source) {
                        value.clone()
                    } else {
                        Value::Null
                    }
                }
            };
            
            tool_input.insert(tool_param.clone(), value);
        }
        
        Ok(Value::Object(tool_input))
    }
}

/// 链式执行器工厂
pub struct ChainFactory {
    pub tools: Arc<ToolRegistry>,
}

impl ChainFactory {
    pub fn new(tools: Arc<ToolRegistry>) -> Self {
        Self { tools }
    }

    pub fn create_search_chain(&self) -> Chain {
        let mut chain = Chain::new(self.tools.clone());
        
        chain.add_step(ChainStep {
            name: "parse_query".to_string(),
            tool_name: "text_processor".to_string(),
            input_mapping: HashMap::from([("input".to_string(), "input".to_string()), ("operation".to_string(), "trim".to_string())]),
            output_key: Some("parsed_query".to_string()),
        })
        .add_step(ChainStep {
            name: "search_web".to_string(),
            tool_name: "web_search".to_string(),
            input_mapping: HashMap::from([("query".to_string(), "parsed_query".to_string())]),
            output_key: Some("search_results".to_string()),
        })
        .add_step(ChainStep {
            name: "summarize".to_string(),
            tool_name: "text_processor".to_string(),
            input_mapping: HashMap::from([("input".to_string(), "search_results".to_string()), ("operation".to_string(), "uppercase".to_string())]),
            output_key: Some("summary".to_string()),
        });
        
        chain
    }
}