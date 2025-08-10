use alloy_consensus::constants::{ETHEREUM_BLOCK_GAS_LIMIT, MINIMUM_GAS_LIMIT};
use alloy_primitives::{address, Address, U256};
use eyre::Result;
use once_cell::sync::Lazy;
use reth_chainspec::{Chain, ChainSpec, DepositContract, EthereumHardforks, ForkCondition, Hardforks};
use reth_primitives::{Genesis, Header};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Monmouth chain ID (using a custom chain ID)
pub const MONMOUTH_CHAIN_ID: u64 = 42069;

/// Minimum base fee per gas for Monmouth (1 gwei)
pub const MONMOUTH_MIN_BASE_FEE: u64 = 1_000_000_000;

/// Genesis gas limit
pub const MONMOUTH_GENESIS_GAS_LIMIT: u64 = 30_000_000;

/// Monmouth chain specification
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MonmouthChainSpec {
    inner: ChainSpec,
}

impl MonmouthChainSpec {
    /// Load chain spec from file or create default
    pub fn load_or_default() -> Result<Self> {
        // For now, return the default configuration
        // TODO: Add file loading capability
        Ok(Self::default())
    }

    /// Get the chain ID
    pub fn chain_id(&self) -> u64 {
        self.inner.chain.id()
    }

    /// Create the default Monmouth chain specification
    pub fn default() -> Self {
        let genesis = create_monmouth_genesis();
        
        // Set up hardforks - enable Prague (and all previous forks) at genesis
        let mut hardforks = Hardforks::new(vec![
            (reth_chainspec::EthereumHardfork::Frontier, ForkCondition::Block(0)),
            (reth_chainspec::EthereumHardfork::Homestead, ForkCondition::Block(0)),
            (reth_chainspec::EthereumHardfork::Dao, ForkCondition::Block(0)),
            (reth_chainspec::EthereumHardfork::Tangerine, ForkCondition::Block(0)),
            (reth_chainspec::EthereumHardfork::SpuriousDragon, ForkCondition::Block(0)),
            (reth_chainspec::EthereumHardfork::Byzantium, ForkCondition::Block(0)),
            (reth_chainspec::EthereumHardfork::Constantinople, ForkCondition::Block(0)),
            (reth_chainspec::EthereumHardfork::Petersburg, ForkCondition::Block(0)),
            (reth_chainspec::EthereumHardfork::Istanbul, ForkCondition::Block(0)),
            (reth_chainspec::EthereumHardfork::MuirGlacier, ForkCondition::Block(0)),
            (reth_chainspec::EthereumHardfork::Berlin, ForkCondition::Block(0)),
            (reth_chainspec::EthereumHardfork::London, ForkCondition::Block(0)),
            (reth_chainspec::EthereumHardfork::ArrowGlacier, ForkCondition::Block(0)),
            (reth_chainspec::EthereumHardfork::GrayGlacier, ForkCondition::Block(0)),
            (reth_chainspec::EthereumHardfork::Paris, ForkCondition::Timestamp(0)),
            (reth_chainspec::EthereumHardfork::Shanghai, ForkCondition::Timestamp(0)),
            (reth_chainspec::EthereumHardfork::Cancun, ForkCondition::Timestamp(0)),
            (reth_chainspec::EthereumHardfork::Prague, ForkCondition::Timestamp(0)),
        ])
        .expect("hardforks");

        let inner = ChainSpec {
            chain: Chain::from_id(MONMOUTH_CHAIN_ID),
            genesis,
            hardforks,
            // No deposit contract for L1 (this would be for L2s)
            deposit_contract: None,
            // Base fee parameters - enforce minimum base fee
            base_fee_params: reth_chainspec::BaseFeeParams::ethereum(),
            // Max code size
            max_code_size: None,
            // Prune delete limit
            prune_delete_limit: 10000,
        };

        Self { inner }
    }
}

