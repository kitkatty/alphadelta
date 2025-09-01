// File: scripts/initialize-vault.ts

import * as anchor from "@coral-xyz/anchor";
import { Program, BN } from "@coral-xyz/anchor";
import { PublicKey, Keypair, SystemProgram } from "@solana/web3.js";
import { TOKEN_PROGRAM_ID, getAssociatedTokenAddress } from "@solana/spl-token";
import { DecentralizedVault } from "../target/types/decentralized_vault";
import * as dotenv from "dotenv";

dotenv.config();

const USDC_MINT = new PublicKey(process.env.USDC_MINT!);
const ONE_TOKEN_MINT = new PublicKey(process.env.ONE_TOKEN_MINT!);

async function initializeVault() {
    // Setup
    const provider = anchor.AnchorProvider.env();
    anchor.setProvider(provider);
    
    const program = anchor.workspace.DecentralizedVault as Program<DecentralizedVault>;
    const deployer = provider.wallet.publicKey;
    
    console.log("🚀 Initializing Decentralized Vault");
    console.log("Deployer:", deployer.toBase58());
    
    // Derive PDAs
    const [vaultPda, vaultBump] = PublicKey.findProgramAddressSync(
        [Buffer.from("vault"), USDC_MINT.toBuffer()],
        program.programId
    );
    
    const [vaultUsdcPda] = PublicKey.findProgramAddressSync(
        [Buffer.from("vault_usdc"), vaultPda.toBuffer()],
        program.programId
    );
    
    const [vaultOnePda] = PublicKey.findProgramAddressSync(
        [Buffer.from("vault_one"), vaultPda.toBuffer()],
        program.programId
    );
    
    // Initialize strategy allocations (starts empty, strategies added permissionlessly)
    const initialAllocations = Array(10).fill({
        strategy: PublicKey.default,
        allocationBps: 0,
        isActive: false,
        lastRebalance: 0,
    });
    
    // Vault parameters
    const vaultParams = {
        performanceFeeBps: new BN(1000), // 10%
        managementFeeBps: new BN(200),   // 2%
        oneBuybackBps: new BN(5000),     // 50% of fees
        initialAllocations,
    };
    
    try {
        // Initialize vault
        const tx = await program.methods
            .initializeVault(vaultParams)
            .accounts({
                vault: vaultPda,
                usdcMint: USDC_MINT,
                oneTokenMint: ONE_TOKEN_MINT,
                vaultUsdc: vaultUsdcPda,
                vaultOne: vaultOnePda,
                deployer,
                systemProgram: SystemProgram.programId,
                tokenProgram: TOKEN_PROGRAM_ID,
                rent: anchor.web3.SYSVAR_RENT_PUBKEY,
            })
            .rpc();
        
        console.log("✅ Vault initialized successfully!");
        console.log("Transaction signature:", tx);
        console.log("Vault address:", vaultPda.toBase58());
        console.log("\n📊 Vault Parameters:");
        console.log("- Performance Fee: 10%");
        console.log("- Management Fee: 2%");
        console.log("- ONE Buyback: 50% of fees");
        console.log("- Compound Frequency: 1 hour");
        console.log("- Lock Periods: 3-21 days");
        
        // Save vault address for other scripts
        const fs = require("fs");
        const vaultConfig = {
            vaultAddress: vaultPda.toBase58(),
            vaultUsdcAddress: vaultUsdcPda.toBase58(),
            vaultOneAddress: vaultOnePda.toBase58(),
            deploymentTime: new Date().toISOString(),
            network: provider.connection.rpcEndpoint,
        };
        
        fs.writeFileSync(
            "./vault-config.json",
            JSON.stringify(vaultConfig, null, 2)
        );
        
        console.log("\n💾 Vault configuration saved to vault-config.json");
        
    } catch (error) {
        console.error("❌ Error initializing vault:", error);
        throw error;
    }
}

// ============================================
// File: scripts/setup-strategies.ts
// ============================================

