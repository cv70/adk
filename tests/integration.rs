//! 集成测试框架

use rust_agent::*;
use std::sync::Arc;
use tokio::sync::mpsc;
use tokio::time::{sleep, Duration};

#[tokio::test]
async fn test_agent_basic_functionality() {
    // 创建工具注册表
    let mut tools = ToolRegistry::new();
    tools.register(TextTool);
    tools.register(TimeTool);
    let tools = Arc::new(tools);
    
    // 创建通信通道
    let (tx, mut rx) = mpsc::channel(100);
    let channels = AgentChannel {
        input: rx,
        output: tx,
    };
    
    // 创建智能体
    let agent = Agent::new(AgentConfig::default(), tools, channels);
    
    // 启动智能体
    let agent_task = tokio::spawn(agent.run());
    
    // 发送测试输入
    agent.channels.input.send(AgentCommand::UserInput("你好".to_string())).await.unwrap();
    
    // 等待响应
    let response = agent.channels.output.recv().await.unwrap();
    assert!(response.content.contains("收到"));
    
    // 关闭智能体
    agent.channels.input.send(AgentCommand::Shutdown).await.unwrap();
    
    // 等待智能体退出
    agent_task.await.unwrap().unwrap();
}

#[tokio::test]
async fn test_react_planner() {
    let tools = Arc::new(ToolRegistry::new());
    let mut state = AgentState::default();
    let planner = ReActPlanner::new(tools.clone());
    
    let result = planner.plan(&mut state, "计算2+2").await;
    assert!(result.is_ok());
}

#[tokio::test]
async fn test_memory_manager() {
    let embedder = Arc::new(SimpleEmbedder {});
    let db = Arc::new(InMemoryVectorDB::new(embedder.clone()));
    let memory_manager = MemoryManager::new(db, embedder);
    
    // 存储记忆
    memory_manager.store("Rust是一种系统编程语言", HashMap::new()).await.unwrap();
    
    // 检索记忆
    let results = memory_manager.retrieve("系统编程语言", 5).await.unwrap();
    assert!(!results.is_empty());
}

#[tokio::test]
async fn test_chain_execution() {
    let tools = Arc::new(ToolRegistry::new());
    let factory = ChainFactory::new(tools.clone());
    
    let mut chain = Chain::new(tools.clone());
    chain.add_step(ChainStep {
        name: "test_step".to_string(),
        tool_name: "text_processor".to_string(),
        input_mapping: HashMap::from([("input".to_string(), "input".to_string()), ("operation".to_string(), "uppercase".to_string())]),
        output_key: Some("result".to_string()),
    });
    
    let mut state = AgentState::default();
    let result = chain.execute(&mut state, "hello world").await.unwrap();
    
    assert!(result.is_string());
}

#[tokio::test]
async fn test_multi_agent_system() {
    let config = AgentConfig::default();
    let mut system = MultiAgentSystem::new(config);
    
    // 创建两个智能体
    let mut tools1 = ToolRegistry::new();
    tools1.register(TextTool);
    let tools1 = Arc::new(tools1);
    
    let (tx1, rx1) = mpsc::channel(100);
    let channels1 = AgentChannel {
        input: rx1,
        output: tx1,
    };
    
    let agent1 = Agent::new(config.clone(), tools1.clone(), channels1);
    
    let mut tools2 = ToolRegistry::new();
    tools2.register(TimeTool);
    let tools2 = Arc::new(tools2);
    
    let (tx2, rx2) = mpsc::channel(100);
    let channels2 = AgentChannel {
        input: rx2,
        output: tx2,
    };
    
    let agent2 = Agent::new(config.clone(), tools2.clone(), channels2);
    
    system.add_agent(agent1);
    system.add_agent(agent2);
    
    // 启动系统
    let system_task = tokio::spawn(system.start());
    
    // 发送消息
    system.send_message("agent1", "agent2", "你好，agent2").await.unwrap();
    
    // 等待一段时间
    sleep(Duration::from_millis(100)).await;
    
    // 关闭系统
    system_task.abort();
}