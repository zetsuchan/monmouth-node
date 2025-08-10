use crate::{
    client::ExExClient,
    proto::{TransactionClass as ProtoTransactionClass, ExecutionPath as ProtoExecutionPath},
    AgentPoolConfig,
};
use eyre::{Result, WrapErr};
use reth_primitives::RecoveredTx;
use serde::{Deserialize, Serialize};
use std::{sync::Arc, time::Duration};
use tokio::sync::Mutex;
use tracing::{debug, error, warn};

/// Transaction classification types
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TransactionClass {
    Unknown,
    StandardEvm,
    AgentIntent,
    SvmComputation,
    HybridExecution,
    RagQuery,
}

impl From<ProtoTransactionClass> for TransactionClass {
    fn from(class: ProtoTransactionClass) -> Self {
        match class {
            ProtoTransactionClass::Unknown => TransactionClass::Unknown,
            ProtoTransactionClass::StandardEvm => TransactionClass::StandardEvm,
            ProtoTransactionClass::AgentIntent => TransactionClass::AgentIntent,
            ProtoTransactionClass::SvmComputation => TransactionClass::SvmComputation,
            ProtoTransactionClass::HybridExecution => TransactionClass::HybridExecution,
            ProtoTransactionClass::RagQuery => TransactionClass::RagQuery,
        }
    }
}

impl From<TransactionClass> for ProtoTransactionClass {
    fn from(class: TransactionClass) -> Self {
        match class {
            TransactionClass::Unknown => ProtoTransactionClass::Unknown,
            TransactionClass::StandardEvm => ProtoTransactionClass::StandardEvm,
            TransactionClass::AgentIntent => ProtoTransactionClass::AgentIntent,
            TransactionClass::SvmComputation => ProtoTransactionClass::SvmComputation,
            TransactionClass::HybridExecution => ProtoTransactionClass::HybridExecution,
            TransactionClass::RagQuery => ProtoTransactionClass::RagQuery,
        }
    }
}

/// Execution path suggestions
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExecutionPath {
    EvmOnly,
    SvmOnly,
    HybridEvmSvm,
    RagEnhanced,
    DeferredExecution,
}

impl From<ProtoExecutionPath> for ExecutionPath {
    fn from(path: ProtoExecutionPath) -> Self {
        match path {
            ProtoExecutionPath::EvmOnly => ExecutionPath::EvmOnly,
            ProtoExecutionPath::SvmOnly => ExecutionPath::SvmOnly,
            ProtoExecutionPath::HybridEvmSvm => ExecutionPath::HybridEvmSvm,
            ProtoExecutionPath::RagEnhanced => ExecutionPath::RagEnhanced,
            ProtoExecutionPath::DeferredExecution => ExecutionPath::DeferredExecution,
        }
    }
}

impl From<ExecutionPath> for ProtoExecutionPath {
    fn from(path: ExecutionPath) -> Self {
        match path {
            ExecutionPath::EvmOnly => ProtoExecutionPath::EvmOnly,
            ExecutionPath::SvmOnly => ProtoExecutionPath::SvmOnly,
            ExecutionPath::HybridEvmSvm => ProtoExecutionPath::HybridEvmSvm,
            ExecutionPath::RagEnhanced => ProtoExecutionPath::RagEnhanced,
            ExecutionPath::DeferredExecution => ProtoExecutionPath::DeferredExecution,
        }
    }
}

/// Classification result
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClassificationResult {
    /// Transaction classification
    pub class: TransactionClass,
    
    /// Confidence score (0.0 - 1.0)
    pub confidence: f64,
    
    /// Additional metadata
    pub metadata: std::collections::HashMap<String, String>,
    
    /// Suggested execution path
    pub execution_path: ExecutionPath,
}

impl Default for ClassificationResult {
    fn default() -> Self {
        Self {
            class: TransactionClass::StandardEvm,
            confidence: 1.0,
            metadata: std::collections::HashMap::new(),
            execution_path: ExecutionPath::EvmOnly,
        }
    }
}

/// Transaction classifier that uses remote ExEx services
pub struct TransactionClassifier {
    client: Arc<Mutex<Option<ExExClient>>>,
    config: Arc<AgentPoolConfig>,
}

impl TransactionClassifier {
    /// Create new classifier
    pub fn new(config: Arc<AgentPoolConfig>) -> Self {
        Self {
            client: Arc::new(Mutex::new(None)),
            config,
        }
    }