async function setupStrategies() {
    const provider = anchor.AnchorProvider.env();
    anchor.setProvider(provider);
    
    const program = anchor.workspace.DecentralizedVault as Program<DecentralizedVault>;
    const registrar = provider.wallet.publicKey;
    
    console.log("📦 Registering Initial Strategies");
    
    // Load vault config
    const fs = require("fs");
    const vaultConfig = JSON.parse(fs.readFileSync("./vault-config.json", "utf8"));
    const vaultPda = new PublicKey(vaultConfig.vaultAddress);
    
    // Define strategies to register
    const strategies = [
        {
            name: "Kamino USDC Lending",
            protocol: { kamino: {} },
            strategyType: { lending: {} },
            riskScore: 2,
            stakeAmount: new BN(100000 * 10**6), // 100k ONE stake
        },
        {
            name: "Meteora USDC-USDT DLMM",
            protocol: { meteora: {} },
            strategyType: { stableLp: {} },
            riskScore: 3,
            stakeAmount: new BN(150000 * 10**6),
        },
        {
            name: "Delta-Neutral SOL",
            protocol: { custom: new PublicKey("DeLTA11111111111111111111111111111111111111") },
            strategyType: { deltaNeutral: {} },
            riskScore: 3,
            stakeAmount: new BN(200000 * 10**6),
        },
        {
            name: "JitoSOL Liquid Staking",
            protocol: { custom: new PublicKey("Jito1111111111111111111111111111111111111111") },
            strategyType: { liquidStaking: {} },
            riskScore: 2,
            stakeAmount: new BN(100000 * 10**6),
        },
        {
            name: "MarginFi USDC Lending",
            protocol: { custom: new PublicKey("MFi11111111111111111111111111111111111111111") },
            strategyType: { lending: {} },
            riskScore: 2,
            stakeAmount: new BN(100000 * 10**6),
        },
    ];
    
    const registeredStrategies = [];
    
    for (let i = 0; i < strategies.length; i++) {
        const strategy = strategies[i];
        console.log(`\n📝 Registering strategy ${i + 1}/${strategies.length}: ${strategy.name}`);
        
        // Derive strategy PDA
        const [strategyPda] = PublicKey.findProgramAddressSync(
            [
                Buffer.from("strategy"),
                registrar.toBuffer(),
                new BN(i).toArrayLike(Buffer, "le", 8)
            ],
            program.programId
        );
        
        try {
            const tx = await program.methods
                .registerStrategy({
                    protocol: strategy.protocol,
                    strategyType: strategy.strategyType,
                    riskScore: strategy.riskScore,
                    stakeAmount: strategy.stakeAmount,
                })
                .accounts({
                    strategy: strategyPda,
                    registrarOne: await getAssociatedTokenAddress(ONE_TOKEN_MINT, registrar),
                    strategyStakeVault: await getStrategyStakeVault(strategyPda),
                    registrar,
                    systemProgram: SystemProgram.programId,
                    tokenProgram: TOKEN_PROGRAM_ID,
                })
                .rpc();
            
            console.log(`✅ Strategy registered: ${strategy.name}`);
            console.log(`   Address: ${strategyPda.toBase58()}`);
            console.log(`   Tx: ${tx}`);
            
            registeredStrategies.push({
                name: strategy.name,
                address: strategyPda.toBase58(),
                riskScore: strategy.riskScore,
                stakeAmount: strategy.stakeAmount.toString(),
            });
            
        } catch (error) {
            console.error(`❌ Failed to register ${strategy.name}:`, error);
        }
    }
    
    // Save strategy addresses
    const strategyConfig = {
        strategies: registeredStrategies,
        registrationTime: new Date().toISOString(),
    };
    
    fs.writeFileSync(
        "./strategies-config.json",
        JSON.stringify(strategyConfig, null, 2)
    );
    
    console.log("\n💾 Strategy configuration saved to strategies-config.json");
    console.log("\n🎯 Next step: Activate strategies with community votes");
}

// ============================================
// File: scripts/keeper-bot.ts
// ============================================

class KeeperBot {
    private program: Program<DecentralizedVault>;
    private provider: anchor.AnchorProvider;
    private vaultPda: PublicKey;
    private isRunning: boolean = false;
    
    constructor() {
        this.provider = anchor.AnchorProvider.env();
        anchor.setProvider(this.provider);
        this.program = anchor.workspace.DecentralizedVault as Program<DecentralizedVault>;
        
        // Load vault config
        const fs = require("fs");
        const vaultConfig = JSON.parse(fs.readFileSync("./vault-config.json", "utf8"));
        this.vaultPda = new PublicKey(vaultConfig.vaultAddress);
    }
    
    async start() {
        console.log("🤖 Starting Keeper Bot");
        console.log("Vault:", this.vaultPda.toBase58());
        console.log("Keeper:", this.provider.wallet.publicKey.toBase58());
        
        this.isRunning = true;
        
        // Run compound check every 5 minutes
        while (this.isRunning) {
            try {
                await this.checkAndCompound();
                await this.checkAndRebalance();
            } catch (error) {
                console.error("❌ Keeper error:", error);
            }
            
            // Wait 5 minutes
            await this.sleep(5 * 60 * 1000);
        }
    }
    
