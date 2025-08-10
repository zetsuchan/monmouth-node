use alloy_primitives::{Address, B256, U256};
use eyre::{Result, WrapErr};
use reth_db::{
    cursor::{DbCursorRO, DbCursorRW, DbDupCursorRO, DbDupCursorRW}, 
    database::{Database, DatabaseEnv, DatabaseError}, 
    table::{Decode, DupSort, Encode, Table, TableImporter, TableViewer},
    transaction::{DbTx, DbTxMut}
};
use reth_primitives::{Account, Bytecode, Header, Receipt, StorageEntry, TransactionSigned};
use reth_provider::{AccountReader, ReceiptProvider, StateProvider};
use std::{collections::HashMap, sync::Arc};
use parking_lot::RwLock;
use tracing::{debug, warn};

#[cfg(feature = "triedb")]
pub mod triedb_impl;

pub mod factory;
pub mod provider;

#[cfg(feature = "triedb")]
pub use triedb_impl::TrieDbProvider;
pub use factory::TrieDbFactory;
pub use provider::{MockStateProvider, TrieDbStateProvider};

/// Configuration for TrieDB storage
#[derive(Debug, Clone)]
pub struct TrieDbConfig {
    /// Path to the TrieDB database
    pub db_path: std::path::PathBuf,
    
    /// Enable write-ahead logging
    pub enable_wal: bool,
    
    /// Maximum cache size in bytes
    pub cache_size: usize,
    
    /// Enable compression
    pub enable_compression: bool,
    
    /// Sync mode for writes
    pub sync_mode: SyncMode,
}

/// Sync modes for database writes
#[derive(Debug, Clone, Copy)]
pub enum SyncMode {
    /// No sync (fastest, least safe)
    None,
    /// Sync on commit
    OnCommit,
    /// Sync immediately
    Immediate,
}

impl Default for TrieDbConfig {
    fn default() -> Self {
        Self {
            db_path: std::path::PathBuf::from("./monmouth-triedb"),
            enable_wal: true,
            cache_size: 100 * 1024 * 1024, // 100MB
            enable_compression: true,
            sync_mode: SyncMode::OnCommit,
        }
    }
}

/// Error types for TrieDB operations
#[derive(Debug, thiserror::Error)]
pub enum TrieDbError {
    #[error("Database error: {0}")]
    Database(String),
    
    #[error("Serialization error: {0}")]
    Serialization(String),
    
    #[error("Key not found: {0}")]
    KeyNotFound(String),
    
    #[error("Invalid proof: {0}")]
    InvalidProof(String),
    
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    
    #[error("Feature not enabled: triedb")]
    FeatureNotEnabled,
}

impl From<TrieDbError> for DatabaseError {
    fn from(err: TrieDbError) -> Self {
        DatabaseError::Other(err.to_string())
    }
}

/// State root computation trait
pub trait StateRootCompute {
    /// Compute state root from current state
    fn compute_state_root(&self) -> Result<B256>;
    
    /// Verify a state proof
    fn verify_state_proof(&self, proof: &[u8], key: &[u8], value: Option<&[u8]>) -> Result<bool>;
    
    /// Generate a state proof for a key
    fn generate_state_proof(&self, key: &[u8]) -> Result<Vec<u8>>;
}

/// Witness generation trait for stateless execution
pub trait WitnessProvider {
    /// Generate witness for account
    fn account_witness(&self, address: Address) -> Result<Vec<u8>>;
    
    /// Generate witness for storage slot
    fn storage_witness(&self, address: Address, key: B256) -> Result<Vec<u8>>;
    
    /// Generate witness for block
    fn block_witness(&self, block_number: u64) -> Result<Vec<u8>>;
    
    /// Verify witness
    fn verify_witness(&self, witness: &[u8]) -> Result<bool>;
}

/// In-memory state cache for performance
#[derive(Debug, Default)]
pub struct StateCache {
    /// Account cache
    accounts: RwLock<HashMap<Address, Option<Account>>>,
    
    /// Storage cache
    storage: RwLock<HashMap<(Address, B256), U256>>,
    
    /// Bytecode cache  
    bytecodes: RwLock<HashMap<B256, Bytecode>>,
    
    /// Cache statistics
    stats: RwLock<CacheStats>,
}

#[derive(Debug, Default)]
pub struct CacheStats {
    pub account_hits: u64,
    pub account_misses: u64,
    pub storage_hits: u64,
    pub storage_misses: u64,
    pub bytecode_hits: u64,
    pub bytecode_misses: u64,
}

impl StateCache {
    /// Create new state cache
    pub fn new() -> Self {
        Self::default()
    }
    
