use crate::{
    ConsensusInterface, EngineApi, EngineError, PayloadBuilderState, TransitionConfiguration,
};
use alloy_primitives::B256;
use alloy_rpc_types::{
    engine::{ExecutionPayloadV3, ForkchoiceState, ForkchoiceUpdated, PayloadAttributes, PayloadStatus, PayloadStatusEnum},
};
use jsonrpsee::core::{async_trait, RpcResult};
use parking_lot::RwLock;
use std::{collections::HashMap, sync::Arc, time::SystemTime};
use tracing::{debug, info, warn};

/// Implementation of the Engine API
pub struct EngineApiImpl {
    /// Consensus interface for communicating with the CL
    consensus: Arc<dyn ConsensusInterface>,
    
    /// Pending payload builders
    pending_payloads: RwLock<HashMap<B256, PayloadBuilderState>>,
    
    /// Current transition configuration
    transition_config: RwLock<TransitionConfiguration>,
}

impl EngineApiImpl {
    /// Create new Engine API implementation
    pub fn new(consensus: Arc<dyn ConsensusInterface>) -> Self {
        Self {
            consensus,
            pending_payloads: RwLock::new(HashMap::new()),
            transition_config: RwLock::new(TransitionConfiguration::default()),
        }
    }
    
    /// Generate a new payload ID
    fn generate_payload_id(&self, attributes: &PayloadAttributes) -> B256 {
        // Simple payload ID generation - in production this should be more sophisticated
        let mut hasher = alloy_primitives::keccak256(format!(
            "{}:{}:{}",
            attributes.timestamp,
            attributes.prev_randao,
            attributes.suggested_fee_recipient
        ).as_bytes());
        hasher
    }
}

#[async_trait]
impl EngineApi for EngineApiImpl {
    async fn fork_choice_updated_v3(
        &self,
        fork_choice_state: ForkchoiceState,
        payload_attributes: Option<PayloadAttributes>,
    ) -> RpcResult<ForkchoiceUpdated> {
        info!(
            head_hash = %fork_choice_state.head_block_hash,
            safe_hash = %fork_choice_state.safe_block_hash,
            finalized_hash = %fork_choice_state.finalized_block_hash,
            has_attributes = payload_attributes.is_some(),
            "Received forkchoice update"
        );

        // Validate fork choice state
        if fork_choice_state.head_block_hash == B256::ZERO {
            return Err(EngineError::InvalidForkChoice(
                "Head block hash cannot be zero".to_string(),
            ).into());
        }

        let mut response = ForkchoiceUpdated {
            payload_status: PayloadStatus {
                status: PayloadStatusEnum::Valid,
                latest_valid_hash: Some(fork_choice_state.head_block_hash),
                validation_error: None,
            },
            payload_id: None,
        };

        // If payload attributes are provided, prepare for block building
        if let Some(attributes) = payload_attributes {
            let payload_id = self.generate_payload_id(&attributes);
            
            // Store the payload builder state
            let builder_state = PayloadBuilderState {
                attributes: attributes.clone(),
                payload: None,
                requested_at: SystemTime::now(),
                status: response.payload_status.clone(),
            };
            
            self.pending_payloads.write().insert(payload_id, builder_state);
            response.payload_id = Some(payload_id);
            
            debug!(payload_id = %payload_id, "Created new payload builder");
        }

        // Notify consensus layer of fork choice update
        let event = crate::ConsensusEvent::ForkChoiceUpdated {
            head_hash: fork_choice_state.head_block_hash,
            safe_hash: fork_choice_state.safe_block_hash,
            finalized_hash: fork_choice_state.finalized_block_hash,
        };
        
        if let Err(e) = self.consensus.send_consensus_event(event) {
            warn!(error = %e, "Failed to send fork choice update to consensus");
        }

        Ok(response)
    }

    async fn new_payload_v3(&self, payload: ExecutionPayloadV3) -> RpcResult<PayloadStatus> {
        info!(
            block_hash = %payload.block_hash,
            block_number = %payload.block_number,
            parent_hash = %payload.parent_hash,
            "Received new payload"
        );

        // Basic payload validation
        if payload.block_hash == B256::ZERO {
            return Ok(PayloadStatus {
                status: PayloadStatusEnum::Invalid,
                latest_valid_hash: None,
                validation_error: Some("Block hash cannot be zero".to_string()),
            });
        }

        // In a real implementation, this would:
        // 1. Validate the payload structure
        // 2. Execute the block
        // 3. Update the state
        // 4. Return the appropriate status

        // For now, just accept all payloads as valid
        let status = PayloadStatus {
            status: PayloadStatusEnum::Valid,
            latest_valid_hash: Some(payload.block_hash),
            validation_error: None,
        };

        // Notify consensus layer
        let event = crate::ConsensusEvent::BlockFinalized {
            block_hash: payload.block_hash,
            block_number: payload.block_number,
        };
        
        if let Err(e) = self.consensus.send_consensus_event(event) {
            warn!(error = %e, "Failed to send block finalized event to consensus");
        }

        Ok(status)
    }