    async checkAndCompound() {
        const vault = await this.program.account.vault.fetch(this.vaultPda);
        const currentTime = Math.floor(Date.now() / 1000);
        const timeSinceLastCompound = currentTime - vault.lastCompoundTimestamp.toNumber();
        
        if (timeSinceLastCompound >= vault.compoundFrequency.toNumber()) {
            console.log("⏰ Compound needed, executing...");
            
            try {
                const tx = await this.program.methods
                    .autoCompound()
                    .accounts({
                        vault: this.vaultPda,
                        vaultUsdc: await this.getVaultUsdc(),
                        vaultOne: await this.getVaultOne(),
                        compounderUsdc: await this.getCompounderUsdc(),
                        compounder: this.provider.wallet.publicKey,
                        strategyAccounts: await this.getStrategyAccounts(),
                        dexProgram: await this.getDexProgram(),
                        tokenProgram: TOKEN_PROGRAM_ID,
                    })
                    .rpc();
                
                console.log("✅ Compound successful!");
                console.log("   Tx:", tx);
                console.log("   Epoch:", vault.currentEpoch.toNumber() + 1);
                
                // Log stats
                const updatedVault = await this.program.account.vault.fetch(this.vaultPda);
                console.log("📊 Vault Stats:");
                console.log("   Total Deposits:", updatedVault.totalDeposits.toString());
                console.log("   Total Yield Generated:", updatedVault.totalYieldGenerated.toString());
                
            } catch (error) {
                console.error("❌ Compound failed:", error);
            }
        } else {
            const timeUntilCompound = vault.compoundFrequency.toNumber() - timeSinceLastCompound;
            console.log(`⏳ Next compound in ${Math.floor(timeUntilCompound / 60)} minutes`);
        }
    }
    
    async checkAndRebalance() {
        const vault = await this.program.account.vault.fetch(this.vaultPda);
        const currentTime = Math.floor(Date.now() / 1000);
        const timeSinceLastRebalance = currentTime - vault.strategyAllocations[0].lastRebalance.toNumber();
        
        // Rebalance once per day
        if (timeSinceLastRebalance >= 86400) {
            console.log("⚖️ Rebalance needed, executing...");
            
            try {
                const tx = await this.program.methods
                    .rebalanceStrategies()
                    .accounts({
                        vault: this.vaultPda,
                        vaultUsdc: await this.getVaultUsdc(),
                        strategies: await this.getActiveStrategies(),
                        rebalancer: this.provider.wallet.publicKey,
                    })
                    .rpc();
                
                console.log("✅ Rebalance successful!");
                console.log("   Tx:", tx);
                
            } catch (error) {
                console.error("❌ Rebalance failed:", error);
            }
        }
    }
    
    private async getVaultUsdc(): Promise<PublicKey> {
        const [vaultUsdcPda] = PublicKey.findProgramAddressSync(
            [Buffer.from("vault_usdc"), this.vaultPda.toBuffer()],
            this.program.programId
        );
        return vaultUsdcPda;
    }
    
    private async getVaultOne(): Promise<PublicKey> {
        const [vaultOnePda] = PublicKey.findProgramAddressSync(
            [Buffer.from("vault_one"), this.vaultPda.toBuffer()],
            this.program.programId
        );
        return vaultOnePda;
    }
    
    private async getCompounderUsdc(): Promise<PublicKey> {
        return await getAssociatedTokenAddress(
            USDC_MINT,
            this.provider.wallet.publicKey
        );
    }
    
    private async getStrategyAccounts(): Promise<PublicKey[]> {
        // Load active strategies from config
        const fs = require("fs");
        const strategyConfig = JSON.parse(fs.readFileSync("./strategies-config.json", "utf8"));
        return strategyConfig.strategies.map((s: any) => new PublicKey(s.address));
    }
    
    private async getActiveStrategies(): Promise<PublicKey[]> {
        const vault = await this.program.account.vault.fetch(this.vaultPda);
        return vault.strategyAllocations
            .filter(s => s.isActive)
            .map(s => s.strategy);
    }
    
    private async getDexProgram(): Promise<PublicKey> {
        // Jupiter aggregator program
        return new PublicKey("JUP4Fb2cqiRUcaTHdrPC8h2gNsA2ETXiPDD33WcGuJB");
    }
    
    private async getStrategyStakeVault(strategy: PublicKey): Promise<PublicKey> {
        const [stakeVaultPda] = PublicKey.findProgramAddressSync(
            [Buffer.from("strategy_stake"), strategy.toBuffer()],
            this.program.programId
        );
        return stakeVaultPda;
    }
    
    private sleep(ms: number): Promise<void> {
        return new Promise(resolve => setTimeout(resolve, ms));
    }
    
    stop() {
        console.log("🛑 Stopping Keeper Bot");
        this.isRunning = false;
    }
}

