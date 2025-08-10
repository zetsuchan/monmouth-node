use crate::{
    classification::TransactionClass, client::ExExClient, ClassifiedTransaction, ExecutionPlan,
    AgentPoolConfig,
};
use alloy_primitives::Address;
use eyre::Result;
use parking_lot::RwLock;
use reth_primitives::{PooledTransactionsElement, TxHash};
use reth_transaction_pool::{
    AllPoolTransactions, BestTransactions, PoolSize, PoolTransaction, TransactionOrigin,
    TransactionPool, ValidPoolTransaction,
};
use std::{
    collections::{HashMap, VecDeque},
    sync::Arc,
    time::Instant,
};
use tokio::sync::Mutex;
use tracing::{debug, info, warn};

/// Inner pool implementation that manages classified transactions
pub struct AgentAwarePoolInner {
    /// Configuration
    config: Arc<AgentPoolConfig>,

    /// Classified transactions by hash
    transactions: RwLock<HashMap<TxHash, Arc<ClassifiedTransaction>>>,

    /// Transactions organized by classification
    by_classification: RwLock<HashMap<TransactionClass, Vec<Arc<ClassifiedTransaction>>>>,

    /// Best transactions queue for block building
    best_queue: RwLock<VecDeque<Arc<ClassifiedTransaction>>>,

    /// Pool statistics
    stats: RwLock<PoolStats>,

    /// ExEx client for execution planning
    exex_client: Arc<Mutex<Option<ExExClient>>>,
}

#[derive(Debug, Default)]
struct PoolStats {
    total_transactions: usize,
    pending_count: usize,
    queued_count: usize,
    last_update: Option<Instant>,
}

impl AgentAwarePoolInner {
    /// Create new pool inner
    pub fn new(config: Arc<AgentPoolConfig>) -> Self {
        Self {
            config,
            transactions: RwLock::new(HashMap::new()),
            by_classification: RwLock::new(HashMap::new()),
            best_queue: RwLock::new(VecDeque::new()),
            stats: RwLock::new(PoolStats::default()),
            exex_client: Arc::new(Mutex::new(None)),
        }
    }

    /// Add a classified transaction
    pub async fn add_classified_transaction(
        &self,
        origin: TransactionOrigin,
        classified_tx: ClassifiedTransaction,
    ) -> Result<TxHash> {
        let tx_hash = classified_tx.transaction.hash();

        info!(
            tx_hash = %tx_hash,
            classification = ?classified_tx.classification.class,
            confidence = %classified_tx.classification.confidence,
            origin = ?origin,
            "Adding classified transaction to pool"
        );

        // Add to main transaction map
        {
            let mut txs = self.transactions.write();
            let classified_arc = Arc::new(classified_tx.clone());
            txs.insert(tx_hash, classified_arc.clone());

            // Add to classification-based index
            let mut by_class = self.by_classification.write();
            by_class
                .entry(classified_tx.classification.class)
                .or_insert_with(Vec::new)
                .push(classified_arc.clone());

            // Add to best queue if high confidence
            if classified_tx.classification.confidence >= self.config.confidence_threshold {
                let mut queue = self.best_queue.write();
                queue.push_back(classified_arc);
            }
        }

        // Update stats
        {
            let mut stats = self.stats.write();
            stats.total_transactions += 1;
            stats.pending_count += 1;
            stats.last_update = Some(Instant::now());
        }

        Ok(tx_hash)
    }

    /// Get best transactions for block building
    pub fn best_transactions_for_block(&self) -> impl Iterator<Item = Arc<ClassifiedTransaction>> {
        let queue = self.best_queue.read();
        queue.iter().cloned().collect::<Vec<_>>().into_iter()
    }

    /// Get transactions by classification
    pub fn get_transactions_by_class(
        &self,
        class: TransactionClass,
    ) -> Vec<Arc<ClassifiedTransaction>> {
        let by_class = self.by_classification.read();
        by_class.get(&class).cloned().unwrap_or_default()
    }

