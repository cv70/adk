//! 图工作流测试

use super::*;
use std::sync::Arc;

#[tokio::test]
async fn test_workflow_execution() {
    // 创建工具注册表
    let mut tools = ToolRegistry::new();
    tools.register(TextTool);
    let tools = Arc::new(tools);
    
    // 创建工作流配置
    let config = WorkflowConfig {
        name: "test_workflow".to_string(),
        description: "测试工作流".to_string(),
        nodes: HashMap::from([
            ("input".to_string(), NodeConfig {
                node_type: NodeType::Input,
                config: None,
                description: "输入节点".to_string(),
            }),
            ("tool_node".to_string(), NodeConfig {
                node_type: NodeType::Tool("text_processor".to_string()),
                config: Some(serde_json::json!({
                    "input": "input",
                    "operation": "uppercase"
                })),
                description: "文本处理工具".to_string(),
            }),
            ("output".to_string(), NodeConfig {
                node_type: NodeType::Output,
                config: None,
                description: "输出节点".to_string(),
            }),
        ]),
        edges: vec![
            Edge {
                from: "input".to_string(),
                to: "tool_node".to_string(),
                condition: None,
            },
            Edge {
                from: "tool_node".to_string(),
                to: "output".to_string(),
                condition: None,
            },
        ],
        input_node: "input".to_string(),
        output_node: "output".to_string(),
    };
    
    // 创建执行器
    let mut executor = WorkflowExecutor::new(config, tools);
    
    // 执行工作流
    let result = executor.execute(serde_json::json!("hello world")).await.unwrap();
    
    // 验证结果
    assert_eq!(result, serde_json::json!("HELLO WORLD"));
}

#[tokio::test]
async fn test_skill_manager() {
    let mut skill_manager = SkillManager::new();
    
    // 注册技能
    let skill_config = WorkflowConfig {
        name: "search_skill".to_string(),
        description: "搜索技能".to_string(),
        nodes: HashMap::from([
            ("input".to_string(), NodeConfig {
                node_type: NodeType::Input,
                config: None,
                description: "输入".to_string(),
            }),
            ("search".to_string(), NodeConfig {
                node_type: NodeType::Tool("web_search".to_string()),
                config: Some(serde_json::json!({
                    "query": "input"
                })),
                description: "搜索".to_string(),
            }),
            ("output".to_string(), NodeConfig {
                node_type: NodeType::Output,
                config: None,
                description: "输出".to_string(),
            }),
        ]),
        edges: vec![
            Edge {
                from: "input".to_string(),
                to: "search".to_string(),
                condition: None,
            },
            Edge {
                from: "search".to_string(),
                to: "output".to_string(),
                condition: None,
            },
        ],
        input_node: "input".to_string(),
        output_node: "output".to_string(),
    };
    
    skill_manager.register_skill("search".to_string(), skill_config);
    
    assert!(skill_manager.get_skill("search").is_some());
    assert_eq!(skill_manager.list_skills().len(), 1);
}

#[tokio::test]
async fn test_skill_composition() {
    let mut skill_manager = SkillManager::new();
    
    // 注册基础技能
    let base_skill1 = WorkflowConfig {
        name: "base1".to_string(),
        description: "基础技能1".to_string(),
        nodes: HashMap::from([
            ("input".to_string(), NodeConfig {
                node_type: NodeType::Input,
                config: None,
                description: "输入".to_string(),
            }),
            ("step1".to_string(), NodeConfig {
                node_type: NodeType::Tool("text_processor".to_string()),
                config: Some(serde_json::json!({
                    "input": "input",
                    "operation": "uppercase"
                })),
                description: "步骤1".to_string(),
            }),
            ("output".to_string(), NodeConfig {
                node_type: NodeType::Output,
                config: None,
                description: "输出".to_string(),
            }),
        ]),
        edges: vec![
            Edge {
                from: "input".to_string(),
                to: "step1".to_string(),
                condition: None,
            },
            Edge {
                from: "step1".to_string(),
                to: "output".to_string(),
                condition: None,
            },
        ],
        input_node: "input".to_string(),
        output_node: "output".to_string(),
    };
    
    let base_skill2 = WorkflowConfig {
        name: "base2".to_string(),
        description: "基础技能2".to_string(),
        nodes: HashMap::from([
            ("input".to_string(), NodeConfig {
                node_type: NodeType::Input,
                config: None,
                description: "输入".to_string(),
            }),
            ("step2".to_string(), NodeConfig {
                node_type: NodeType::Tool("text_processor".to_string()),
                config: Some(serde_json::json!({
                    "input": "input",
                    "operation": "trim"
                })),
                description: "步骤2".to_string(),
            }),
            ("output".to_string(), NodeConfig {
                node_type: NodeType::Output,
                config: None,
                description: "输出".to_string(),
            }),
        ]),
        edges: vec![
            Edge {
                from: "input".to_string(),
                to: "step2".to_string(),
                condition: None,
            },
            Edge {
                from: "step2".to_string(),
                to: "output".to_string(),
                condition: None,
            },
        ],
        input_node: "input".to_string(),
        output_node: "output".to_string(),
    };
    
    skill_manager.register_skill("base1".to_string(), base_skill1);
    skill_manager.register_skill("base2".to_string(), base_skill2);
    
    // 组合技能
    let composer = SkillComposer::new(skill_manager);
    let composed_config = composer.compose_skill(
        "composed_skill", 
        &["base1", "base2"], 
        Some(serde_json::json!({
            "nodes": {
                "custom_node": {
                    "node_type": "tool",
                    "config": {
                        "input": "input",
                        "operation": "lowercase"
                    },
                    "description": "自定义节点"
                }
            }
        }))
    ).unwrap();
    
    // 验证组合结果
    assert_eq!(composed_config.nodes.len(), 7); // 2个基础技能各3个节点 + 1个自定义节点
    assert!(composed_config.nodes.contains_key("custom_node"));
}