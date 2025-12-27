//! 依赖注入框架 - 服务容器

use std::any::{Any, TypeId};
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::RwLock;

/// 服务容器接口
pub trait ServiceContainer {
    /// 获取服务实例的不可变引用
    fn get<T: 'static>(&self) -> Option<&T>;
    
    /// 获取服务实例的可变引用
    fn get_mut<T: 'static>(&mut self) -> Option<&mut T>;
    
    /// 注册服务实例
    fn register<T: 'static>(&mut self, service: T);
}

/// 服务注册表实现
pub struct ServiceRegistry {
    services: HashMap<TypeId, Box<dyn Any>>,
}

impl ServiceRegistry {
    /// 创建新的服务注册表
    pub fn new() -> Self {
        Self {
            services: HashMap::new(),
        }
    }
}

impl ServiceContainer for ServiceRegistry {
    /// 获取服务实例的不可变引用
    fn get<T: 'static>(&self) -> Option<&T> {
        self.services.get(&TypeId::of::<T>())
            .and_then(|s| s.downcast_ref::<T>())
    }
    
    /// 获取服务实例的可变引用
    fn get_mut<T: 'static>(&mut self) -> Option<&mut T> {
        self.services.get_mut(&TypeId::of::<T>())
            .and_then(|s| s.downcast_mut::<T>())
    }
    
    /// 注册服务实例
    fn register<T: 'static>(&mut self, service: T) {
        self.services.insert(TypeId::of::<T>(), Box::new(service));
    }
}

/// 弱引用服务容器，用于避免循环引用
pub struct WeakServiceContainer {
    registry: Arc<RwLock<ServiceRegistry>>,
}

impl WeakServiceContainer {
    pub fn new(registry: Arc<RwLock<ServiceRegistry>>) -> Self {
        Self { registry }
    }
    
    pub fn get<T: 'static>(&self) -> Option<Arc<T>> {
        let registry = self.registry.read().unwrap();
        registry.get::<T>().map(|s| Arc::new(s.clone()))
    }
    
    pub fn get_mut<T: 'static>(&self) -> Option<Arc<T>> {
        let mut registry = self.registry.write().unwrap();
        registry.get_mut::<T>().map(|s| Arc::new(s.clone()))
    }
}

/// 服务容器构建器
pub struct ServiceContainerBuilder {
    registry: ServiceRegistry,
}

impl ServiceContainerBuilder {
    pub fn new() -> Self {
        Self {
            registry: ServiceRegistry::new(),
        }
    }
    
    pub fn register<T: 'static>(&mut self, service: T) -> &mut Self {
        self.registry.register(service);
        self
    }
    
    pub fn build(self) -> ServiceRegistry {
        self.registry
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_service_container_basic() {
        let mut container = ServiceRegistry::new();
        
        // 注册服务
        container.register("hello world".to_string());
        container.register(42i32);
        
        // 获取服务
        let text: &String = container.get().unwrap();
        let number: &i32 = container.get().unwrap();
        
        assert_eq!(*text, "hello world");
        assert_eq!(*number, 42);
    }

    #[test]
    fn test_service_container_builder() {
        let container = ServiceContainerBuilder::new()
            .register("test".to_string())
            .register(100i32)
            .build();
        
        let text: &String = container.get().unwrap();
        let number: &i32 = container.get().unwrap();
        
        assert_eq!(*text, "test");
        assert_eq!(*number, 100);
    }
}