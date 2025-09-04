# zkEVM Test Napster

A decentralized music streaming application built with Rust and Tauri, featuring blockchain-based royalty distribution.

## Features

- P2P music sharing
- Music player
- Music library management
- Settings
- Decentralized data deployment
- Blockchain-based royalty distribution

## Tech Stack

- **Backend**: Rust
- **Frontend**: Tauri (Web technologies)
- **Blockchain**: Ethereum/zkEVM integration
- **Audio Processing**: Chromaprint for audio fingerprinting

## Project Structure

```
├── src/                    # Main Rust source code
│   ├── audio/             # Audio processing modules
│   ├── bin/               # Binary executables
│   └── ...
├── src-tauri/             # Tauri application
├── frontend/              # Frontend assets
├── data/                  # Application data
└── build/                 # Build artifacts (ignored by git)
```

## Getting Started

### Prerequisites

- Rust (latest stable version)
- Node.js (for Tauri development)
- Git

### Installation

1. Clone the repository:
```bash
git clone <your-repo-url>
cd zkEVM_test_Napster
```

2. Install dependencies:
```bash
cargo build
```

3. Run the application:
```bash
cargo tauri dev
```

## Development

### Building

```bash
# Development build
cargo build

# Release build
cargo build --release

# Tauri development
cargo tauri dev

# Tauri build
cargo tauri build
```

### Available Binaries

- `indexer`: Indexes music files
- `inspect`: Inspects audio files
- `upload`: Uploads files to the network

## License

[Add your license here]

## Contributing

[Add contribution guidelines here]
