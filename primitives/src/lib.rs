use alloy_primitives::{Address, B256, U256};
use serde::{Deserialize, Serialize};
use std::fmt;

/// Monmouth-specific chain ID
pub const MONMOUTH_CHAIN_ID: u64 = 42069;

/// Agent intent types for transaction classification
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AgentIntentType {
    /// Simple token transfer
    Transfer,
    /// Token swap operation
    Swap,
    /// Liquidity provision
    AddLiquidity,
    /// Liquidity removal
    RemoveLiquidity,
    /// Lending/borrowing operation
    Lending,
    /// Staking operation
    Staking,
    /// NFT operation
    Nft,
    /// Generic smart contract interaction
    ContractCall,
    /// AI/ML model inference
    AiInference,
    /// Data storage/retrieval
    DataOperation,
    /// Unknown or unclassified
    Unknown,
}

impl fmt::Display for AgentIntentType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AgentIntentType::Transfer => write!(f, "transfer"),
            AgentIntentType::Swap => write!(f, "swap"),
            AgentIntentType::AddLiquidity => write!(f, "add_liquidity"),
            AgentIntentType::RemoveLiquidity => write!(f, "remove_liquidity"),
            AgentIntentType::Lending => write!(f, "lending"),
            AgentIntentType::Staking => write!(f, "staking"),
            AgentIntentType::Nft => write!(f, "nft"),
            AgentIntentType::ContractCall => write!(f, "contract_call"),
            AgentIntentType::AiInference => write!(f, "ai_inference"),
            AgentIntentType::DataOperation => write!(f, "data_operation"),
            AgentIntentType::Unknown => write!(f, "unknown"),
        }
    }
}

/// Execution runtime types
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ExecutionRuntime {
    /// Standard EVM execution
    Evm,
    /// Solana Virtual Machine execution
    Svm,
    /// Hybrid EVM + SVM execution
    Hybrid,
    /// Deferred execution (requires witness)
    Deferred,
}

impl fmt::Display for ExecutionRuntime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ExecutionRuntime::Evm => write!(f, "evm"),
            ExecutionRuntime::Svm => write!(f, "svm"),
            ExecutionRuntime::Hybrid => write!(f, "hybrid"),
            ExecutionRuntime::Deferred => write!(f, "deferred"),
        }
    }
}

/// Agent metadata attached to transactions
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentMetadata {
    /// Intent type classification
    pub intent_type: AgentIntentType,
    
    /// Confidence score for classification
    pub confidence: f64,
    
    /// Preferred execution runtime
    pub runtime: ExecutionRuntime,
    
    /// Context data for intent execution
    pub context: Option<String>,
    
    /// RAG-enhanced information
    pub rag_context: Option<String>,
    
    /// Execution hints for optimization
    pub hints: Vec<String>,
}

impl Default for AgentMetadata {
    fn default() -> Self {
        Self {
            intent_type: AgentIntentType::Unknown,
            confidence: 0.0,
            runtime: ExecutionRuntime::Evm,
            context: None,
            rag_context: None,
            hints: Vec::new(),
        }
    }
}

/// Witness data for stateless execution
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExecutionWitness {
    /// Block number this witness is valid for
    pub block_number: u64,
    
    /// State root at witness creation
    pub state_root: B256,
    
    /// Account proofs
    pub account_proofs: Vec<AccountProof>,
    
    /// Storage proofs
    pub storage_proofs: Vec<StorageProof>,
    
    /// Code proofs
    pub code_proofs: Vec<CodeProof>,
}

/// Proof for account state
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccountProof {
    /// Account address
    pub address: Address,
    
    /// Merkle proof
    pub proof: Vec<u8>,
    
    /// Account data (if exists)
    pub account: Option<AccountData>,
}

/// Proof for storage slot
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StorageProof {
    /// Contract address
    pub address: Address,
    
    /// Storage key
    pub key: B256,
    
    /// Merkle proof
    pub proof: Vec<u8>,
    
    /// Storage value
    pub value: U256,
}

/// Proof for contract code
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CodeProof {
    /// Code hash
    pub code_hash: B256,
    
    /// Merkle proof
    pub proof: Vec<u8>,
    
    /// Bytecode
    pub code: Vec<u8>,
}

