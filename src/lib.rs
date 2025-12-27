//! ADK框架核心库
//!
//! 实现基于ADK/Eino设计理念的统一智能体接口、异步事件驱动和协作机制

pub mod agent;
pub mod state;
pub mod tools;
pub mod config;
pub mod planning;
pub mod memory;
pub mod chains;
pub mod mcp;
pub mod multi_agent;
pub mod llm;
pub mod graph;
pub mod utils;
pub mod plugin;
pub mod service;

pub use agent::{Agent, AgentEvent, AgentRunner, AgentFactory, AgentRunnerImpl, CheckpointStore, MemoryCheckpointStore};
pub use state::AgentState;
pub use tools::ToolRegistry;
pub use config::AgentConfig;
pub use planning::ReActPlanner;
pub use memory::{MemoryManager, Embedder, VectorDatabase, InMemoryVectorDB, SimpleEmbedder, MemoryEntry};
pub use chains::{Chain, ChainStep, ChainFactory};
pub use mcp::{McpClient, McpToolRegistrar};
pub use multi_agent::{MultiAgentSystem, MessageBus, AgentMessage};
pub use llm::{LLMModel, LlamaCpp, LLMManager, LLMConfig};
pub use graph::{WorkflowExecutor, WorkflowConfig, NodeConfig, NodeType, SkillManager, SkillComposer, WorkflowState, WorkflowEvent, EventType, WorkflowConfigLoader};
pub use utils::object_pool::ObjectPool;
pub use utils::service_container::{ServiceContainer, ServiceRegistry, ServiceContainerBuilder, WeakServiceContainer};
pub use plugin::{Plugin, PluginContext, PluginManager, PluginMetadata};
pub use service::{AgentService, AgentServiceDefinition, AgentServiceRegistry, AgentServiceOrchestrator, AgentServiceLifecycleManager, AgentServiceConfig, ServiceDefinition, LifecycleConfig, OrchestrationDefinition, OrchestrationStep, ServiceConfigLoader, AgentCommunicationProtocol, HttpProtocol, WebSocketProtocol, GrpcProtocol, CommunicationProtocolManager};

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::sync::mpsc;

    #[tokio::test]
    async fn test_agent_creation() {
        let (tx, mut rx) = mpsc::channel(100);
        let state = Arc::new(RwLock::new(AgentState::default()));
        let tools = Arc::new(ToolRegistry::new());
        
        let agent = Agent {
            state,
            tools,
            channels: AgentChannel {
                input: rx,
                output: tx,
            },
        };
        
        assert_eq!(agent.state.read().await.memory.len(), 0);
    }
}