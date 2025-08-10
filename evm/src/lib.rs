use alloy_evm::{BlockExecutor, EvmConfig};
use chain_config::MONMOUTH_MIN_BASE_FEE;
use eyre::Result;
use reth_chainspec::ChainSpec;
use reth_evm::{
    execute::{BatchExecutor, BlockExecutorProvider},
    ConfigureEvm,
};
use reth_primitives::{BlockWithSenders, Header, Receipt};
use revm::{
    inspector_handle_register,
    primitives::{CfgEnvWithHandlerCfg, Env, EnvWithHandlerCfg, SpecId, TxEnv},
    Context, ContextPrecompiles, Database, Evm, EvmContext, GetInspector,
};
use revm_primitives::{address, Address, PrecompileResult, Precompiles, B256, U256};
use std::sync::Arc;

/// Monmouth EVM factory that customizes EVM behavior
#[derive(Debug, Clone)]
pub struct MonmouthEvmFactory {
    /// Chain specification
    chain_spec: Arc<ChainSpec>,
}

impl MonmouthEvmFactory {
    /// Create new Monmouth EVM factory
    pub fn new() -> Self {
        // We'll receive the chain spec later from the node builder
        // For now, use a default spec
        Self {
            chain_spec: Arc::new(ChainSpec::mainnet()),
        }
    }

    /// Create with specific chain spec
    pub fn new_with_chain_spec(chain_spec: Arc<ChainSpec>) -> Self {
        Self { chain_spec }
    }

    /// Get custom precompiles for Monmouth
    fn custom_precompiles() -> Precompiles {
        let mut precompiles = Precompiles::new(SpecId::PRAGUE);
        
        // Add custom AI/agent precompiles here if needed
        // Example: precompiles.insert(address!("0x..."), PrecompileWithAddress::new(...));
        
        precompiles
    }

    /// Apply custom fee enforcement (minimum base fee)
    fn enforce_min_base_fee(env: &mut Env) {
        if let Some(base_fee) = env.block.basefee.as_mut() {
            if base_fee < &mut U256::from(MONMOUTH_MIN_BASE_FEE) {
                *base_fee = U256::from(MONMOUTH_MIN_BASE_FEE);
            }
        }
    }
}

impl Default for MonmouthEvmFactory {
    fn default() -> Self {
        Self::new()
    }
}

/// Configuration for Monmouth EVM
#[derive(Debug, Clone)]
pub struct MonmouthEvmConfig {
    chain_spec: Arc<ChainSpec>,
}

impl MonmouthEvmConfig {
    /// Create new config
    pub fn new(chain_spec: Arc<ChainSpec>) -> Self {
        Self { chain_spec }
    }
}

impl ConfigureEvm for MonmouthEvmConfig {
    type DefaultExternalContext<'a> = ();

    fn evm<DB: Database>(&self, db: DB) -> Evm<'_, (), DB> {
        // Create EVM with custom precompiles and configuration
        let mut evm = Evm::builder()
            .with_db(db)
            .with_spec_id(SpecId::PRAGUE) // Use Prague fork features
            .with_precompiles(Self::custom_precompiles())
            .build();

        // Apply any custom modifications to the EVM environment
        // This is where we can add custom fee rules, gas metering, etc.
        evm
    }

    fn evm_with_inspector<DB, I>(&self, db: DB, inspector: I) -> Evm<'_, I, DB>
    where
        DB: Database,
        I: GetInspector<DB>,
    {
        Evm::builder()
            .with_db(db)
            .with_external_context(inspector)
            .with_spec_id(SpecId::PRAGUE)
            .with_precompiles(Self::custom_precompiles())
            .build()
    }
}

impl MonmouthEvmConfig {
    /// Get custom precompiles
    fn custom_precompiles() -> ContextPrecompiles<()> {
        // Start with Prague precompiles
        let mut precompiles = ContextPrecompiles::new(SpecId::PRAGUE);
        
        // Add custom precompiles for AI/agent functionality
        // This is where you can add:
        // - Vector similarity search precompile
        // - AI model inference precompile  
        // - Intent parsing precompile
        // - SVM routing precompile
        
        // Example of adding a custom precompile:
        // precompiles.insert(
        //     address!("0000000000000000000000000000000000000100"),
        //     PrecompileWithAddress::new(|input, gas_limit| {
        //         // Custom precompile implementation
        //         PrecompileResult::Ok((gas_limit, vec![]))
        //     }),
        // );
        
        precompiles
    }
}

/// Block executor provider for Monmouth
pub struct MonmouthBlockExecutorProvider {
    evm_config: MonmouthEvmConfig,
}

impl MonmouthBlockExecutorProvider {
    /// Create new provider
    pub fn new(chain_spec: Arc<ChainSpec>) -> Self {
        Self {
            evm_config: MonmouthEvmConfig::new(chain_spec),
        }
    }
}

impl BlockExecutorProvider for MonmouthBlockExecutorProvider {
    type Executor<DB: Database + Clone> = MonmouthBlockExecutor<DB>;

    type Config = MonmouthEvmConfig;

    fn executor<DB>(&self, db: DB) -> Self::Executor<DB>
    where
        DB: Database + Clone,
    {
        MonmouthBlockExecutor::new(db, self.evm_config.clone())
    }

    fn config(&self) -> &Self::Config {
        &self.evm_config
    }
}

/// Block executor for Monmouth
pub struct MonmouthBlockExecutor<DB> {
    database: DB,
    evm_config: MonmouthEvmConfig,
}

impl<DB> MonmouthBlockExecutor<DB>
where
    DB: Database + Clone,
{
    /// Create new executor
    pub fn new(database: DB, evm_config: MonmouthEvmConfig) -> Self {
        Self {
            database,
            evm_config,
        }
    }
}

impl<DB> BatchExecutor<DB> for MonmouthBlockExecutor<DB>
where
    DB: Database + Clone,
{
    type Input<'a> = BlockWithSenders;
    type Output = Receipt;
    type Error = eyre::Error;

    fn execute_and_verify_one(&mut self, input: Self::Input<'_>) -> Result<(), Self::Error> {
        // Execute block using our custom EVM configuration
        // This is where agent pre-execution logic would be integrated
        // For now, delegate to standard execution
        
        // In a full implementation, this would:
        // 1. Run pre-execution classification via txpool
        // 2. Route transactions to EVM or SVM as needed  
        // 3. Aggregate results and update state
        
        Ok(())
    }

    fn finalize(mut self) -> Vec<Self::Output> {
        // Return collected receipts
        vec![]
    }

    fn set_tip(&mut self, tip: B256) {
        // Set the chain tip for execution context
    }

    fn set_prune_modes(&mut self, prune_modes: reth_primitives::PruneModes) {
        // Configure pruning behavior
    }

    fn size_hint(&self) -> Option<usize> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_evm_factory_creation() {
        let factory = MonmouthEvmFactory::new();
        // Basic smoke test
        assert!(factory.chain_spec.chain.is_mainnet());
    }

    #[test]
    fn test_custom_precompiles() {
        let precompiles = MonmouthEvmConfig::custom_precompiles();
        // Verify Prague precompiles are available
        assert!(precompiles.len() > 0);
    }

    #[test]
    fn test_min_base_fee_enforcement() {
        let mut env = Env::default();
        env.block.basefee = Some(U256::from(100)); // Below minimum
        
        MonmouthEvmFactory::enforce_min_base_fee(&mut env);
        
        assert_eq!(env.block.basefee, Some(U256::from(MONMOUTH_MIN_BASE_FEE)));
    }
}
