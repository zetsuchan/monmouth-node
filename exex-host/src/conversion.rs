use crate::proto;
use reth_primitives::{Header as RethHeader, Block as RethBlock, Receipt as RethReceipt, Log as RethLog};

/// Convert Reth header to proto header
pub fn convert_header(header: &RethHeader) -> proto::Header {
    proto::Header {
        parent_hash: header.parent_hash.0.to_vec(),
        ommers_hash: header.ommers_hash.0.to_vec(),
        beneficiary: header.beneficiary.0.to_vec(),
        state_root: header.state_root.0.to_vec(),
        transactions_root: header.transactions_root.0.to_vec(),
        receipts_root: header.receipts_root.0.to_vec(),
        withdrawals_root: header.withdrawals_root.map(|h| h.0.to_vec()),
        logs_bloom: header.logs_bloom.0.to_vec(),
        difficulty: header.difficulty.to_be_bytes_vec(),
        number: header.number,
        gas_limit: header.gas_limit,
        gas_used: header.gas_used,
        timestamp: header.timestamp,
        mix_hash: header.mix_hash.0.to_vec(),
        nonce: header.nonce,
        base_fee_per_gas: header.base_fee_per_gas,
        blob_gas_used: header.blob_gas_used,
        excess_blob_gas: header.excess_blob_gas,
        parent_beacon_block_root: header.parent_beacon_block_root.map(|h| h.0.to_vec()),
        requests_root: header.requests_root.map(|h| h.0.to_vec()),
        extra_data: header.extra_data.to_vec(),
        hash: header.hash_slow().0.to_vec(),
    }
}

/// Convert Reth block to proto block
pub fn convert_block(block: &RethBlock) -> proto::Block {
    proto::Block {
        header: Some(convert_header(&block.header)),
        transactions: block.body.transactions.iter().map(|_| proto::Transaction::default()).collect(),
        ommers: Vec::new(),
        withdrawals: Vec::new(),
    }
}

/// Convert Reth receipt to proto receipt
pub fn convert_receipt(receipt: &RethReceipt) -> proto::Receipt {
    proto::Receipt {
        transaction_hash: Vec::new(),
        transaction_index: 0,
        block_number: 0,
        block_hash: Vec::new(),
        cumulative_gas_used: receipt.cumulative_gas_used,
        gas_used: 0,
        contract_address: None,
        logs: receipt.logs.iter().map(convert_log).collect(),
        logs_bloom: receipt.logs_bloom.0.to_vec(),
        status: if receipt.success { 1 } else { 0 },
    }
}

/// Convert Reth log to proto log
pub fn convert_log(log: &RethLog) -> proto::Log {
    proto::Log {
        address: log.address.0.to_vec(),
        topics: log.topics().iter().map(|t| t.0.to_vec()).collect(),
        data: log.data.data.to_vec(),
        block_number: 0,
        block_hash: Vec::new(),
        transaction_hash: Vec::new(),
        transaction_index: 0,
        log_index: 0,
        removed: false,
    }
}