#!/bin/bash

# ============================================
# FIX ANCHOR VERSION MISMATCH
# ============================================

echo "🔧 Fixing Anchor version mismatch..."

# 1. Update package.json with correct versions
cat > package.json << 'EOF'
{
  "name": "decentralized-vault",
  "version": "1.0.0",
  "scripts": {
    "build": "anchor build",
    "test": "anchor test",
    "deploy:devnet": "anchor deploy --provider.cluster devnet",
    "deploy:mainnet": "anchor deploy --provider.cluster mainnet-beta",
    "migrate": "anchor migrate",
    "setup:strategies": "ts-node ./scripts/setup-strategies.ts",
    "init:vault": "ts-node ./scripts/initialize-vault.ts",
    "run:keeper": "ts-node ./scripts/keeper-bot.ts",
    "monitor": "ts-node ./scripts/monitor-vault.ts",
    "clean": "anchor clean",
    "idl:init": "anchor idl init",
    "idl:upgrade": "anchor idl upgrade"
  },
  "dependencies": {
    "@coral-xyz/anchor": "^0.31.1",
    "@solana/web3.js": "^1.95.0",
    "@solana/spl-token": "^0.4.0",
    "@pythnetwork/client": "^2.19.0",
    "@switchboard-xyz/solana.js": "^3.0.0",
    "@jup-ag/core": "^4.0.0",
    "@meteora-ag/dlmm": "^1.0.0",
    "dotenv": "^16.3.1",
    "bn.js": "^5.2.1"
  },
  "devDependencies": {
    "@types/bn.js": "^5.1.0",
    "@types/mocha": "^10.0.0",
    "@types/chai": "^4.3.0",
    "chai": "^4.3.0",
    "ts-mocha": "^10.0.0",
    "typescript": "^5.0.0",
    "ts-node": "^10.9.0",
    "prettier": "^3.0.0"
  }
}
EOF

# 2. Update Anchor.toml with proper configuration
cat > Anchor.toml << 'EOF'
[toolchain]
anchor_version = "0.31.1"

[features]
resolution = true
skip-lint = false

[programs.localnet]
decentralized_vault = "VauLT11111111111111111111111111111111111111"

[programs.devnet]
decentralized_vault = "VauLT11111111111111111111111111111111111111"

[programs.mainnet]
decentralized_vault = "VauLT11111111111111111111111111111111111111"

[registry]
url = "https://api.apr.dev"

[provider]
cluster = "devnet"
wallet = "~/.config/solana/id.json"

[scripts]
test = "yarn run ts-mocha -p ./tsconfig.json -t 1000000 tests/**/*.ts"

[workspace]
members = ["programs/*"]

[test]
startup_wait = 5000
shutdown_wait = 2000
upgrade_authority = "~/.config/solana/id.json"

[[test.genesis]]
address = "EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v"
program = "./deps/spl_token.so"

[[test.validator.clone]]
address = "metaqbxxUerdq28cj1RbAWkYQm3ybzjb6a8bt518x1s"
EOF

# 3. Create cargo workspace configuration
cat > Cargo.toml << 'EOF'
[workspace]
resolver = "2"
members = [
    "programs/*"
]

[profile.release]
overflow-checks = true
lto = "fat"
codegen-units = 1

[profile.release.build-override]
opt-level = 3
incremental = false
codegen-units = 1
EOF

# 4. Update the program's Cargo.toml with correct dependencies
cat > programs/decentralized_vault/Cargo.toml << 'EOF'
[package]
name = "decentralized-vault"
version = "0.1.0"
description = "Decentralized auto-compounding vault for Solana"
edition = "2021"

[lib]
crate-type = ["cdylib", "lib"]
name = "decentralized_vault"

[features]
no-entrypoint = []
no-idl = []
no-log-ix-name = []
cpi = ["no-entrypoint"]
default = []
test-sbf = []

[dependencies]
anchor-lang = { version = "0.31.1", features = ["init-if-needed"] }
anchor-spl = "0.31.1"
solana-program = "2.1.0"
spl-token = { version = "7.0.0", features = ["no-entrypoint"] }
spl-associated-token-account = { version = "6.0.0", features = ["no-entrypoint"] }
spl-token-2022 = { version = "5.0.0", features = ["no-entrypoint"] }
pyth-sdk-solana = "0.10.0"
switchboard-solana = "0.32.0"
borsh = "1.5.0"
num-derive = "0.4"
num-traits = "0.2"
thiserror = "2.0.0"

[dev-dependencies]
solana-program-test = "2.1.0"
solana-sdk = "2.1.0"
tokio = { version = "1.35.0", features = ["full"] }
EOF

# 5. Create TypeScript configuration
cat > tsconfig.json << 'EOF'
{
  "compilerOptions": {
    "target": "ES2020",
    "module": "commonjs",
    "lib": ["ES2020"],
    "declaration": true,
    "declarationMap": true,
    "sourceMap": true,
    "outDir": "./dist",
    "rootDir": "./",
    "strict": true,
    "esModuleInterop": true,
    "skipLibCheck": true,
    "forceConsistentCasingInFileNames": true,
    "resolveJsonModule": true,
    "moduleResolution": "node",
    "allowSyntheticDefaultImports": true,
    "experimentalDecorators": true,
    "emitDecoratorMetadata": true,
    "types": ["mocha", "chai", "node"]
  },
  "include": [
    "./scripts/**/*",
    "./tests/**/*",
    "./migrations/**/*"
  ],
  "exclude": [
    "node_modules",
    "dist"
  ]
}
EOF

# 6. Create prettier configuration
cat > .prettierrc << 'EOF'
{
  "semi": true,
  "trailingComma": "es5",
  "singleQuote": true,
  "printWidth": 100,
  "tabWidth": 2,
  "useTabs": false,
  "arrowParens": "avoid",
  "endOfLine": "lf"
}
EOF

# 7. Clean and reinstall dependencies
echo "📦 Cleaning and reinstalling dependencies..."

# Remove old dependencies
rm -rf node_modules package-lock.json yarn.lock target

# Install with yarn (recommended for Anchor)
yarn install

# 8. Install Anchor CLI if needed
echo "🔍 Checking Anchor CLI version..."
if ! command -v anchor &> /dev/null; then
    echo "📥 Installing Anchor CLI..."
    cargo install --git https://github.com/coral-xyz/anchor avm --force
    avm install 0.31.1
    avm use 0.31.1
else
    ANCHOR_VERSION=$(anchor --version | cut -d ' ' -f 2)
    if [ "$ANCHOR_VERSION" != "0.31.1" ]; then
        echo "📥 Updating Anchor CLI to 0.31.1..."
        avm install 0.31.1
        avm use 0.31.1
    fi
fi

# 9. Verify installations
echo ""
echo "✅ Version Check:"
echo "==================="
anchor --version
echo "Node: $(node --version)"
echo "Yarn: $(yarn --version)"
echo "Solana: $(solana --version)"

# 10. Build the project
echo ""
echo "🔨 Building the project..."
anchor build

echo ""
echo "✅ Setup complete! The project is now ready with:"
echo "   - Anchor CLI: 0.31.1"
echo "   - @coral-xyz/anchor: 0.31.1"
echo "   - All dependencies updated and aligned"
echo ""
echo "Next steps:"
echo "1. Run 'anchor test' to test the contracts"
echo "2. Run 'anchor deploy --provider.cluster devnet' to deploy"
echo "3. Run 'npm run init:vault' to initialize the vault"