//! 对象池实现 - 优化内存分配性能

use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::Mutex;

/// 对象池，用于复用频繁创建和销毁的对象
pub struct ObjectPool<T> {
    pool: Arc<Mutex<VecDeque<T>>>,
    capacity: usize,
}

impl<T: Default> ObjectPool<T> {
    /// 创建新的对象池
    pub fn new(capacity: usize) -> Self {
        Self {
            pool: Arc::new(Mutex::new(VecDeque::with_capacity(capacity))),
            capacity,
        }
    }

    /// 从池中获取一个对象，如果池为空则创建新对象
    pub fn get(&self) -> T {
        let mut pool = self.pool.lock().unwrap();
        if let Some(item) = pool.pop_back() {
            item
        } else {
            T::default()
        }
    }

    /// 将对象放回池中，如果池已满则丢弃
    pub fn put(&self, item: T) {
        let mut pool = self.pool.lock().unwrap();
        if pool.len() < self.capacity {
            pool.push_back(item);
        }
        // 如果池已满，丢弃对象以避免内存泄漏
    }

    /// 获取池中当前对象数量
    pub fn len(&self) -> usize {
        self.pool.lock().unwrap().len()
    }

    /// 清空池
    pub fn clear(&self) {
        self.pool.lock().unwrap().clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_object_pool_basic() {
        let pool = ObjectPool::new(10);
        
        // 获取对象
        let obj1 = pool.get();
        let obj2 = pool.get();
        
        // 放回对象
        pool.put(obj1);
        pool.put(obj2);
        
        // 重新获取
        let obj3 = pool.get();
        let obj4 = pool.get();
        
        // 验证对象被复用
        assert_eq!(pool.len(), 0);
    }

    #[test]
    fn test_object_pool_capacity() {
        let pool = ObjectPool::new(2);
        
        // 获取并放回3个对象
        pool.put(Default::default());
        pool.put(Default::default());
        pool.put(Default::default()); // 第三个对象应该被丢弃
        
        assert_eq!(pool.len(), 2);
    }
}