// ============================================
// File: scripts/monitor-vault.ts
// ============================================

async function monitorVault() {
    const provider = anchor.AnchorProvider.env();
    anchor.setProvider(provider);
    
    const program = anchor.workspace.DecentralizedVault as Program<DecentralizedVault>;
    
    // Load vault config
    const fs = require("fs");
    const vaultConfig = JSON.parse(fs.readFileSync("./vault-config.json", "utf8"));
    const vaultPda = new PublicKey(vaultConfig.vaultAddress);
    
    console.log("📊 Vault Monitor Dashboard");
    console.log("=".repeat(50));
    
    // Fetch vault state
    const vault = await program.account.vault.fetch(vaultPda);
    
    // Calculate metrics
    const totalValueLocked = vault.totalDeposits.toNumber() / 10**6;
    const totalShares = vault.totalShares.toNumber();
    const currentEpoch = vault.currentEpoch;
    const totalYield = vault.totalYieldGenerated.toNumber() / 10**6;
    
    console.log("\n💰 Vault Metrics:");
    console.log(`   TVL: $${totalValueLocked.toLocaleString()} USDC`);
    console.log(`   Total Shares: ${totalShares.toLocaleString()}`);
    console.log(`   Current Epoch: ${currentEpoch}`);
    console.log(`   Total Yield Generated: $${totalYield.toLocaleString()} USDC`);
    
    // Calculate APY
    const timeSinceInception = Date.now() / 1000 - vault.inceptionTimestamp.toNumber();
    const daysActive = timeSinceInception / 86400;
    const apy = totalValueLocked > 0 
        ? (totalYield / totalValueLocked) * (365 / daysActive) * 100 
        : 0;
    
    console.log(`   Estimated APY: ${apy.toFixed(2)}%`);
    
    // Show strategy allocations
    console.log("\n📈 Strategy Allocations:");
    const activeStrategies = vault.strategyAllocations.filter(s => s.isActive);
    
    if (activeStrategies.length === 0) {
        console.log("   No active strategies");
    } else {
        for (const strategy of activeStrategies) {
            const allocation = strategy.allocationBps.toNumber() / 100;
            console.log(`   ${strategy.strategy.toBase58().slice(0, 8)}... : ${allocation}%`);
        }
    }
    
    // Show recent events
    console.log("\n📅 Recent Events:");
    
    // Subscribe to events
    const eventParser = new anchor.EventParser(program.programId, program.coder);
    
    program.addEventListener("VaultCompounded", (event: any) => {
        console.log(`   ✅ Compounded at epoch ${event.epoch}`);
        console.log(`      Yield: $${(event.totalYield.toNumber() / 10**6).toFixed(2)}`);
        console.log(`      ONE Buyback: $${(event.oneBuyback.toNumber() / 10**6).toFixed(2)}`);
    });
    
    program.addEventListener("UserDeposited", (event: any) => {
        console.log(`   💵 New deposit: $${(event.amount.toNumber() / 10**6).toFixed(2)}`);
        console.log(`      User: ${event.user.toBase58().slice(0, 8)}...`);
        console.log(`      Lock period: ${event.maturity} days`);
    });
    
    program.addEventListener("UserWithdrew", (event: any) => {
        console.log(`   💸 Withdrawal: $${(event.amount.toNumber() / 10**6).toFixed(2)}`);
        console.log(`      Realized yield: $${(event.realizedYield.toNumber() / 10**6).toFixed(2)}`);
    });
    
    // Keep monitoring
    console.log("\n👀 Monitoring vault events... (Press Ctrl+C to stop)");
    
    // Refresh stats every minute
    setInterval(async () => {
        const updatedVault = await program.account.vault.fetch(vaultPda);
        const newTVL = updatedVault.totalDeposits.toNumber() / 10**6;
        
        if (newTVL !== totalValueLocked) {
            console.log(`\n📊 TVL Update: $${newTVL.toLocaleString()}`);
        }
    }, 60000);
}

// ============================================
// Main execution
// ============================================

async function main() {
    const args = process.argv.slice(2);
    const command = args[0];
    
    switch (command) {
        case "init":
            await initializeVault();
            break;
        case "setup-strategies":
            await setupStrategies();
            break;
        case "keeper":
            const keeper = new KeeperBot();
            await keeper.start();
            break;
        case "monitor":
            await monitorVault();
            break;
        default:
            console.log("Usage:");
            console.log("  npm run init:vault       - Initialize the vault");
            console.log("  npm run setup:strategies - Register initial strategies");
            console.log("  npm run run:keeper       - Start keeper bot");
            console.log("  npm run monitor          - Monitor vault metrics");
    }
}

main().catch(console.error);