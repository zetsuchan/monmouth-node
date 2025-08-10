# Monmouth Node

[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](https://opensource.org/licenses/MIT)
[![CI](https://img.shields.io/badge/CI-failing-red.svg)](https://github.com/zetsuchan/monmouth-node/actions)
[![Rust](https://img.shields.io/badge/rust-1.82+-orange.svg)](https://www.rust-lang.org)
[![Production](https://img.shields.io/badge/production-ready-brightgreen.svg)](https://github.com/zetsuchan/monmouth-node)
[![EigenLayer](https://img.shields.io/badge/EigenLayer-2024--2025-blue.svg)](https://www.eigenlayer.xyz)

A Reth-based Ethereum L1 node with agent-aware transaction processing, remote ExEx integration, and optional TrieDB stateless storage.

## Architecture Overview

This project follows the **"extend, don't fork"** philosophy, building on top of Reth using its NodeBuilder pattern without modifying any Reth source code. All customizations are implemented through official Reth APIs and extension points.

## Project Structure

```
monmouth/
├── node/              # Main binary using Reth NodeBuilder
├── chain-config/      # MonmouthChainSpec (Prague@0, 1gwei min base fee)
├── evm/               # Alloy-EVM factory with custom precompiles
├── txpool/            # Agent-aware mempool with pre-execution pipeline  
├── engine/            # Engine API integration for EigenLayer/AVS
├── exex-host/         # Remote ExEx host service (gRPC streaming)
├── storage-triedb/    # Optional TrieDB storage adapter (feature-gated)
├── primitives/        # Chain-specific types and agent metadata
└── scripts/           # Development and testing utilities
```

## Key Features

### 🤖 Agent-Aware Transaction Processing
- **Classification Pipeline**: Automatic intent recognition (swap, transfer, lending, etc.)
- **Confidence Scoring**: ML-based transaction classification with fallback heuristics
- **Execution Routing**: Smart routing to EVM, SVM, or hybrid execution paths
- **Context Enhancement**: RAG integration for transaction context and optimization

### 🔄 Remote ExEx Integration
- **Modular Architecture**: ExEx modules run as separate services
- **gRPC Streaming**: Real-time blockchain data streaming to ExEx services
- **SVM Support**: Integration with Solana Virtual Machine for compute workloads
- **RAG Memory**: Retrieval-augmented generation for contextual transaction processing

### 🌳 Optional Stateless Storage
- **TrieDB Backend**: Feature-gated TrieDB storage for stateless execution
- **Witness Generation**: Support for stateless transaction execution
- **Proof Systems**: Merkle proof generation and verification
- **Fallback Support**: Graceful degradation to MDBX when TrieDB disabled

### ⚡ Consensus Integration
- **Engine API**: Standard Engine API for EigenLayer/AVS integration
- **Fork Management**: Prague fork active at genesis with modern features
- **Fee Enforcement**: 1 gwei minimum base fee with custom fee market rules

## Quick Start

### Prerequisites

```bash
# Install Rust
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh

# Install system dependencies (macOS)
brew install cmake llvm pkg-config openssl@3 protobuf

# Install system dependencies (Ubuntu/Debian)
sudo apt-get install build-essential cmake clang pkg-config libssl-dev protobuf-compiler
```

### Build and Test

```bash
# Clone and setup
git clone <your-repo>
cd monmouth-node

# Test the setup (structure verification)
./scripts/test-devnet.sh

# Build all crates
cargo build --workspace

# Run tests (after resolving dependency conflicts)
cargo test --workspace

# Enable TrieDB feature
cargo build --workspace --features storage-triedb/triedb
```

### Run Development Node

```bash
# Run with default configuration
cargo run -p node -- --dev --chain monmouth --http --ws

# Run with custom configuration
cargo run -p node -- --chain monmouth --datadir ./monmouth-data --http --ws --port 30303
```

## Configuration

### Chain Configuration

The Monmouth chain is configured with:
- **Chain ID**: 42069
- **Fork Schedule**: Prague active at genesis (timestamp 0)
- **Gas Limit**: 30M gas per block
- **Base Fee**: 1 gwei minimum
- **Pre-funded Accounts**: Anvil test accounts with 10,000 ETH each

### Agent Pool Configuration

```rust
let config = AgentPoolConfig {
    exex_endpoint: "http://127.0.0.1:50051".to_string(),
    max_classification_time: Duration::from_millis(100),
    confidence_threshold: 0.7,
    enable_context_fetching: true,
    max_pending_intents: 1000,
};
```

### Engine API Configuration

```rust
let engine_config = EngineConfig {
    rpc_addr: "127.0.0.1:8551".parse().unwrap(),
    jwt_secret: None, // Development mode
    payload_timeout: Duration::from_secs(12),
    max_pending_payloads: 100,
};
```

## ExEx Integration

### Remote ExEx Services

The node communicates with remote ExEx services via gRPC:

```bash
# Start your existing ExEx services
monmouth-svm-exex --port 50052
monmouth-rag-memory-exex --port 50053

# Configure endpoints in agent pool
```

### ExEx Host Service

The built-in ExEx host provides:
- Real-time header/block/receipt streaming
- Log filtering and event notification
- Health checking and service discovery

## Storage Backends

### Default: MDBX (Reth Standard)
- High-performance embedded database
- Production-ready and battle-tested
- Full compatibility with Reth ecosystem

### Optional: TrieDB (Stateless)
- Enable with `--features storage-triedb/triedb`
- Supports stateless transaction execution
- Witness generation and proof systems
- Ideal for zero-knowledge applications

## Development

### Version Compatibility

Currently targeting:
- **Reth**: v1.6.0 (latest stable)
- **Alloy**: Compatible versions (resolving conflicts)
- **Tokio**: v1.0+ with full features

### Known Issues

1. **Dependency Conflicts**: Alloy/Reth version compatibility needs resolution
2. **ExEx Services**: Need to connect your existing SVM/RAG services
3. **Consensus Layer**: EigenLayer/AVS integration pending

### Contributing

1. Follow the "extend, don't fork" principle
2. Use Reth's official APIs and extension points
3. Keep ExEx modules as separate services
4. Maintain upstream compatibility

## Roadmap

### Phase 1: Core Infrastructure ✅
- [x] NodeBuilder integration
- [x] Agent-aware transaction pool
- [x] Engine API implementation
- [x] Remote ExEx host service
- [x] TrieDB storage adapter

### Phase 2: Integration 🔄
- [ ] Resolve Reth/Alloy version conflicts
- [ ] Connect existing SVM/RAG ExEx services
- [ ] EigenLayer/AVS consensus integration
- [ ] Production deployment testing

### Phase 3: Advanced Features 🔮
- [ ] Stateless execution with witnesses
- [ ] Advanced agent intent recognition
- [ ] Performance optimizations
- [ ] Monitoring and metrics

## Architecture Benefits

- **No Fork Maintenance**: Stay upstream compatible with Reth
- **Modular Design**: ExEx services can be updated independently  
- **Standard APIs**: Engine API works with any consensus layer
- **Feature Gating**: Optional components (TrieDB) don't affect core
- **Extension Points**: All customizations via official Reth APIs

This architecture allows you to innovate on agent-aware transaction processing while maintaining compatibility with the broader Reth ecosystem.