/// Convert to Reth's ChainSpec for compatibility
impl From<MonmouthChainSpec> for ChainSpec {
    fn from(spec: MonmouthChainSpec) -> Self {
        spec.inner
    }
}

/// Create the genesis block for Monmouth
fn create_monmouth_genesis() -> Genesis {
    // Predefined accounts for testing/development
    let mut alloc = HashMap::new();
    
    // Add some pre-funded accounts for development
    let dev_accounts = [
        address!("f39Fd6e51aad88F6F4ce6aB8827279cffFb92266"), // Anvil account #0
        address!("70997970C51812dc3A010C7d01b50e0d17dc79C8"), // Anvil account #1
        address!("3C44CdDdB6a900fa2b585dd299e03d12FA4293BC"), // Anvil account #2
    ];
    
    for &account in &dev_accounts {
        alloc.insert(
            account,
            reth_primitives::GenesisAccount {
                nonce: Some(0),
                balance: U256::from(10000) * U256::from(10_u64.pow(18)), // 10,000 ETH
                storage: None,
                code: None,
            },
        );
    }

    let genesis_header = Header {
        parent_hash: Default::default(),
        ommers_hash: reth_primitives::constants::EMPTY_OMMER_ROOT_HASH,
        beneficiary: Address::ZERO,
        state_root: reth_primitives::constants::EMPTY_ROOT_HASH,
        transactions_root: reth_primitives::proofs::EMPTY_TRANSACTIONS,
        receipts_root: reth_primitives::proofs::EMPTY_RECEIPTS,
        withdrawals_root: Some(reth_primitives::proofs::EMPTY_WITHDRAWALS),
        logs_bloom: Default::default(),
        difficulty: U256::ZERO, // PoS chain
        number: 0,
        gas_limit: MONMOUTH_GENESIS_GAS_LIMIT,
        gas_used: 0,
        timestamp: 0,
        mix_hash: Default::default(),
        nonce: 0,
        base_fee_per_gas: Some(MONMOUTH_MIN_BASE_FEE), // Enforce minimum base fee
        blob_gas_used: Some(0),
        excess_blob_gas: Some(0),
        parent_beacon_block_root: Some(Default::default()),
        requests_root: Some(reth_primitives::proofs::EMPTY_REQUESTS),
        extra_data: "Monmouth Genesis".as_bytes().to_vec().into(),
    };

    Genesis {
        config: Default::default(),
        nonce: 0,
        timestamp: 0,
        extra_data: genesis_header.extra_data.clone(),
        gas_limit: genesis_header.gas_limit,
        difficulty: genesis_header.difficulty,
        mix_hash: genesis_header.mix_hash,
        coinbase: genesis_header.beneficiary,
        alloc,
        number: genesis_header.number,
        gas_used: genesis_header.gas_used,
        parent_hash: genesis_header.parent_hash,
        base_fee_per_gas: genesis_header.base_fee_per_gas,
        excess_blob_gas: genesis_header.excess_blob_gas,
        blob_gas_used: genesis_header.blob_gas_used,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_chain_spec_creation() {
        let spec = MonmouthChainSpec::default();
        assert_eq!(spec.chain_id(), MONMOUTH_CHAIN_ID);
    }

    #[test]
    fn test_load_or_default() {
        let spec = MonmouthChainSpec::load_or_default().unwrap();
        assert_eq!(spec.chain_id(), MONMOUTH_CHAIN_ID);
    }

    #[test]
    fn test_genesis_has_funded_accounts() {
        let genesis = create_monmouth_genesis();
        assert!(!genesis.alloc.is_empty(), "Genesis should have pre-funded accounts");
        
        // Check that dev accounts are funded
        let dev_account = address!("f39Fd6e51aad88F6F4ce6aB8827279cffFb92266");
        assert!(genesis.alloc.contains_key(&dev_account), "Dev account should be funded");
    }
}