    /// Prepare execution plan for transaction
    pub async fn prepare_execution_plan(&self, tx_hash: &TxHash) -> Result<Option<ExecutionPlan>> {
        let classified_tx = {
            let txs = self.transactions.read();
            txs.get(tx_hash).cloned()
        };

        if let Some(classified_tx) = classified_tx {
            // Check if we already have an execution plan
            if let Some(ref plan) = classified_tx.execution_plan {
                return Ok(Some(plan.clone()));
            }

            // Try to get/create ExEx client
            let mut client_guard = self.exex_client.lock().await;
            if client_guard.is_none() {
                if let Ok(client) = ExExClient::connect(
                    self.config.exex_endpoint.clone(),
                    self.config.max_classification_time * 2,
                )
                .await
                {
                    *client_guard = Some(client);
                }
            }

            if let Some(ref mut client) = client_guard.as_mut() {
                match client
                    .prepare_execution_plan(
                        &classified_tx.transaction,
                        classified_tx.classification.class as i32,
                        classified_tx.context.clone().unwrap_or_default(),
                    )
                    .await
                {
                    Ok(response) => {
                        let plan = ExecutionPlan {
                            steps: response
                                .steps
                                .into_iter()
                                .map(|step| crate::ExecutionStep {
                                    step_type: step.step_type.to_string(),
                                    description: step.description,
                                    parameters: step.parameters,
                                    estimated_cost: step.estimated_cost,
                                })
                                .collect(),
                            estimated_gas: response.estimated_gas,
                            estimated_time_ms: response.estimated_time_ms,
                            success_probability: response.success_probability,
                        };

                        return Ok(Some(plan));
                    }
                    Err(e) => {
                        warn!(
                            tx_hash = %tx_hash,
                            error = %e,
                            "Failed to prepare execution plan"
                        );
                    }
                }
            }
        }

        Ok(None)
    }

    /// Remove transaction from pool
    pub fn remove_transaction(&self, tx_hash: &TxHash) -> Option<Arc<ClassifiedTransaction>> {
        let mut txs = self.transactions.write();
        let removed = txs.remove(tx_hash);

        if let Some(ref tx) = removed {
            // Remove from classification index
            let mut by_class = self.by_classification.write();
            if let Some(class_txs) = by_class.get_mut(&tx.classification.class) {
                class_txs.retain(|t| t.transaction.hash() != *tx_hash);
            }

            // Remove from best queue
            let mut queue = self.best_queue.write();
            queue.retain(|t| t.transaction.hash() != *tx_hash);

            // Update stats
            let mut stats = self.stats.write();
            stats.total_transactions = stats.total_transactions.saturating_sub(1);
            stats.pending_count = stats.pending_count.saturating_sub(1);
        }

        removed
    }

    /// Get pool statistics
    pub fn get_pool_stats(&self) -> PoolStats {
        self.stats.read().clone()
    }

    /// Clear old transactions
    pub fn cleanup_old_transactions(&self, max_age: std::time::Duration) {
        let cutoff = Instant::now() - max_age;
        let mut to_remove = Vec::new();

        {
            let txs = self.transactions.read();
            for (hash, tx) in txs.iter() {
                if tx.classified_at < cutoff {
                    to_remove.push(*hash);
                }
            }
        }

        for hash in to_remove {
            self.remove_transaction(&hash);
        }
    }
}

impl Clone for PoolStats {
    fn clone(&self) -> Self {
        Self {
            total_transactions: self.total_transactions,
            pending_count: self.pending_count,
            queued_count: self.queued_count,
            last_update: self.last_update,
        }
    }
}

// Implement basic TransactionPool trait methods for AgentAwarePoolInner
impl AgentAwarePoolInner {
    pub fn pool_size(&self) -> PoolSize {
        let stats = self.stats.read();
        PoolSize {
            pending: stats.pending_count,
            queued: stats.queued_count,
            total: stats.total_transactions,
        }
    }

    pub fn block_info(&self) -> reth_transaction_pool::BlockInfo {
        // Return default block info - in a real implementation this would
        // track the current chain head
        reth_transaction_pool::BlockInfo {
            last_seen_block_hash: Default::default(),
            last_seen_block_number: 0,
            pending_basefee: 1_000_000_000, // 1 gwei
            pending_blob_fee: None,
        }
    }

    pub fn transaction(
        &self,
        hash: &TxHash,
    ) -> Option<Arc<ValidPoolTransaction<PooledTransactionsElement>>> {
        // Convert our ClassifiedTransaction to ValidPoolTransaction
        // This is a simplified implementation
        None
    }

    pub fn all_transactions(&self) -> AllPoolTransactions<PooledTransactionsElement> {
        // Return empty for now - in a real implementation, this would
        // convert all our classified transactions
        AllPoolTransactions::default()
    }

