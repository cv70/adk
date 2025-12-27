//! 智能体规划模块 - 实现ReAct模式

use serde_json::Value;
use std::collections::HashMap;
use crate::state::AgentState;
use crate::tools::ToolRegistry;

/// ReAct规划器：结合推理（Reasoning）和行动（Action）的决策机制
pub struct ReActPlanner {
    pub tools: Arc<ToolRegistry>,
}

impl ReActPlanner {
    pub fn new(tools: Arc<ToolRegistry>) -> Self {
        Self { tools }
    }

    /// 执行ReAct循环：思考-行动-观察-重复
    pub async fn plan(&self, state: &mut AgentState, input: &str) -> Result<String, String> {
        let mut thoughts = vec![];
        let mut max_steps = 5; // 最大步骤限制
        let mut step = 0;

        while step < max_steps {
            step += 1;

            // 1. 思考（Reasoning）：分析当前状态和目标
            let reasoning = self.generate_reasoning(state, input, &thoughts).await?;
            thoughts.push(format!("思考 {}: {}", step, reasoning));

            // 2. 决策（Decision）：决定是否结束或调用工具
            let action = self.decide_action(&reasoning, state).await?;
            
            if let Some(tool_call) = action {
                // 3. 行动（Action）：调用工具
                let tool_result = self.tools.call(&tool_call.name, tool_call.args).await.map_err(|e| e.to_string())?;
                let observation = format!("行动 {}: 调用工具 {}，结果: {}", step, tool_call.name, serde_json::to_string(&tool_result).unwrap_or_default());
                thoughts.push(observation);

                // 4. 观察（Observation）：更新状态
                state.add_memory(format!("tool_result_{}", step), tool_result);
            } else {
                // 没有更多行动，结束规划
                break;
            }
        }

        // 生成最终响应
        let final_response = self.generate_final_response(state, &thoughts).await?;
        Ok(final_response)
    }

    async fn generate_reasoning(&self, state: &AgentState, input: &str, previous_thoughts: &[String]) -> Result<String, String> {
        // 简化版：基于当前状态生成推理
        let memory_summary = state.memory.keys().map(|k| k.clone()).collect::<Vec<_>>().join(", ");
        let context_summary = state.context.keys().map(|k| format!("{}: {}", k, state.context.get(k).unwrap_or(&"".to_string()))).collect::<Vec<_>>().join(", ");
        
        Ok(format!(
            "输入: {}\n当前记忆: {}\n上下文: {}\n之前思考: {}",
            input,
            if memory_summary.is_empty() { "无".to_string() } else { memory_summary },
            if context_summary.is_empty() { "无".to_string() } else { context_summary },
            if previous_thoughts.is_empty() { "无".to_string() } else { previous_thoughts.join("\n") }
        ))
    }

    async fn decide_action(&self, reasoning: &str, state: &AgentState) -> Result<Option<ToolCall>, String> {
        // 简化决策逻辑：如果输入包含"搜索"，则调用搜索工具
        if reasoning.contains("搜索") && self.tools.list_tools().contains(&"search") {
            return Ok(Some(ToolCall {
                name: "search".to_string(),
                args: serde_json::to_value(reasoning).map_err(|e| e.to_string())?,
            }));
        }

        // 如果输入包含"计算"，则调用计算器工具
        if reasoning.contains("计算") && self.tools.list_tools().contains(&"calculator") {
            return Ok(Some(ToolCall {
                name: "calculator".to_string(),
                args: serde_json::to_value(reasoning).map_err(|e| e.to_string())?,
            }));
        }

        // 否则，没有更多行动
        Ok(None)
    }

    async fn generate_final_response(&self, state: &AgentState, thoughts: &[String]) -> Result<String, String> {
        let final_thoughts = thoughts.join("\n");
        Ok(format!(
            "基于以下思考过程，我得出结论：\n{}\n\n最终响应：已完成任务。",
            final_thoughts
        ))
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ToolCall {
    pub name: String,
    pub args: Value,
}