/// Account data for proofs
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccountData {
    /// Account nonce
    pub nonce: u64,
    
    /// Account balance
    pub balance: U256,
    
    /// Storage root hash
    pub storage_root: B256,
    
    /// Code hash
    pub code_hash: B256,
}

/// SVM program execution result
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SvmExecutionResult {
    /// Program ID that was executed
    pub program_id: B256,
    
    /// Execution success
    pub success: bool,
    
    /// Gas consumed
    pub gas_used: u64,
    
    /// Return data
    pub return_data: Vec<u8>,
    
    /// Logs generated
    pub logs: Vec<String>,
    
    /// State changes
    pub state_changes: Vec<StateChange>,
}

/// State change from execution
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StateChange {
    /// Address that changed
    pub address: Address,
    
    /// Storage changes
    pub storage_changes: Vec<(B256, U256, U256)>, // (key, old_value, new_value)
    
    /// Balance change
    pub balance_change: Option<(U256, U256)>, // (old_balance, new_balance)
    
    /// Code change
    pub code_change: Option<(B256, B256)>, // (old_code_hash, new_code_hash)
}

/// Error types for Monmouth primitives
#[derive(Debug, thiserror::Error)]
pub enum MonmouthError {
    #[error("Invalid agent metadata: {0}")]
    InvalidAgentMetadata(String),
    
    #[error("Invalid witness: {0}")]
    InvalidWitness(String),
    
    #[error("Execution failed: {0}")]
    ExecutionFailed(String),
    
    #[error("Unsupported runtime: {0}")]
    UnsupportedRuntime(ExecutionRuntime),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_agent_intent_type_display() {
        assert_eq!(AgentIntentType::Transfer.to_string(), "transfer");
        assert_eq!(AgentIntentType::Swap.to_string(), "swap");
        assert_eq!(AgentIntentType::AiInference.to_string(), "ai_inference");
    }

    #[test]
    fn test_execution_runtime_display() {
        assert_eq!(ExecutionRuntime::Evm.to_string(), "evm");
        assert_eq!(ExecutionRuntime::Svm.to_string(), "svm");
        assert_eq!(ExecutionRuntime::Hybrid.to_string(), "hybrid");
    }

    #[test]
    fn test_agent_metadata_default() {
        let metadata = AgentMetadata::default();
        assert_eq!(metadata.intent_type, AgentIntentType::Unknown);
        assert_eq!(metadata.confidence, 0.0);
        assert_eq!(metadata.runtime, ExecutionRuntime::Evm);
        assert!(metadata.context.is_none());
        assert!(metadata.hints.is_empty());
    }

    #[test]
    fn test_serialization() {
        let metadata = AgentMetadata {
            intent_type: AgentIntentType::Swap,
            confidence: 0.95,
            runtime: ExecutionRuntime::Hybrid,
            context: Some("swap USDC for ETH".to_string()),
            rag_context: Some("similar swap executed successfully".to_string()),
            hints: vec!["use_1inch".to_string(), "slippage_0.5%".to_string()],
        };

        let serialized = serde_json::to_string(&metadata).unwrap();
        let deserialized: AgentMetadata = serde_json::from_str(&serialized).unwrap();
        
        assert_eq!(deserialized.intent_type, metadata.intent_type);
        assert_eq!(deserialized.confidence, metadata.confidence);
        assert_eq!(deserialized.runtime, metadata.runtime);
        assert_eq!(deserialized.context, metadata.context);
        assert_eq!(deserialized.hints, metadata.hints);
    }

    #[test]
    fn test_execution_witness() {
        let witness = ExecutionWitness {
            block_number: 100,
            state_root: B256::ZERO,
            account_proofs: vec![],
            storage_proofs: vec![],
            code_proofs: vec![],
        };

        assert_eq!(witness.block_number, 100);
        assert_eq!(witness.state_root, B256::ZERO);
        assert!(witness.account_proofs.is_empty());
    }

    #[test]
    fn test_svm_execution_result() {
        let result = SvmExecutionResult {
            program_id: B256::from([1; 32]),
            success: true,
            gas_used: 21000,
            return_data: vec![1, 2, 3, 4],
            logs: vec!["executed successfully".to_string()],
            state_changes: vec![],
        };

        assert_eq!(result.program_id, B256::from([1; 32]));
        assert!(result.success);
        assert_eq!(result.gas_used, 21000);
        assert_eq!(result.return_data, vec![1, 2, 3, 4]);
    }
}
