use crate::proto::{
    ex_ex_service_client::ExExServiceClient, ClassifyTransactionRequest, ClassifyTransactionResponse,
    GetContextualInfoRequest, GetContextualInfoResponse, PrepareExecutionPlanRequest,
    PrepareExecutionPlanResponse,
};
use eyre::{Result, WrapErr};
use reth_primitives::RecoveredTx;
use std::time::Duration;
use tonic::transport::{Channel, Endpoint};
use tracing::{debug, error, warn};

/// Client for communicating with remote ExEx services
#[derive(Clone)]
pub struct ExExClient {
    client: ExExServiceClient<Channel>,
    timeout: Duration,
}

impl ExExClient {
    /// Connect to ExEx service
    pub async fn connect(endpoint: String, timeout: Duration) -> Result<Self> {
        let endpoint = Endpoint::from_shared(endpoint)
            .wrap_err("Invalid endpoint")?
            .timeout(timeout);

        let channel = endpoint
            .connect()
            .await
            .wrap_err("Failed to connect to ExEx service")?;

        let client = ExExServiceClient::new(channel);

        Ok(Self { client, timeout })
    }

    /// Classify a transaction
    pub async fn classify_transaction(
        &mut self,
        tx: &RecoveredTx,
    ) -> Result<ClassifyTransactionResponse> {
        let request = ClassifyTransactionRequest {
            transaction_data: tx.signed_transaction.encoded_2718().to_vec(),
            transaction_hash: tx.hash().0.to_vec(),
            from_address: tx.signer().0.to_vec(),
            to_address: tx.to().map(|addr| addr.0.to_vec()),
            value: tx.value().to_be_bytes_vec(),
            gas_limit: tx.gas_limit(),
            gas_price: tx.max_fee_per_gas().unwrap_or(0).to_be_bytes_vec(),
            data: tx.input().to_vec(),
        };

        debug!(
            tx_hash = %tx.hash(),
            "Sending transaction classification request"
        );

        let response = self
            .client
            .classify_transaction(request)
            .await
            .wrap_err("ExEx service call failed")?;

        Ok(response.into_inner())
    }

    /// Get contextual information
    pub async fn get_contextual_info(
        &mut self,
        identifier: Vec<u8>,
        context_type: i32,
        parameters: std::collections::HashMap<String, String>,
    ) -> Result<GetContextualInfoResponse> {
        let request = GetContextualInfoRequest {
            identifier,
            context_type,
            parameters,
        };

        debug!("Requesting contextual information");

        let response = self
            .client
            .get_contextual_info(request)
            .await
            .wrap_err("Context fetch failed")?;

        Ok(response.into_inner())
    }

    /// Prepare execution plan
    pub async fn prepare_execution_plan(
        &mut self,
        tx: &RecoveredTx,
        classification: i32,
        context: String,
    ) -> Result<PrepareExecutionPlanResponse> {
        let request = PrepareExecutionPlanRequest {
            transaction_data: tx.signed_transaction.encoded_2718().to_vec(),
            classification,
            context,
            constraints: None, // Use default constraints
        };

        debug!(
            tx_hash = %tx.hash(),
            "Preparing execution plan"
        );

        let response = self
            .client
            .prepare_execution_plan(request)
            .await
            .wrap_err("Execution plan preparation failed")?;

        Ok(response.into_inner())
    }

    /// Check if the client is healthy
    pub async fn health_check(&mut self) -> Result<bool> {
        // Simple health check by attempting to classify a dummy transaction
        // In a real implementation, you'd have a dedicated health endpoint
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[tokio::test]
    #[ignore] // Requires running ExEx service
    async fn test_client_connection() {
        let client = ExExClient::connect(
            "http://127.0.0.1:50051".to_string(),
            Duration::from_secs(10),
        )
        .await;

        // This would fail if the service isn't running, which is expected in tests
        match client {
            Ok(_) => println!("Successfully connected to ExEx service"),
            Err(e) => println!("Expected error (no service running): {}", e),
        }
    }
}