use alloy_primitives::{B256, U256};
use alloy_rpc_types::{
    engine::{
        ExecutionPayloadV3, ForkchoiceState, ForkchoiceUpdated, PayloadAttributes,
        PayloadStatus, PayloadStatusEnum,
    },
    ExecutionPayloadV1,
};
use eyre::{Result, WrapErr};
use jsonrpsee::{
    core::{async_trait, RpcResult},
    proc_macros::rpc,
    server::{ServerBuilder, ServerHandle},
    types::ErrorCode,
};
use parking_lot::RwLock;
use reth_primitives::{Block, SealedBlock, SealedHeader};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    net::SocketAddr,
    sync::Arc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::sync::mpsc;
use tracing::{debug, error, info, warn};

pub mod api;
pub mod consensus;
pub mod service;

pub use api::EngineApiImpl;
pub use consensus::MonmouthConsensusInterface;
pub use service::EngineService;

/// Engine API RPC trait
#[rpc(server, client, namespace = "engine")]
pub trait EngineApi {
    /// Updates the forkchoice state and optionally provides payload attributes.
    #[method(name = "forkchoiceUpdatedV3")]
    async fn fork_choice_updated_v3(
        &self,
        fork_choice_state: ForkchoiceState,
        payload_attributes: Option<PayloadAttributes>,
    ) -> RpcResult<ForkchoiceUpdated>;

    /// Submits a new execution payload.
    #[method(name = "newPayloadV3")]
    async fn new_payload_v3(&self, payload: ExecutionPayloadV3) -> RpcResult<PayloadStatus>;

    /// Retrieves a payload by its identifier.
    #[method(name = "getPayloadV3")]
    async fn get_payload_v3(&self, payload_id: B256) -> RpcResult<ExecutionPayloadV3>;

    /// Exchanges transition configuration.
    #[method(name = "exchangeTransitionConfigurationV1")]
    async fn exchange_transition_configuration_v1(
        &self,
        config: TransitionConfiguration,
    ) -> RpcResult<TransitionConfiguration>;
}

/// Transition configuration for the Engine API
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TransitionConfiguration {
    pub terminal_total_difficulty: U256,
    pub terminal_block_hash: B256,
    pub terminal_block_number: u64,
}

impl Default for TransitionConfiguration {
    fn default() -> Self {
        Self {
            terminal_total_difficulty: U256::ZERO, // PoS from genesis
            terminal_block_hash: B256::ZERO,
            terminal_block_number: 0,
        }
    }
}

/// Payload builder state
#[derive(Debug, Clone)]
pub struct PayloadBuilderState {
    /// Payload attributes
    pub attributes: PayloadAttributes,
    
    /// Built payload (if any)
    pub payload: Option<ExecutionPayloadV3>,
    
    /// When the payload was requested
    pub requested_at: SystemTime,
    
    /// Payload status
    pub status: PayloadStatus,
}

/// Engine service configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EngineConfig {
    /// RPC server address
    pub rpc_addr: SocketAddr,
    
    /// JWT secret for authentication (optional for development)
    pub jwt_secret: Option<String>,
    
    /// Payload building timeout
    pub payload_timeout: Duration,
    
    /// Maximum pending payloads
    pub max_pending_payloads: usize,
}

impl Default for EngineConfig {
    fn default() -> Self {
        Self {
            rpc_addr: "127.0.0.1:8551".parse().unwrap(),
            jwt_secret: None, // No JWT in development mode
            payload_timeout: Duration::from_secs(12),
            max_pending_payloads: 100,
        }
    }
}

/// Events that can be sent to the consensus layer
#[derive(Debug, Clone)]
pub enum ConsensusEvent {
    /// New block has been finalized
    BlockFinalized {
        block_hash: B256,
        block_number: u64,
    },
    
    /// Fork choice updated
    ForkChoiceUpdated {
        head_hash: B256,
        safe_hash: B256,
        finalized_hash: B256,
    },
    
