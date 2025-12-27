# ADK架构设计文档

## 1. 架构设计理念

本系统构建一套完整的智能体开发体系，让开发者能够像搭建乐高积木一样构建复杂的智能体系统。核心理念是"简单的事情简单做，复杂的事情也能做"，通过统一的抽象接口、灵活的组合模式和强大的协作机制，将复杂的AI应用拆解为独立、可组合的智能体单元。

### 1.1 核心设计原则

1. **统一接口**：所有智能体遵循相同的`Agent`接口，实现"一个接口，多种实现"
2. **异步事件驱动**：通过`AgentEvent`流实现非阻塞的实时响应和执行追踪
3. **协作机制**：支持共享会话、中断恢复等复杂协作模式
4. **可审计性**：完整记录智能体的思考过程和执行轨迹
5. **可恢复性**：支持运行时中断和从断点恢复

### 1.2 设计哲学对比

| 传统架构   | ADK架构          |
|------------|------------------|
| 阻塞式调用 | 异步事件流       |
| 隐式状态   | 显式会话管理     |
| 单次执行   | 可中断/可恢复    |
| 黑盒执行   | 可观察的执行过程 |
| 硬编码逻辑 | 声明式配置       |
| 单体智能体 | 服务化智能体     |
| 隐式配置   | 声明式配置       |
| 硬编码依赖 | 服务注册与发现   |
| 手动管理   | 自动化生命周期   |

## 2. 核心组件设计

### 2.1 智能体统一接口

```rust
pub trait Agent: Send + Sync {
    fn name(&self) -> &str;
    fn description(&self) -> &str;
    fn run(&self, input: &str) -> AgentRunner;
}
```

- **统一性**：所有智能体都必须实现相同的三个方法
- **简洁性**：接口极度简化，降低学习成本
- **扩展性**：通过`AgentRunner`返回事件流，支持复杂行为

### 2.2 异步事件驱动架构

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum AgentEvent {
    Reply { content: String, metadata: Option<Value> },
    ToolCall { name: String, args: Value, id: String },
    ToolResult { id: String, result: Value, error: Option<String> },
    StateUpdate { key: String, value: Value },
    Interrupt { reason: String, data: Option<Value> },
    Done,
}
```

**事件类型说明**：
- `Reply`：智能体的直接回复
- `ToolCall`：智能体计划调用的工具
- `ToolResult`：工具调用的结果
- `StateUpdate`：智能体内部状态的更新
- `Interrupt`：智能体主动请求中断
- `Done`：智能体执行完成

**优势**：
- **实时响应**：用户可立即看到智能体的思考过程
- **追踪执行**：完整记录执行轨迹，便于调试和审计
- **自动流程控制**：框架自动处理中断、跳转、退出

### 2.3 智能体运行器

```rust
pub struct AgentRunner {
    pub events: mpsc::Receiver<AgentEvent>,
    pub state: Arc<RwLock<AgentState>>,
    pub config: AgentConfig,
}

impl AgentRunner {
    pub async fn next(&mut self) -> Option<AgentEvent> { ... }
    pub async fn is_done(&self) -> bool { ... }
    pub async fn interrupt(&self, reason: &str, data: Option<Value>) -> Result<(), String> { ... }
    pub async fn resume(&self, input: &str) -> Result<(), String> { ... }
}
```

**核心功能**：
- `next()`：获取下一个事件，实现异步迭代
- `is_done()`：检查执行是否完成
- `interrupt()`：主动中断执行
- `resume()`：从断点恢复执行

### 2.4 检查点存储与中断恢复

```rust
pub trait CheckpointStore: Send + Sync {
    async fn save(&self, agent_id: &str, state: &AgentState) -> Result<(), String>;
    async fn load(&self, agent_id: &str) -> Result<AgentState, String>;
    async fn delete(&self, agent_id: &str) -> Result<(), String>;
}

pub struct MemoryCheckpointStore {
    store: Arc<RwLock<HashMap<String, AgentState>>>,
}
```

**中断恢复流程**：
1. 智能体通过`AgentEvent::Interrupt`请求中断
2. 运行器调用`CheckpointStore::save`保存当前状态
3. 用户/系统决定何时恢复
4. 调用`AgentRunner::resume`从断点恢复执行

### 2.5 共享会话管理

```rust
pub struct AgentRunnerImpl {
    pub agent: Arc<dyn Agent>,
    pub checkpoint_store: Arc<dyn CheckpointStore>,
    pub session: Arc<RwLock<HashMap<String, Value>>>,
}