    async fn get_payload_v3(&self, payload_id: B256) -> RpcResult<ExecutionPayloadV3> {
        debug!(payload_id = %payload_id, "Retrieving payload");

        let payload = {
            let pending = self.pending_payloads.read();
            pending.get(&payload_id).and_then(|state| state.payload.clone())
        };

        match payload {
            Some(payload) => Ok(payload),
            None => {
                // If we don't have a built payload, create a minimal one
                // In a real implementation, this would trigger block building
                warn!(payload_id = %payload_id, "Payload not found, creating minimal payload");
                
                // Create a minimal valid payload
                Ok(ExecutionPayloadV3 {
                    parent_hash: B256::ZERO,
                    fee_recipient: Default::default(),
                    state_root: B256::ZERO,
                    receipts_root: B256::ZERO,
                    logs_bloom: Default::default(),
                    prev_randao: B256::ZERO,
                    block_number: 1,
                    gas_limit: 30_000_000,
                    gas_used: 0,
                    timestamp: SystemTime::now()
                        .duration_since(SystemTime::UNIX_EPOCH)
                        .unwrap()
                        .as_secs(),
                    extra_data: Default::default(),
                    base_fee_per_gas: 1_000_000_000u64.into(), // 1 gwei
                    block_hash: payload_id, // Use payload_id as block hash for simplicity
                    transactions: vec![],
                    withdrawals: Some(vec![]),
                    blob_gas_used: Some(0),
                    excess_blob_gas: Some(0),
                    parent_beacon_block_root: Some(B256::ZERO),
                })
            }
        }
    }

    async fn exchange_transition_configuration_v1(
        &self,
        config: TransitionConfiguration,
    ) -> RpcResult<TransitionConfiguration> {
        debug!(
            ttd = %config.terminal_total_difficulty,
            terminal_hash = %config.terminal_block_hash,
            terminal_number = config.terminal_block_number,
            "Exchanging transition configuration"
        );

        // Update our configuration
        *self.transition_config.write() = config.clone();

        // Return our configuration (in this case, the same as received)
        Ok(config)
    }
}

impl EngineApiImpl {
    /// Get current transition configuration
    pub fn get_transition_config(&self) -> TransitionConfiguration {
        self.transition_config.read().clone()
    }
    
    /// Get number of pending payloads
    pub fn pending_payloads_count(&self) -> usize {
        self.pending_payloads.read().len()
    }
    
    /// Clean up old payloads
    pub fn cleanup_old_payloads(&self, max_age: std::time::Duration) {
        let cutoff = SystemTime::now() - max_age;
        let mut pending = self.pending_payloads.write();
        
        pending.retain(|_, state| state.requested_at > cutoff);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::consensus::MockConsensusInterface;
    use alloy_primitives::{Address, B256};
    use std::time::SystemTime;

    #[tokio::test]
    async fn test_fork_choice_updated_v3() {
        let consensus = Arc::new(MockConsensusInterface::new());
        let api = EngineApiImpl::new(consensus);

        let fork_choice_state = ForkchoiceState {
            head_block_hash: B256::from([1; 32]),
            safe_block_hash: B256::from([2; 32]),
            finalized_block_hash: B256::from([3; 32]),
        };

        let result = api.fork_choice_updated_v3(fork_choice_state, None).await;
        assert!(result.is_ok());
        
        let response = result.unwrap();
        assert_eq!(response.payload_status.status, PayloadStatusEnum::Valid);
        assert!(response.payload_id.is_none());
    }

    #[tokio::test]
    async fn test_fork_choice_updated_with_attributes() {
        let consensus = Arc::new(MockConsensusInterface::new());
        let api = EngineApiImpl::new(consensus);

        let fork_choice_state = ForkchoiceState {
            head_block_hash: B256::from([1; 32]),
            safe_block_hash: B256::from([2; 32]),
            finalized_block_hash: B256::from([3; 32]),
        };

        let attributes = PayloadAttributes {
            timestamp: 1000,
            prev_randao: B256::ZERO,
            suggested_fee_recipient: Address::ZERO,
            withdrawals: Some(vec![]),
            parent_beacon_block_root: Some(B256::ZERO),
        };

        let result = api.fork_choice_updated_v3(fork_choice_state, Some(attributes)).await;
        assert!(result.is_ok());
        
        let response = result.unwrap();
        assert_eq!(response.payload_status.status, PayloadStatusEnum::Valid);
        assert!(response.payload_id.is_some());
        assert_eq!(api.pending_payloads_count(), 1);
    }

    #[tokio::test]
    async fn test_new_payload_v3() {
        let consensus = Arc::new(MockConsensusInterface::new());
        let api = EngineApiImpl::new(consensus);

        let payload = ExecutionPayloadV3 {
            parent_hash: B256::from([1; 32]),
            fee_recipient: Address::ZERO,
            state_root: B256::from([2; 32]),
            receipts_root: B256::from([3; 32]),
            logs_bloom: Default::default(),
            prev_randao: B256::ZERO,
            block_number: 1,
            gas_limit: 30_000_000,
            gas_used: 0,
            timestamp: 1000,
            extra_data: Default::default(),
            base_fee_per_gas: 1_000_000_000u64.into(),
            block_hash: B256::from([4; 32]),
            transactions: vec![],
            withdrawals: Some(vec![]),
            blob_gas_used: Some(0),
            excess_blob_gas: Some(0),
            parent_beacon_block_root: Some(B256::ZERO),
        };

        let result = api.new_payload_v3(payload).await;
        assert!(result.is_ok());
        
        let status = result.unwrap();
        assert_eq!(status.status, PayloadStatusEnum::Valid);
    }
}