    /// Get account from cache
    pub fn get_account(&self, address: Address) -> Option<Option<Account>> {
        let accounts = self.accounts.read();
        let result = accounts.get(&address).cloned();
        
        let mut stats = self.stats.write();
        if result.is_some() {
            stats.account_hits += 1;
        } else {
            stats.account_misses += 1;
        }
        
        result
    }
    
    /// Insert account into cache
    pub fn insert_account(&self, address: Address, account: Option<Account>) {
        let mut accounts = self.accounts.write();
        accounts.insert(address, account);
    }
    
    /// Get storage from cache
    pub fn get_storage(&self, address: Address, key: B256) -> Option<U256> {
        let storage = self.storage.read();
        let result = storage.get(&(address, key)).copied();
        
        let mut stats = self.stats.write();
        if result.is_some() {
            stats.storage_hits += 1;
        } else {
            stats.storage_misses += 1;
        }
        
        result
    }
    
    /// Insert storage into cache
    pub fn insert_storage(&self, address: Address, key: B256, value: U256) {
        let mut storage = self.storage.write();
        storage.insert((address, key), value);
    }
    
    /// Get bytecode from cache
    pub fn get_bytecode(&self, code_hash: B256) -> Option<Bytecode> {
        let bytecodes = self.bytecodes.read();
        let result = bytecodes.get(&code_hash).cloned();
        
        let mut stats = self.stats.write();
        if result.is_some() {
            stats.bytecode_hits += 1;
        } else {
            stats.bytecode_misses += 1;
        }
        
        result
    }
    
    /// Insert bytecode into cache
    pub fn insert_bytecode(&self, code_hash: B256, bytecode: Bytecode) {
        let mut bytecodes = self.bytecodes.write();
        bytecodes.insert(code_hash, bytecode);
    }
    
    /// Clear the cache
    pub fn clear(&self) {
        self.accounts.write().clear();
        self.storage.write().clear();
        self.bytecodes.write().clear();
    }
    
    /// Get cache statistics
    pub fn stats(&self) -> CacheStats {
        self.stats.read().clone()
    }
    
    /// Calculate cache hit rate
    pub fn hit_rate(&self) -> f64 {
        let stats = self.stats.read();
        let total_hits = stats.account_hits + stats.storage_hits + stats.bytecode_hits;
        let total_misses = stats.account_misses + stats.storage_misses + stats.bytecode_misses;
        let total = total_hits + total_misses;
        
        if total == 0 {
            0.0
        } else {
            total_hits as f64 / total as f64
        }
    }
}

impl Clone for CacheStats {
    fn clone(&self) -> Self {
        Self {
            account_hits: self.account_hits,
            account_misses: self.account_misses,
            storage_hits: self.storage_hits,
            storage_misses: self.storage_misses,
            bytecode_hits: self.bytecode_hits,
            bytecode_misses: self.bytecode_misses,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_triedb_config_default() {
        let config = TrieDbConfig::default();
        assert!(config.enable_wal);
        assert_eq!(config.cache_size, 100 * 1024 * 1024);
        assert!(config.enable_compression);
        assert!(matches!(config.sync_mode, SyncMode::OnCommit));
    }

    #[test]
    fn test_state_cache() {
        let cache = StateCache::new();
        
        // Test account cache
        let addr = Address::ZERO;
        assert!(cache.get_account(addr).is_none());
        
        let account = Account {
            nonce: 1,
            balance: U256::from(1000),
            bytecode_hash: None,
        };
        
        cache.insert_account(addr, Some(account.clone()));
        assert_eq!(cache.get_account(addr), Some(Some(account)));
        
        // Test storage cache
        let key = B256::ZERO;
        assert!(cache.get_storage(addr, key).is_none());
        
        let value = U256::from(42);
        cache.insert_storage(addr, key, value);
        assert_eq!(cache.get_storage(addr, key), Some(value));
        
        // Check hit rate
        let hit_rate = cache.hit_rate();
        assert!(hit_rate > 0.0);
        
        let stats = cache.stats();
        assert!(stats.account_hits > 0);
        assert!(stats.storage_hits > 0);
    }

    #[test]
    fn test_cache_clear() {
        let cache = StateCache::new();
        
        // Insert some data
        cache.insert_account(Address::ZERO, None);
        cache.insert_storage(Address::ZERO, B256::ZERO, U256::ZERO);
        
        // Clear cache
        cache.clear();
        
        // Verify it's empty
        assert!(cache.get_account(Address::ZERO).is_none());
        assert!(cache.get_storage(Address::ZERO, B256::ZERO).is_none());
    }
}