impl AgentRunnerImpl {
    pub async fn set_session_var(&self, key: &str, value: Value) -> Result<(), String> { ... }
    pub async fn get_session_var(&self, key: &str) -> Option<Value> { ... }
    pub async fn clear_session(&self) -> Result<(), String> { ... }
}
```

**会话管理优势**：
- **跨Agent数据共享**：多个智能体可访问相同的会话数据
- **状态持久化**：会话数据可与检查点一起保存
- **灵活的数据结构**：支持任意JSON数据

## 3. 架构优势

### 3.1 少写胶水代码

- **统一接口**：所有智能体使用相同的`Agent`接口，无需为不同智能体编写适配器
- **事件流**：通过`AgentEvent`流统一处理所有输出，无需为不同类型的输出编写不同的处理逻辑
- **自动流程控制**：框架自动处理中断、跳转、退出，开发者只需关注业务逻辑

### 3.2 快速编排

```rust
// 声明式编排示例
let agent1 = factory.create_agent("search_agent", "搜索智能体", config1);
let agent2 = factory.create_agent("summary_agent", "摘要智能体", config2);

let runner1 = agent1.run("如何学习Rust");
let mut runner2 = agent2.run("");

// 串联执行
while let Some(event) = runner1.next().await {
    match event {
        AgentEvent::ToolResult { id, result, .. } => {
            // 将搜索结果作为摘要智能体的输入
            runner2 = agent2.run(&result.to_string());
        }
        AgentEvent::Done => break,
        _ => {}
    }
}
```

### 3.3 更可控

| 特性 | 实现方式 |
|------|----------|
| **可中断** | `AgentEvent::Interrupt` + `CheckpointStore` |
| **可恢复** | `AgentRunner::resume()` + 检查点加载 |
| **可审计** | 完整的`AgentEvent`流记录 |
| **可观察** | 实时事件流，可监控每个步骤 |

### 3.4 开发者友好

- **新手友好**：简单的`Agent`接口，快速上手
- **专家友好**：完整的事件流和检查点机制，支持复杂场景
- **调试友好**：每个步骤都有明确的事件记录
- **测试友好**：事件流可轻松模拟和验证

## 4. 使用示例

### 4.1 基础使用

```rust
use adk::*;

// 创建工具注册表
let tools = Arc::new(ToolRegistry::new());
tools.register(TextTool);
tools.register(TimeTool);

// 创建智能体工厂
let factory = AgentFactory::new(tools);

// 创建智能体
let agent = factory.create_agent(
    "hello_agent", 
    "一个简单的问候智能体", 
    AgentConfig::default()
);

// 执行智能体
let mut runner = agent.run("你好");

// 处理事件流
while let Some(event) = runner.next().await {
    match event {
        AgentEvent::Reply { content, .. } => {
            println!("智能体: {}", content);
        }
        AgentEvent::Done => {
            println!("执行完成");
            break;
        }
        _ => {}
    }
}
```

### 4.2 中断与恢复

```rust
// 执行一个可能需要长时间运行的智能体
let mut runner = agent.run("分析大量数据");

// 在某个时刻决定中断
tokio::spawn(async move {
    tokio::time::sleep(tokio::time::Duration::from_secs(5)).await;
    runner.interrupt("用户取消".to_string(), None).await.unwrap();
});

// 5秒后恢复执行
let restored_runner = runner.resume("继续分析").await.unwrap();
```

### 4.3 多智能体协作

```rust
// 创建两个智能体
let search_agent = factory.create_agent("search_agent", "搜索智能体", config1);
let summary_agent = factory.create_agent("summary_agent", "摘要智能体", config2);

// 创建共享会话
let session = Arc::new(RwLock::new(HashMap::new()));

// 创建运行器
let runner1 = search_agent.run("Rust编程语言");
let mut runner2 = summary_agent.run("");

