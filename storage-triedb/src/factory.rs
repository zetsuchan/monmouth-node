use crate::{TrieDbConfig, TrieDbError};
use eyre::Result;
use reth_db::{database::DatabaseEnv, DatabaseError};
use std::path::Path;
use tracing::{info, warn};

/// Factory for creating TrieDB database instances
#[derive(Debug, Clone)]
pub struct TrieDbFactory {
    config: TrieDbConfig,
}

impl TrieDbFactory {
    /// Create new TrieDB factory
    pub fn new(config: TrieDbConfig) -> Self {
        Self { config }
    }
    
    /// Create new TrieDB factory with default config
    pub fn default() -> Self {
        Self::new(TrieDbConfig::default())
    }
    
    /// Create database environment
    #[cfg(feature = "triedb")]
    pub fn create_env(&self) -> Result<impl DatabaseEnv> {
        info!(path = ?self.config.db_path, "Creating TrieDB environment");
        
        // Ensure the database directory exists
        if let Some(parent) = self.config.db_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        
        // Create TrieDB instance
        // This is a simplified implementation - in practice you'd configure
        // the TrieDB with the settings from config
        use crate::triedb_impl::TrieDbEnv;
        let env = TrieDbEnv::new(&self.config)?;
        
        info!("TrieDB environment created successfully");
        Ok(env)
    }
    
    /// Create database environment (fallback when TrieDB not enabled)
    #[cfg(not(feature = "triedb"))]
    pub fn create_env(&self) -> Result<impl DatabaseEnv> {
        warn!("TrieDB feature not enabled, falling back to mock implementation");
        use crate::provider::MockDatabaseEnv;
        Ok(MockDatabaseEnv::new())
    }
    
    /// Check if TrieDB feature is enabled
    pub fn is_triedb_enabled(&self) -> bool {
        cfg!(feature = "triedb")
    }
    
    /// Get configuration
    pub fn config(&self) -> &TrieDbConfig {
        &self.config
    }
    
    /// Update configuration
    pub fn with_config(mut self, config: TrieDbConfig) -> Self {
        self.config = config;
        self
    }
    
    /// Set database path
    pub fn with_path<P: AsRef<Path>>(mut self, path: P) -> Self {
        self.config.db_path = path.as_ref().to_path_buf();
        self
    }
    
    /// Enable or disable compression
    pub fn with_compression(mut self, enable: bool) -> Self {
        self.config.enable_compression = enable;
        self
    }
    
    /// Set cache size
    pub fn with_cache_size(mut self, size: usize) -> Self {
        self.config.cache_size = size;
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    
    #[test]
    fn test_triedb_factory_creation() {
        let factory = TrieDbFactory::default();
        assert_eq!(factory.config().cache_size, 100 * 1024 * 1024);
        assert!(factory.config().enable_compression);
    }
    
    #[test]
    fn test_triedb_factory_config() {
        let custom_config = TrieDbConfig {
            db_path: PathBuf::from("/custom/path"),
            cache_size: 50 * 1024 * 1024,
            enable_compression: false,
            ..Default::default()
        };
        
        let factory = TrieDbFactory::new(custom_config.clone());
        assert_eq!(factory.config().db_path, custom_config.db_path);
        assert_eq!(factory.config().cache_size, custom_config.cache_size);
        assert_eq!(factory.config().enable_compression, custom_config.enable_compression);
    }
    
    #[test]
    fn test_triedb_factory_builder() {
        let factory = TrieDbFactory::default()
            .with_path("/test/path")
            .with_compression(false)
            .with_cache_size(10 * 1024 * 1024);
            
        assert_eq!(factory.config().db_path, PathBuf::from("/test/path"));
        assert!(!factory.config().enable_compression);
        assert_eq!(factory.config().cache_size, 10 * 1024 * 1024);
    }
}