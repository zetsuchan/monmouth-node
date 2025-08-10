use alloy_primitives::{Address, B256, U256};
use eyre::{Result, WrapErr};
use futures::StreamExt;
use parking_lot::RwLock;
use reth_primitives::{
    PooledTransactionsElement, RecoveredTx, SealedBlock, TransactionSigned, TxHash,
};
use reth_transaction_pool::{
    AllPoolTransactions, BestTransactions, PoolTransaction, TransactionOrigin, TransactionPool,
    TransactionPoolExt,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, VecDeque},
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::sync::{mpsc, oneshot};
use tonic::transport::Channel;
use tracing::{debug, error, info, warn};

pub mod client;
pub mod classification;
pub mod pool;

// Include the generated gRPC code
pub mod proto {
    tonic::include_proto!("monmouth.exex");
}

pub use client::ExExClient;
pub use classification::{TransactionClassifier, ClassificationResult, ExecutionPath};
pub use pool::AgentAwarePoolInner;

/// Agent-aware transaction pool that integrates with remote ExEx services
#[derive(Clone)]
pub struct AgentAwarePool {
    /// Inner transaction pool
    inner: Arc<AgentAwarePoolInner>,
    
    /// Transaction classifier
    classifier: Arc<TransactionClassifier>,
    
    /// Configuration
    config: Arc<AgentPoolConfig>,
}

/// Configuration for the agent-aware pool
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentPoolConfig {
    /// ExEx service endpoint
    pub exex_endpoint: String,
    
    /// Maximum classification time
    pub max_classification_time: Duration,
    
    /// Enable pre-execution analysis
    pub enable_preexec_analysis: bool,
    
    /// Maximum pending intents
    pub max_pending_intents: usize,
    
    /// Classification confidence threshold
    pub confidence_threshold: f64,
    
    /// Enable context fetching
    pub enable_context_fetching: bool,
}

impl Default for AgentPoolConfig {
    fn default() -> Self {
        Self {
            exex_endpoint: "http://127.0.0.1:50051".to_string(),
            max_classification_time: Duration::from_millis(100),
            enable_preexec_analysis: true,
            max_pending_intents: 1000,
            confidence_threshold: 0.7,
            enable_context_fetching: true,
        }
    }
}

/// Transaction with classification metadata
#[derive(Debug, Clone)]
pub struct ClassifiedTransaction {
    /// The original transaction
    pub transaction: RecoveredTx,
    
    /// Classification result
    pub classification: ClassificationResult,
    
    /// Timestamp when classified
    pub classified_at: Instant,
    
    /// Context data (if any)
    pub context: Option<String>,
    
    /// Execution plan (if prepared)
    pub execution_plan: Option<ExecutionPlan>,
}

/// Execution plan for a transaction
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExecutionPlan {
    /// Execution steps
    pub steps: Vec<ExecutionStep>,
    
    /// Estimated gas cost
    pub estimated_gas: u64,
    
    /// Expected execution time
    pub estimated_time_ms: u64,
    
    /// Success probability
    pub success_probability: f64,
}

/// Individual execution step
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExecutionStep {
    /// Step type
    pub step_type: String,
    
    /// Step description
    pub description: String,
    
    /// Parameters for this step
    pub parameters: HashMap<String, String>,
    
    /// Estimated cost
    pub estimated_cost: u64,
}

impl AgentAwarePool {
    /// Create new agent-aware pool
    pub fn new() -> Self {
        let config = Arc::new(AgentPoolConfig::default());
        let inner = Arc::new(AgentAwarePoolInner::new(config.clone()));
        let classifier = Arc::new(TransactionClassifier::new(config.clone()));
        
        Self {
            inner,
            classifier,
            config,
        }
    }
    
    /// Create with custom configuration
    pub fn new_with_config(config: AgentPoolConfig) -> Self {
        let config = Arc::new(config);
        let inner = Arc::new(AgentAwarePoolInner::new(config.clone()));
        let classifier = Arc::new(TransactionClassifier::new(config.clone()));
        
        Self {
            inner,
            classifier,
            config,
        }
    }
    
    /// Add transaction with pre-execution classification
    pub async fn add_transaction_with_classification(
        &self,
        origin: TransactionOrigin,
        transaction: PooledTransactionsElement,
    ) -> Result<TxHash> {
        // Recover the transaction
        let recovered = transaction.try_into_ecrecovered()
            .wrap_err("Failed to recover transaction")?;
        
        // Classify the transaction
        let classification = self.classifier.classify_transaction(&recovered).await?;
        
        debug!(
            tx_hash = %recovered.hash(),
            classification = ?classification.class,
            confidence = %classification.confidence,
            "Transaction classified"
        );
        
        // Create classified transaction
        let classified_tx = ClassifiedTransaction {
            transaction: recovered.clone(),
            classification,
            classified_at: Instant::now(),
            context: None,
            execution_plan: None,
        };
        
        // Add to inner pool
        self.inner.add_classified_transaction(origin, classified_tx).await
    }
    
    /// Get best transactions for block building
    pub fn best_transactions_for_block(&self) -> impl Iterator<Item = Arc<ClassifiedTransaction>> {
        self.inner.best_transactions_for_block()
    }
    
