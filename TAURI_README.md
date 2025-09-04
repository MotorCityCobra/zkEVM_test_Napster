# Napster Tauri Frontend

This project now includes a Tauri desktop application frontend for the Napster audio royalty system.

## What is Tauri?

Tauri is a framework for building tiny, blazingly fast binaries for all major desktop platforms. It combines your existing Rust backend with a web frontend to create cross-platform desktop applications.

## Project Structure

```
zkEVM_test_Napster/
├── src/                    # Your existing Rust backend
├── src-tauri/             # Tauri backend (new)
│   ├── src/main.rs        # Tauri main application
│   ├── Cargo.toml         # Tauri dependencies
│   └── tauri.conf.json    # Tauri configuration
├── frontend/               # Web frontend (new)
│   └── index.html         # Main UI
└── Cargo.toml             # Workspace configuration
```

## Features

- **Desktop App**: Native Windows executable with web-based UI
- **Audio Upload**: Drag & drop audio file support
- **Blockchain Integration**: Uses your existing royalty system
- **Smart Contract Management**: Deploy and manage contracts
- **Cross-Platform**: Works on Windows, macOS, and Linux

## How to Run

### Development Mode
```bash
# Build and run the Tauri app
cargo tauri dev
```

### Build for Production
```bash
# Create a distributable executable
cargo tauri build
```

The executable will be created in `src-tauri/target/release/bundle/`.

## Frontend Features

1. **Audio File Selection**: Click or drag & drop audio files
2. **Work ID**: Unique identifier for your music
3. **Artist Address**: Ethereum address for royalty payments
4. **Payment Amount**: ETH amount to send
5. **Chain Selection**: Choose blockchain network
6. **RPC Configuration**: Set your blockchain node
7. **Private Key**: Your wallet for transactions

## Security Notes

- **Private Keys**: Never share your private keys
- **Test Networks**: Use testnets (Sepolia, Mumbai) for development
- **Small Amounts**: Start with small payment amounts
- **Environment Variables**: Consider using `.env` files for sensitive data

## Integration with Existing Code

The Tauri backend reuses your existing:
- `royalty_demo` library
- Audio fingerprinting system
- Smart contract deployment logic
- Index management system

## Next Steps

1. **Test on Testnet**: Use Sepolia or Mumbai testnets first
2. **Add Icons**: Replace placeholder icons in `src-tauri/icons/`
3. **Customize UI**: Modify `frontend/index.html` for your branding
4. **Add Features**: Extend the frontend with additional functionality

## Troubleshooting

- **Build Errors**: Ensure all dependencies are installed
- **RPC Issues**: Check your blockchain node connection
- **File Paths**: Ensure audio files are accessible
- **Network Issues**: Verify chain ID and RPC URL match

## Why Tauri?

- **Smaller Binaries**: Much smaller than Electron
- **Better Performance**: Native Rust backend
- **Security**: Sandboxed web frontend
- **Cross-Platform**: Single codebase for all platforms
- **Rust Integration**: Seamless with your existing Rust code