    /// Classify a transaction
    pub async fn classify_transaction(&self, tx: &RecoveredTx) -> Result<ClassificationResult> {
        // Try to get or create client connection
        let mut client_guard = self.client.lock().await;
        
        if client_guard.is_none() {
            match self.connect_client().await {
                Ok(client) => {
                    *client_guard = Some(client);
                }
                Err(e) => {
                    warn!("Failed to connect to ExEx service: {}. Using fallback classification.", e);
                    return Ok(self.fallback_classification(tx));
                }
            }
        }

        if let Some(ref mut client) = client_guard.as_mut() {
            match tokio::time::timeout(
                self.config.max_classification_time,
                client.classify_transaction(tx)
            )
            .await
            {
                Ok(Ok(response)) => {
                    debug!(
                        tx_hash = %tx.hash(),
                        classification = ?response.classification,
                        confidence = %response.confidence,
                        "Transaction classified via ExEx service"
                    );

                    Ok(ClassificationResult {
                        class: TransactionClass::from(
                            ProtoTransactionClass::try_from(response.classification)
                                .unwrap_or(ProtoTransactionClass::Unknown)
                        ),
                        confidence: response.confidence,
                        metadata: response.metadata,
                        execution_path: ExecutionPath::from(
                            ProtoExecutionPath::try_from(response.execution_path)
                                .unwrap_or(ProtoExecutionPath::EvmOnly)
                        ),
                    })
                }
                Ok(Err(e)) => {
                    warn!("ExEx classification failed: {}. Using fallback.", e);
                    Ok(self.fallback_classification(tx))
                }
                Err(_) => {
                    warn!("ExEx classification timed out. Using fallback.");
                    Ok(self.fallback_classification(tx))
                }
            }
        } else {
            Ok(self.fallback_classification(tx))
        }
    }

    /// Connect to ExEx client
    async fn connect_client(&self) -> Result<ExExClient> {
        ExExClient::connect(
            self.config.exex_endpoint.clone(),
            self.config.max_classification_time * 2,
        )
        .await
    }

    /// Fallback classification when ExEx service is unavailable
    fn fallback_classification(&self, tx: &RecoveredTx) -> ClassificationResult {
        // Basic heuristic-based classification
        let class = if tx.input().is_empty() {
            // Simple value transfer
            TransactionClass::StandardEvm
        } else if tx.input().len() >= 4 {
            // Check function selector for known patterns
            let selector = &tx.input()[0..4];
            
            match selector {
                // Common DeFi selectors - could be agent intents
                [0xa9, 0x05, 0x9c, 0xbb] => TransactionClass::AgentIntent, // transfer(address,uint256)
                [0x09, 0x5e, 0xa7, 0xb3] => TransactionClass::AgentIntent, // approve(address,uint256)
                [0x38, 0xed, 0x17, 0x39] => TransactionClass::AgentIntent, // swapExactTokensForTokens
                
                // Could be SVM computation if large data payload
                _ if tx.input().len() > 1024 => TransactionClass::SvmComputation,
                
                // Default to standard EVM
                _ => TransactionClass::StandardEvm,
            }
        } else {
            TransactionClass::StandardEvm
        };

        let execution_path = match class {
            TransactionClass::AgentIntent => ExecutionPath::RagEnhanced,
            TransactionClass::SvmComputation => ExecutionPath::SvmOnly,
            TransactionClass::HybridExecution => ExecutionPath::HybridEvmSvm,
            _ => ExecutionPath::EvmOnly,
        };

        ClassificationResult {
            class,
            confidence: 0.6, // Lower confidence for heuristic-based classification
            metadata: [("source".to_string(), "fallback".to_string())]
                .into_iter()
                .collect(),
            execution_path,
        }
    }

    /// Get classification statistics
    pub async fn get_stats(&self) -> ClassificationStats {
        // In a real implementation, this would track actual statistics
        ClassificationStats {
            total_classified: 0,
            by_class: std::collections::HashMap::new(),
            average_confidence: 0.0,
            exex_service_available: self.client.lock().await.is_some(),
        }
    }
}

/// Classification statistics
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClassificationStats {
    pub total_classified: u64,
    pub by_class: std::collections::HashMap<TransactionClass, u64>,
    pub average_confidence: f64,
    pub exex_service_available: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloy_primitives::{Address, U256, Bytes};
    use reth_primitives::{Transaction, TransactionSigned, Signature};

    #[test]
    fn test_transaction_class_conversion() {
        let proto_class = ProtoTransactionClass::AgentIntent;
        let rust_class: TransactionClass = proto_class.into();
        assert_eq!(rust_class, TransactionClass::AgentIntent);

        let proto_class_back: ProtoTransactionClass = rust_class.into();
        assert_eq!(proto_class_back, ProtoTransactionClass::AgentIntent);
    }

    #[test]
    fn test_execution_path_conversion() {
        let proto_path = ProtoExecutionPath::HybridEvmSvm;
        let rust_path: ExecutionPath = proto_path.into();
        assert_eq!(rust_path, ExecutionPath::HybridEvmSvm);
    }

    #[tokio::test]
    async fn test_fallback_classification() {
        let config = Arc::new(AgentPoolConfig::default());
        let classifier = TransactionClassifier::new(config);

        // Create a simple transaction for testing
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
        let result = classifier.fallback_classification(&recovered);

        assert_eq!(result.class, TransactionClass::StandardEvm);
        assert_eq!(result.execution_path, ExecutionPath::EvmOnly);
        assert!(result.confidence > 0.0);
    }
}