    /// Get transactions by classification
    pub fn get_transactions_by_class(
        &self,
        class: classification::TransactionClass,
    ) -> Vec<Arc<ClassifiedTransaction>> {
        self.inner.get_transactions_by_class(class)
    }
    
    /// Prepare execution plan for transaction
    pub async fn prepare_execution_plan(
        &self,
        tx_hash: &TxHash,
    ) -> Result<Option<ExecutionPlan>> {
        self.inner.prepare_execution_plan(tx_hash).await
    }
}

impl Default for AgentAwarePool {
    fn default() -> Self {
        Self::new()
    }
}

// Implement the standard TransactionPool trait for compatibility with Reth
impl TransactionPool for AgentAwarePool {
    type Transaction = PooledTransactionsElement;

    fn pool_size(&self) -> reth_transaction_pool::PoolSize {
        self.inner.pool_size()
    }

    fn block_info(&self) -> reth_transaction_pool::BlockInfo {
        self.inner.block_info()
    }

    fn add_transaction(
        &self,
        origin: TransactionOrigin,
        transaction: Self::Transaction,
    ) -> reth_transaction_pool::PoolResult<TxHash> {
        // For synchronous compatibility, we'll use a blocking approach
        // In a real implementation, you might want to spawn this and return immediately
        let rt = tokio::runtime::Handle::current();
        rt.block_on(async {
            self.add_transaction_with_classification(origin, transaction)
                .await
                .map_err(|e| reth_transaction_pool::PoolError::Other(Box::new(e)))
        })
    }

    fn add_transactions(
        &self,
        origin: TransactionOrigin,
        transactions: Vec<Self::Transaction>,
    ) -> Vec<reth_transaction_pool::PoolResult<TxHash>> {
        let rt = tokio::runtime::Handle::current();
        transactions
            .into_iter()
            .map(|tx| {
                rt.block_on(async {
                    self.add_transaction_with_classification(origin, tx)
                        .await
                        .map_err(|e| reth_transaction_pool::PoolError::Other(Box::new(e)))
                })
            })
            .collect()
    }

    fn transaction(&self, hash: &TxHash) -> Option<Arc<reth_transaction_pool::ValidPoolTransaction<Self::Transaction>>> {
        self.inner.transaction(hash)
    }

    fn all_transactions(&self) -> AllPoolTransactions<Self::Transaction> {
        self.inner.all_transactions()
    }

    fn pending_transactions(&self) -> Vec<Arc<reth_transaction_pool::ValidPoolTransaction<Self::Transaction>>> {
        self.inner.pending_transactions()
    }

    fn queued_transactions(&self) -> Vec<Arc<reth_transaction_pool::ValidPoolTransaction<Self::Transaction>>> {
        self.inner.queued_transactions()
    }

    fn best_transactions(&self) -> Box<dyn BestTransactions<Item = Arc<reth_transaction_pool::ValidPoolTransaction<Self::Transaction>>>> {
        self.inner.best_transactions()
    }

    fn pending_transactions_listener(&self) -> reth_transaction_pool::AllTransactionsEvents<Self::Transaction> {
        self.inner.pending_transactions_listener()
    }

    fn new_transactions_listener(&self) -> reth_transaction_pool::NewTransactionEvent<Self::Transaction> {
        self.inner.new_transactions_listener()
    }

    fn blob_transaction_sidecars(&self) -> Vec<(TxHash, reth_primitives::BlobTransactionSidecar)> {
        self.inner.blob_transaction_sidecars()
    }

    fn remove_transactions(
        &self,
        hashes: Vec<TxHash>,
    ) -> Vec<Arc<reth_transaction_pool::ValidPoolTransaction<Self::Transaction>>> {
        self.inner.remove_transactions(hashes)
    }

    fn retain_unknown(&self, hashes: &mut Vec<TxHash>) {
        self.inner.retain_unknown(hashes)
    }

    fn get(&self, hash: &TxHash) -> Option<Arc<reth_transaction_pool::ValidPoolTransaction<Self::Transaction>>> {
        self.inner.get(hash)
    }

    fn get_all(&self, hashes: Vec<TxHash>) -> Vec<Arc<reth_transaction_pool::ValidPoolTransaction<Self::Transaction>>> {
        self.inner.get_all(hashes)
    }

    fn on_canonical_state_change(&self, update: reth_transaction_pool::CanonicalStateUpdate<'_>) {
        self.inner.on_canonical_state_change(update)
    }

    fn update_accounts(&self, accounts: Vec<Address>) {
        self.inner.update_accounts(accounts)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_pool_creation() {
        let pool = AgentAwarePool::new();
        assert_eq!(pool.pool_size().total, 0);
    }

    #[test]
    fn test_config_defaults() {
        let config = AgentPoolConfig::default();
        assert!(config.enable_preexec_analysis);
        assert!(config.confidence_threshold > 0.0);
        assert!(config.max_pending_intents > 0);
    }

    #[tokio::test]
    async fn test_pool_with_config() {
        let config = AgentPoolConfig {
            exex_endpoint: "http://localhost:50052".to_string(),
            confidence_threshold: 0.8,
            ..Default::default()
        };
        
        let pool = AgentAwarePool::new_with_config(config);
        assert_eq!(pool.config.confidence_threshold, 0.8);
    }
}