    /// Payload built
    PayloadBuilt {
        payload_id: B256,
        block_hash: B256,
    },
}

/// Events from the consensus layer
#[derive(Debug, Clone)]
pub enum EngineEvent {
    /// Request to build a payload
    BuildPayload {
        payload_id: B256,
        attributes: PayloadAttributes,
    },
    
    /// Request to execute a payload
    ExecutePayload {
        payload: ExecutionPayloadV3,
    },
    
    /// Update fork choice
    UpdateForkChoice {
        state: ForkchoiceState,
    },
}

/// Interface for communicating with the consensus layer
pub trait ConsensusInterface: Send + Sync + 'static {
    /// Send an event to the consensus layer
    fn send_consensus_event(&self, event: ConsensusEvent) -> Result<()>;
    
    /// Receive events from the consensus layer
    fn recv_engine_events(&self) -> mpsc::Receiver<EngineEvent>;
}

/// Error types for the Engine API
#[derive(Debug, thiserror::Error)]
pub enum EngineError {
    #[error("Invalid payload: {0}")]
    InvalidPayload(String),
    
    #[error("Unknown payload ID: {0}")]
    UnknownPayload(B256),
    
    #[error("Invalid fork choice state: {0}")]
    InvalidForkChoice(String),
    
    #[error("Payload building failed: {0}")]
    PayloadBuildingFailed(String),
    
    #[error("Consensus error: {0}")]
    ConsensusError(String),
    
    #[error("Internal error: {0}")]
    Internal(#[from] eyre::Error),
}

impl From<EngineError> for jsonrpsee::core::Error {
    fn from(err: EngineError) -> Self {
        match err {
            EngineError::InvalidPayload(msg) => {
                jsonrpsee::core::Error::Custom(format!("Invalid payload: {}", msg))
            }
            EngineError::UnknownPayload(id) => {
                jsonrpsee::core::Error::Custom(format!("Unknown payload: {}", id))
            }
            EngineError::InvalidForkChoice(msg) => {
                jsonrpsee::core::Error::Custom(format!("Invalid fork choice: {}", msg))
            }
            EngineError::PayloadBuildingFailed(msg) => {
                jsonrpsee::core::Error::Custom(format!("Payload building failed: {}", msg))
            }
            EngineError::ConsensusError(msg) => {
                jsonrpsee::core::Error::Custom(format!("Consensus error: {}", msg))
            }
            EngineError::Internal(err) => {
                jsonrpsee::core::Error::Custom(format!("Internal error: {}", err))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_engine_config_default() {
        let config = EngineConfig::default();
        assert_eq!(config.rpc_addr.port(), 8551);
        assert!(config.jwt_secret.is_none());
        assert_eq!(config.payload_timeout, Duration::from_secs(12));
    }

    #[test]
    fn test_transition_config_default() {
        let config = TransitionConfiguration::default();
        assert_eq!(config.terminal_total_difficulty, U256::ZERO);
        assert_eq!(config.terminal_block_hash, B256::ZERO);
        assert_eq!(config.terminal_block_number, 0);
    }

    #[test]
    fn test_payload_builder_state_creation() {
        let attributes = PayloadAttributes {
            timestamp: 1000,
            prev_randao: B256::ZERO,
            suggested_fee_recipient: Default::default(),
            withdrawals: Some(vec![]),
            parent_beacon_block_root: Some(B256::ZERO),
        };

        let state = PayloadBuilderState {
            attributes: attributes.clone(),
            payload: None,
            requested_at: SystemTime::now(),
            status: PayloadStatus {
                status: PayloadStatusEnum::Valid,
                latest_valid_hash: Some(B256::ZERO),
                validation_error: None,
            },
        };

        assert_eq!(state.attributes.timestamp, 1000);
        assert!(state.payload.is_none());
    }
}
