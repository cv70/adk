//! 基于有向图的智能体工作流编排 - 类似LangGraph

use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use tokio::sync::RwLock;
use crate::agent::{Agent, AgentState, AgentCommand, AgentResponse};
use crate::tools::ToolRegistry;
use crate::state::AgentState;

/// 工作流节点类型
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub enum NodeType {
    Tool(String),      // 工具节点
    Skill(String),     // 技能节点
    Agent(String),     // 智能体节点
    Condition(String), // 条件节点
    Input,             // 输入节点
    Output,            // 输出节点
}

/// 工作流边
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Edge {
    pub from: String,
    pub to: String,
    pub condition: Option<String>, // 条件表达式
}

/// 工作流配置
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct WorkflowConfig {
    pub name: String,
    pub description: String,
    pub nodes: HashMap<String, NodeConfig>,
    pub edges: Vec<Edge>,
    pub input_node: String,
    pub output_node: String,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct NodeConfig {
    pub node_type: NodeType,
    pub config: Option<Value>,
    pub description: String,
}

/// 工作流执行状态
#[derive(Debug, Clone)]
pub struct WorkflowState {
    pub current_node: String,
    pub inputs: HashMap<String, Value>,
    pub outputs: HashMap<String, Value>,
    pub history: Vec<WorkflowEvent>,
}

#[derive(Debug, Clone)]
pub struct WorkflowEvent {
    pub node_id: String,
    pub event_type: EventType,
    pub timestamp: chrono::NaiveDateTime,
    pub data: Option<Value>,
}

#[derive(Debug, Clone)]
pub enum EventType {
    Start,
    Complete,
    Error,
    Skip,
}

/// 工作流执行器
pub struct WorkflowExecutor {
    pub config: WorkflowConfig,
    pub tools: Arc<ToolRegistry>,
    pub agents: HashMap<String, Arc<Agent>>,
}

impl WorkflowExecutor {
    pub fn new(config: WorkflowConfig, tools: Arc<ToolRegistry>) -> Self {
        Self {
            config,
            tools,
            agents: HashMap::new(),
        }
    }

    pub fn add_agent(&mut self, name: String, agent: Arc<Agent>) {
        self.agents.insert(name, agent);
    }

    pub async fn execute(&self, initial_input: Value) -> Result<Value, String> {
        let mut state = WorkflowState {
            current_node: self.config.input_node.clone(),
            inputs: HashMap::new(),
            outputs: HashMap::new(),
            history: vec![WorkflowEvent {
                node_id: self.config.input_node.clone(),
                event_type: EventType::Start,
                timestamp: chrono::Utc::now().naive_utc(),
                data: Some(initial_input.clone()),
            }],
        };

        // 初始化输入
        state.inputs.insert("input".to_string(), initial_input);

        // 执行工作流
        while let Some(node_id) = self.get_next_node(&state) {
            let node_config = self.config.nodes.get(&node_id)
                .ok_or_else(|| format!("节点不存在: {}", node_id))?;

            let result = self.execute_node(node_id, node_config, &state).await?;
            
            // 更新状态
            state.outputs.insert(node_id.clone(), result.clone());
            state.history.push(WorkflowEvent {
                node_id: node_id.clone(),
                event_type: EventType::Complete,
                timestamp: chrono::Utc::now().naive_utc(),
                data: Some(result.clone()),
            });
            
            state.current_node = node_id.clone();
        }

        // 返回输出
        Ok(state.outputs.get(&self.config.output_node)
            .cloned()
            .unwrap_or_else(|| Value::Null))
    }

    fn get_next_node(&self, state: &WorkflowState) -> Option<String> {
        // 查找当前节点的出边
        let edges = self.config.edges.iter()
            .filter(|edge| edge.from == state.current_node)
            .collect::<Vec<_>>();

        if edges.is_empty() {
            return None;
        }

        // 如果有多个出边，根据条件选择
        for edge in edges {
            if let Some(condition) = &edge.condition {
                // 简化条件评估：检查输出中是否存在特定值
                if self.evaluate_condition(condition, &state.outputs) {
                    return Some(edge.to.clone());
                }
            } else {
                // 无条件边，直接返回
                return Some(edge.to.clone());
            }
        }

        // 如果没有条件满足，返回第一个边
        edges.first().map(|e| e.to.clone())
    }

    fn evaluate_condition(&self, condition: &str, outputs: &HashMap<String, Value>) -> bool {
        // 简化条件评估：支持 "output_key == value" 格式
        if let Some((key, value)) = condition.split(" == ").collect::<Vec<_>>().as_slice() {
            if let Some(output_value) = outputs.get(key.trim()) {
                if let (Value::String(output_str), Value::String(target_str)) = (output_value, value.trim()) {
                    return output_str == target_str;
                }
            }
        }
        false
    }

    async fn execute_node(&self, node_id: &str, node_config: &NodeConfig, state: &WorkflowState) -> Result<Value, String> {
        match &node_config.node_type {
            NodeType::Tool(tool_name) => {
                let args = node_config.config.clone().unwrap_or_else(|| Value::Object(Default::default()));
                self.tools.call(tool_name, args).await
            },
            NodeType::Skill(skill_name) => {
                // 执行技能（技能是预定义的工作流）
                self.execute_skill(skill_name, state).await
            },
            NodeType::Agent(agent_name) => {
                if let Some(agent) = self.agents.get(agent_name) {
                    // 将当前状态作为输入
                    let input = serde_json::to_value(state.inputs.clone()).map_err(|e| e.to_string())?;
                    // 简化：直接调用智能体的process_input
                    // 实际应用中应通过通道通信
                    let response = agent.decide_action(&input.to_string()).await?;
                    Ok(Value::String(response.content))
                } else {
                    Err(format!("智能体未注册: {}", agent_name))
                }
            },
            NodeType::Condition(_) => {
                // 条件节点不执行，仅用于路由
                Ok(Value::Bool(true))
            },
            NodeType::Input => {
                // 输入节点返回初始输入
                Ok(state.inputs.get("input").cloned().unwrap_or(Value::Null))
            },
            NodeType::Output => {
                // 输出节点返回最终结果
                Ok(state.outputs.get(node_id).cloned().unwrap_or(Value::Null))
            },
        }
    }

    async fn execute_skill(&self, skill_name: &str, state: &WorkflowState) -> Result<Value, String> {
        // 简化实现：技能是预定义的工作流
        // 实际应用中应从配置中加载技能定义
        match skill_name {
            "search_and_summarize" => {
                // 模拟搜索和摘要技能
                let input = state.inputs.get("query").cloned().unwrap_or(Value::Null);
                Ok(Value::String(format!("搜索并摘要: {}", input)))
            },
            "research_and_write" => {
                // 模拟研究和写作技能
                let input = state.inputs.get("topic").cloned().unwrap_or(Value::Null);
                Ok(Value::String(format!("研究并撰写: {}", input)))
            },
            _ => Err(format!("技能未定义: {}", skill_name)),
        }
    }
}

/// 技能管理器
pub struct SkillManager {
    pub skills: HashMap<String, WorkflowConfig>,
}

impl SkillManager {
    pub fn new() -> Self {
        Self {
            skills: HashMap::new(),
        }
    }

    pub fn register_skill(&mut self, name: String, config: WorkflowConfig) {
        self.skills.insert(name, config);
    }

    pub fn get_skill(&self, name: &str) -> Option<&WorkflowConfig> {
        self.skills.get(name)
    }

    pub fn list_skills(&self) -> Vec<&str> {
        self.skills.keys().map(|k| k.as_str()).collect()
    }
}

/// 技能组合与继承
pub struct SkillComposer {
    pub skill_manager: SkillManager,
}

impl SkillComposer {
    pub fn new(skill_manager: SkillManager) -> Self {
        Self {
            skill_manager,
        }
    }

    pub fn compose_skill(&self, name: &str, base_skills: &[&str], additional_config: Option<Value>) -> Result<WorkflowConfig, String> {
        if base_skills.is_empty() {
            return Err("至少需要一个基础技能".to_string());
        }

        // 获取基础技能配置
        let mut base_configs: Vec<&WorkflowConfig> = Vec::new();
        for skill_name in base_skills {
            if let Some(config) = self.skill_manager.get_skill(skill_name) {
                base_configs.push(config);
            } else {
                return Err(format!("基础技能不存在: {}", skill_name));
            }
        }

        // 合并配置
        let mut merged_config = base_configs[0].clone();
        
        // 合并节点和边
        for base_config in base_configs.iter().skip(1) {
            for (node_id, node_config) in &base_config.nodes {
                if !merged_config.nodes.contains_key(node_id) {
                    merged_config.nodes.insert(node_id.clone(), node_config.clone());
                }
            }
            
            for edge in &base_config.edges {
                if !merged_config.edges.iter().any(|e| e.from == edge.from && e.to == edge.to) {
                    merged_config.edges.push(edge.clone());
                }
            }
        }

        // 应用额外配置
        if let Some(config) = additional_config {
            if let Some(node_configs) = config.get("nodes") {
                if let Some(node_configs_obj) = node_configs.as_object() {
                    for (node_id, node_config) in node_configs_obj {
                        if let Some(node_config_obj) = node_config.as_object() {
                            if let Some(node_type) = node_config_obj.get("node_type") {
                                if let Some(node_type_str) = node_type.as_str() {
                                    let node_type = match node_type_str {
                                        "tool" => NodeType::Tool(node_id.clone()),
                                        "skill" => NodeType::Skill(node_id.clone()),
                                        "agent" => NodeType::Agent(node_id.clone()),
                                        "condition" => NodeType::Condition(node_id.clone()),
                                        "input" => NodeType::Input,
                                        "output" => NodeType::Output,
                                        _ => return Err(format!("未知节点类型: {}", node_type_str)),
                                    };
                                    
                                    merged_config.nodes.insert(
                                        node_id.clone(),
                                        NodeConfig {
                                            node_type,
                                            config: node_config_obj.get("config").cloned(),
                                            description: node_config_obj.get("description")
                                                .and_then(|d| d.as_str())
                                                .map(|s| s.to_string())
                                                .unwrap_or_default(),
                                        }
                                    );
                                }
                            }
                        }
                    }
                }
            }
        }

        Ok(merged_config)
    }
}