// 串联执行
while let Some(event) = runner1.next().await {
    match event {
        AgentEvent::ToolResult { id, result, .. } => {
            // 将搜索结果存入共享会话
            session.write().await.insert("search_results".to_string(), result);
            
            // 通知摘要智能体
            runner2 = summary_agent.run("请总结以下内容: {}", session.read().await.get("search_results").unwrap());
        }
        AgentEvent::Done => break,
        _ => {}
    }
}
```

## 5. 部署架构

### 5.1 单机部署
```
+-----------------------------------------------------+
|                 ADK Runtime                         |
+-----------------------------------------------------+
|  +------------------+   +------------------------+  |
|  |  Agent Runner    |   |  Checkpoint Store      |  |
|  |  (Event Stream)  |   |  (Memory/DB)           |  |
|  +------------------+   +------------------------+  |
|          |                       |                   |
|  +------------------+   +------------------------+  |
|  |  Agent 1         |   |  Agent 2               |  |
|  |  (Search)        |   |  (Summary)             |  |
|  +------------------+   +------------------------+  |
|          |                       |                   |
|  +------------------+   +------------------------+  |
|  |  Agent 3         |   |  Agent 4               |  |
|  |  (LLM)           |   |  (Memory)              |  |
|  +------------------+   +------------------------+  |
+-----------------------------------------------------+
```

### 5.2 分布式部署
```
+---------------------+     +---------------------+     +---------------------+
|   Agent Node 1      |     |   Agent Node 2      |     |   Agent Node 3      |
|  +---------------+  |     |  +---------------+  |     |  +---------------+  |
|  |  Agent 1      |  |     |  |  Agent 2      |  |     |  |  Agent 3      |  |
|  |  (Search)     |  |     |  |  (Summary)    |  |     |  |  (LLM)        |  |
|  +---------------+  |     |  +---------------+  |     |  +---------------+  |
|  +---------------+  |     |  +---------------+  |     |  +---------------+  |
|  |  Agent 4      |  |     |  |  Agent 5      |  |     |  |  Agent 6      |  |
|  |  (Plugin)     |  |     |  |  (Plugin)     |  |     |  |  (Plugin)     |  |
|  +---------------+  |     |  +---------------+  |     |  +---------------+  |
+----------+----------+     +----------+----------+     +----------+----------+
           |                           |                           |
           +------------+--------------+--------------+--------------+
                        |                            |
                +-----------------------------+     |
                |   Checkpoint Store &        |     |
                |   Session Manager           |     |
                |   (Redis/PostgreSQL)        |     |
                +-----------------------------+     |
                                                    |
                                            +---------------------+
                                            |   Monitoring &      |
                                            |   Configuration     |
                                            |   Management        |
                                            +---------------------+
```

## 6. 工具系统优化

### 6.1 统一工具注册中心

本架构对工具系统进行了重大优化，实现了统一的工具调用接口，支持本地工具与远程MCP工具的无缝集成：

```rust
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
```

**优化特性**：
1. **统一接口**：所有工具（本地/远程）通过同一`Tool` trait调用，无需修改上层逻辑
2. **动态注册**：MCP工具可运行时自动发现和注册
3. **性能优化**：对象池减少内存分配，缓存机制减少网络请求
4. **高可用**：支持重试、降级、健康检查
5. **配置灵活**：支持本地优先、缓存TTL、重试策略等配置
6. **热更新**：支持运行时刷新MCP工具列表

### 6.2 工具调用流程

```
1. 用户请求调用工具 "search"
2. UnifiedToolRegistry 检查本地工具是否存在
3. 若存在且 local_first=true → 直接调用本地工具
4. 若不存在或 local_first=false → 从对象池获取调用上下文
5. 检查缓存，若存在且未过期 → 返回缓存结果
6. 若缓存不存在或过期 → 调用MCP服务器
7. 若MCP调用失败 → 返回错误（或降级到本地工具，若配置允许）
8. 将成功结果缓存（根据TTL）
9. 将调用上下文放回对象池
10. 返回结果给调用者
```

## 7. 总结

基于本架构的设计理念，实现了：

1. **统一接口**：所有智能体遵循相同的`Agent`接口，实现"一个接口，多种实现"
2. **异步事件驱动**：通过`AgentEvent`流实现非阻塞的实时响应和执行追踪
3. **协作机制**：支持共享会话、中断恢复等复杂协作模式
4. **可审计性**：完整记录智能体的思考过程和执行轨迹
5. **可恢复性**：支持运行时中断和从断点恢复
6. **工具系统优化**：统一工具注册中心实现本地与远程工具的无缝集成，通过对象池和缓存机制显著提升性能

该架构为构建企业级智能体应用提供了坚实的基础，支持从简单问答机器人到复杂多步骤任务处理系统的平滑演进。开发者可以专注于业务逻辑的实现，而不必担心底层的技术复杂性。