    pub fn pending_transactions(
        &self,
    ) -> Vec<Arc<ValidPoolTransaction<PooledTransactionsElement>>> {
        // Return empty for now
        Vec::new()
    }

    pub fn queued_transactions(
        &self,
    ) -> Vec<Arc<ValidPoolTransaction<PooledTransactionsElement>>> {
        // Return empty for now
        Vec::new()
    }

    pub fn best_transactions(
        &self,
    ) -> Box<dyn BestTransactions<Item = Arc<ValidPoolTransaction<PooledTransactionsElement>>>> {
        // Return empty iterator for now
        Box::new(std::iter::empty())
    }

    pub fn pending_transactions_listener(
        &self,
    ) -> reth_transaction_pool::AllTransactionsEvents<PooledTransactionsElement> {
        // Return empty stream for now
        futures::stream::empty().boxed()
    }

    pub fn new_transactions_listener(
        &self,
    ) -> reth_transaction_pool::NewTransactionEvent<PooledTransactionsElement> {
        // Return empty stream for now
        futures::stream::empty().boxed()
    }

    pub fn blob_transaction_sidecars(
        &self,
    ) -> Vec<(TxHash, reth_primitives::BlobTransactionSidecar)> {
        Vec::new()
    }

    pub fn remove_transactions(
        &self,
        hashes: Vec<TxHash>,
    ) -> Vec<Arc<ValidPoolTransaction<PooledTransactionsElement>>> {
        for hash in hashes {
            self.remove_transaction(&hash);
        }
        Vec::new()
    }

    pub fn retain_unknown(&self, hashes: &mut Vec<TxHash>) {
        let txs = self.transactions.read();
        hashes.retain(|hash| !txs.contains_key(hash));
    }

    pub fn get(
        &self,
        hash: &TxHash,
    ) -> Option<Arc<ValidPoolTransaction<PooledTransactionsElement>>> {
        self.transaction(hash)
    }

    pub fn get_all(
        &self,
        hashes: Vec<TxHash>,
    ) -> Vec<Arc<ValidPoolTransaction<PooledTransactionsElement>>> {
        hashes
            .iter()
            .filter_map(|hash| self.get(hash))
            .collect()
    }

    pub fn on_canonical_state_change(
        &self,
        _update: reth_transaction_pool::CanonicalStateUpdate<'_>,
    ) {
        // Handle canonical state changes
        // This would update the pool based on new blocks
    }

    pub fn update_accounts(&self, _accounts: Vec<Address>) {
        // Update account states
        // This would be called when account states change
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::classification::ClassificationResult;
    use alloy_primitives::{Address, U256, Bytes};
    use reth_primitives::{Transaction, TransactionSigned, RecoveredTx, Signature};
    use std::time::Instant;

    fn create_test_classified_tx() -> ClassifiedTransaction {
        let tx = Transaction::Legacy(reth_primitives::TxLegacy {
            chain_id: Some(1),
            nonce: 0,
            gas_price: 21_000_000_000,
            gas_limit: 21_000,
            to: reth_primitives::TxKind::Call(Address::ZERO),
            value: U256::from(1000),
            input: Bytes::new(),
        });

        let signed_tx = TransactionSigned::new_unhashed(
            tx,
            Signature::test_signature()
        );

        let recovered = signed_tx.with_signer(Address::ZERO);

        ClassifiedTransaction {
            transaction: recovered,
            classification: ClassificationResult::default(),
            classified_at: Instant::now(),
            context: None,
            execution_plan: None,
        }
    }

    #[tokio::test]
    async fn test_pool_add_transaction() {
        let config = Arc::new(AgentPoolConfig::default());
        let pool = AgentAwarePoolInner::new(config);

        let classified_tx = create_test_classified_tx();
        let tx_hash = classified_tx.transaction.hash();

        let result = pool
            .add_classified_transaction(TransactionOrigin::Local, classified_tx)
            .await;

        assert!(result.is_ok());
        assert_eq!(result.unwrap(), tx_hash);

        let stats = pool.get_pool_stats();
        assert_eq!(stats.total_transactions, 1);
        assert_eq!(stats.pending_count, 1);
    }

    #[test]
    fn test_pool_stats() {
        let config = Arc::new(AgentPoolConfig::default());
        let pool = AgentAwarePoolInner::new(config);

        let pool_size = pool.pool_size();
        assert_eq!(pool_size.total, 0);
        assert_eq!(pool_size.pending, 0);
        assert_eq!(pool_size.queued, 0);
    }
}