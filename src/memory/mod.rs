//! 智能体记忆管理模块 - 基于向量数据库的长期记忆

use serde_json::Value;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;

// 向量嵌入接口
pub trait Embedder: Send + Sync {
    async fn embed(&self, text: &str) -> Result<Vec<f32>, String>;
}

// 简单的文本嵌入实现（实际应用中应使用模型如sentence-transformers）
pub struct SimpleEmbedder;

impl Embedder for SimpleEmbedder {
    async fn embed(&self, text: &str) -> Result<Vec<f32>, String> {
        // 简化实现：基于字符ASCII值的哈希
        let sum: u32 = text.chars().map(|c| c as u32).sum();
        let hash = sum % 1000;
        Ok(vec![hash as f32 / 1000.0; 128]) // 返回128维向量
    }
}

// 记忆条目
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemoryEntry {
    pub id: String,
    pub content: String,
    pub embedding: Vec<f32>,
    pub metadata: HashMap<String, Value>,
    pub timestamp: chrono::NaiveDateTime,
}

// 向量数据库接口
pub trait VectorDatabase: Send + Sync {
    async fn add(&self, entry: MemoryEntry) -> Result<(), String>;
    async fn search(&self, query_embedding: &[f32], top_k: usize) -> Result<Vec<MemoryEntry>, String>;
    async fn clear(&self) -> Result<(), String>;
}

// 内存存储实现（内存中）
pub struct InMemoryVectorDB {
    entries: Arc<RwLock<Vec<MemoryEntry>>>,
    embedder: Arc<dyn Embedder>,
}

impl InMemoryVectorDB {
    pub fn new(embedder: Arc<dyn Embedder>) -> Self {
        Self {
            entries: Arc::new(RwLock::new(Vec::new())),
            embedder,
        }
    }
}

#[async_trait::async_trait]
impl VectorDatabase for InMemoryVectorDB {
    async fn add(&self, mut entry: MemoryEntry) -> Result<(), String> {
        if entry.embedding.is_empty() {
            entry.embedding = self.embedder.embed(&entry.content).await?;
        }
        
        let mut entries = self.entries.write().await;
        entries.push(entry);
        Ok(())
    }

    async fn search(&self, query_embedding: &[f32], top_k: usize) -> Result<Vec<MemoryEntry>, String> {
        let entries = self.entries.read().await;
        
        let mut similarities: Vec<(f32, usize)> = entries
            .iter()
            .enumerate()
            .map(|(i, entry)| {
                let sim = cosine_similarity(query_embedding, &entry.embedding);
                (sim, i)
            })
            .collect();
        
        similarities.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap());
        let top_k = std::cmp::min(top_k, similarities.len());
        
        let results: Vec<MemoryEntry> = similarities
            .into_iter()
            .take(top_k)
            .map(|(_, i)| entries[i].clone())
            .collect();
            
        Ok(results)
    }

    async fn clear(&self) -> Result<(), String> {
        let mut entries = self.entries.write().await;
        entries.clear();
        Ok(())
    }
}

// 计算余弦相似度
fn cosine_similarity(a: &[f32], b: &[f32]) -> f32 {
    if a.len() != b.len() || a.is_empty() {
        return 0.0;
    }
    
    let dot_product: f32 = a.iter().zip(b.iter()).map(|(x, y)| x * y).sum();
    let norm_a: f32 = a.iter().map(|x| x * x).sum::<f32>().sqrt();
    let norm_b: f32 = b.iter().map(|x| x * x).sum::<f32>().sqrt();
    
    if norm_a == 0.0 || norm_b == 0.0 {
        0.0
    } else {
        dot_product / (norm_a * norm_b)
    }
}

// 记忆管理器
pub struct MemoryManager {
    pub db: Arc<dyn VectorDatabase>,
    pub embedder: Arc<dyn Embedder>,
}

impl MemoryManager {
    pub fn new(db: Arc<dyn VectorDatabase>, embedder: Arc<dyn Embedder>) -> Self {
        Self { db, embedder }
    }

    pub async fn store(&self, content: &str, metadata: HashMap<String, Value>) -> Result<String, String> {
        let id = format!("mem_{}", chrono::Utc::now().timestamp_nanos());
        let entry = MemoryEntry {
            id: id.clone(),
            content: content.to_string(),
            embedding: vec![],
            metadata,
            timestamp: chrono::Utc::now().naive_utc(),
        };
        
        self.db.add(entry).await?;
        Ok(id)
    }

    pub async fn retrieve(&self, query: &str, top_k: usize) -> Result<Vec<MemoryEntry>, String> {
        let embedding = self.embedder.embed(query).await?;
        self.db.search(&embedding, top_k).await
    }

    pub async fn clear(&self) -> Result<(), String> {
        self.db.clear().await
    }
}