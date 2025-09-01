# 1. Setup the project
./setup

# 2. Build the program
anchor build

# 3. Deploy to devnet
anchor deploy --provider.cluster devnet

# 4. Initialize the vault
npm run init:vault

# 5. Setup initial strategies
npm run setup:strategies

# 6. Start the keeper bot (auto-compounds every hour)
npm run run:keeper

# 7. Monitor vault performance
npm run monitor




# compile the program only
anchor build --no-idl

# then generate the IDL with a nightly that still works
RUSTUP_TOOLCHAIN=nightly-2025-04-01 anchor idl build \
  -o target/idl/decentralized_vault.json \
  -t target/types/decentralized_vault.ts





#fix
# 1. First, update yarn dependencies
yarn upgrade @coral-xyz/anchor@0.31.1

# 2. Clean the build artifacts
anchor clean
rm -rf target

# 3. If you still have issues, ensure Anchor CLI is updated
avm install 0.31.1
avm use 0.31.1

# 4. Rebuild the project
anchor build


If you don't have avm (Anchor Version Manager) installed, you can install it with:
bashcargo install --git https://github.com/coral-xyz/anchor avm --force
Alternative quick fix if you just want to proceed without updating everything:
bash# Just update the package to match CLI
yarn upgrade @coral-xyz/anchor@0.31.1
yarn upgrade @solana/web3.js@^1.95.0
yarn upgrade @solana/spl-token@^0.4.0

# Then rebuild
anchor build









echo "📛 Stopping any running processes..."
pkill -f "anchor" 2>/dev/null || true
pkill -f "solana-test-validator" 2>/dev/null || true

# 2. Clean Anchor build artifacts
echo "🗑️  Cleaning Anchor artifacts..."
anchor clean 2>/dev/null || true

# 3. Remove ALL build and lock files
echo "🔥 Removing all build artifacts and lock files..."
rm -rf target/
rm -rf node_modules/
rm -rf dist/
rm -rf .anchor/
rm -f Cargo.lock
rm -f yarn.lock
rm -f package-lock.json
rm -f pnpm-lock.yaml

# 4. Clean Rust/Cargo cache for this project
echo "🦀 Cleaning Cargo cache..."
cargo clean 2>/dev/null || true

# 5. Remove any generated IDL files
echo "📄 Removing generated files..."
rm -rf target/types/
rm -rf target/idl/
rm -rf target/deploy/
rm -f programs/**/Cargo.lock

# 6. Clear local Solana test ledger
echo "⛓️  Clearing test ledger..."
rm -rf test-ledger/
rm -rf .anchor/test-ledger/

# 7. Install/Update Anchor CLI to correct version
echo "⚓ Setting up Anchor CLI v0.31.1..."
if command -v avm &> /dev/null; then
    avm install 0.31.1
    avm use 0.31.1
else
    echo "Installing AVM (Anchor Version Manager)..."
    cargo install --git https://github.com/coral-xyz/anchor avm --force
    avm install 0.31.1
    avm use 0.31.1
fi

# 8. Verify Rust toolchain
echo "🔧 Verifying Rust toolchain..."
rustup update
rustup component add rustfmt clippy


# 9. Update package.json with correct versions
echo "📦 Updating package.json..."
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
    "clean": "anchor clean && rm -rf node_modules target Cargo.lock yarn.lock"
  },
  "dependencies": {
    "@coral-xyz/anchor": "0.31.1",
    "@solana/web3.js": "^1.95.0",
    "@solana/spl-token": "^0.4.0",
    "@pythnetwork/client": "^2.19.0",
    "@switchboard-xyz/solana.js": "^3.0.0",
    "@meteora-ag/dlmm": "^1.0.0",
    "cross-fetch": "^4.0.0",
    "bs58": "^5.0.0",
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
  },
  "resolutions": {
    "@coral-xyz/anchor": "0.31.1"
  }
}
EOF

# 10. Install fresh dependencies with yarn
echo "📥 Installing fresh dependencies..."
yarn install --frozen-lockfile 2>/dev/null || yarn install

# 11. Verify all versions match
echo ""
echo "✅ Version Verification:"
echo "========================"

ANCHOR_CLI_VERSION=$(anchor --version | cut -d ' ' -f 2)

ANCHOR_PKG_VERSION=$(node -e "console.log(require('./package.json').dependencies['@coral-xyz/anchor'])")


echo "Anchor CLI: $ANCHOR_CLI_VERSION"
echo "Anchor Package: $ANCHOR_PKG_VERSION"
echo "Node: $(node --version)"
echo "Yarn: $(yarn --version)"
echo "Rustc: $(rustc --version)"
echo "Solana: $(solana --version 2>/dev/null || echo 'Not installed')"


# 12. Check if versions match
if [ "$ANCHOR_CLI_VERSION" != "0.31.1" ]; then
    echo "⚠️  WARNING: Anchor CLI version mismatch!"
    echo "   Run: avm use 0.31.1"
fi

# 13. Build the project
echo ""
echo "🔨 Building the project..."


anchor build

# 14. Check build status
if [ $? -eq 0 ]; then
    echo ""
    echo "✅ Build successful!"
    echo ""
    echo "📊 Build Summary:"
    echo "=================="
    ls -la target/deploy/*.so 2>/dev/null | awk '{print "   Program: " $9 " (" $5 " bytes)"}'
    echo ""
    echo "Next steps:"
    echo "1. Run 'anchor test' to test the contracts"
    echo "2. Run 'anchor deploy --provider.cluster devnet' to deploy"
    echo "3. Run 'npm run init:vault' to initialize the vault"
else
    echo ""
    echo "❌ Build failed! Please check the error messages above."
    echo ""
    echo "Common fixes:"
    echo "1. Ensure Rust is updated: rustup update"
    echo "2. Check Anchor CLI: avm use 0.31.1"
    echo "3. Verify Solana CLI: solana --version"
    echo "4. Check program errors in programs/decentralized_vault/src/lib.rs"
fi

echo ""
echo "💡 Tip: If you still have issues, try:"
echo "   cargo clean"
echo "   rm -rf ~/.cargo/registry/cache"
echo "   rm -rf ~/.cargo/git/checkouts"
echo "   yarn cache clean"
echo "   Then run this script again"