
// ===== Client Helper Functions (TypeScript) =====

/*
// Client-side TypeScript SDK

import * as anchor from "@coral-xyz/anchor";
import { PublicKey } from "@solana/web3.js";

export class VaultClient {
    program: anchor.Program;
    
    constructor(program: anchor.Program) {
        this.program = program;
    }
    
    async deposit(
        amount: number,
        lockPeriodDays: number,
        userPublicKey: PublicKey
    ) {
        const [vaultPda] = PublicKey.findProgramAddressSync(
            [Buffer.from("vault"), USDC_MINT.toBuffer()],
            this.program.programId
        );
        
        const [userPositionPda] = PublicKey.findProgramAddressSync(
            [Buffer.from("user_position"), vaultPda.toBuffer(), userPublicKey.toBuffer()],
            this.program.programId
        );
        
        return await this.program.methods
            .deposit(new anchor.BN(amount), lockPeriodDays)
            .accounts({
                vault: vaultPda,
                userPosition: userPositionPda,
                userUsdc: getUserUsdcAccount(userPublicKey),
                vaultUsdc: getVaultUsdcAccount(vaultPda),
                user: userPublicKey,
                systemProgram: anchor.web3.SystemProgram.programId,
                tokenProgram: TOKEN_PROGRAM_ID,
            })
            .rpc();
    }
    
    async autoCompound(compounderPublicKey: PublicKey) {
        const [vaultPda] = PublicKey.findProgramAddressSync(
            [Buffer.from("vault"), USDC_MINT.toBuffer()],
            this.program.programId
        );
        
        return await this.program.methods
            .autoCompound()
            .accounts({
                vault: vaultPda,
                vaultUsdc: getVaultUsdcAccount(vaultPda),
                vaultOne: getVaultOneAccount(vaultPda),
                compounderUsdc: getUserUsdcAccount(compounderPublicKey),
                compounder: compounderPublicKey,
                strategyAccounts: await getActiveStrategyAccounts(vaultPda),
                dexProgram: JUPITER_PROGRAM_ID,
                tokenProgram: TOKEN_PROGRAM_ID,
            })
            .rpc();
    }
    
    async withdraw(emergency: boolean, userPublicKey: PublicKey) {
        const [vaultPda] = PublicKey.findProgramAddressSync(
            [Buffer.from("vault"), USDC_MINT.toBuffer()],
            this.program.programId
        );
        
        const [userPositionPda] = PublicKey.findProgramAddressSync(
            [Buffer.from("user_position"), vaultPda.toBuffer(), userPublicKey.toBuffer()],
            this.program.programId
        );
        
        return await this.program.methods
            .withdraw(emergency)
            .accounts({
                vault: vaultPda,
                userPosition: userPositionPda,
                vaultUsdc: getVaultUsdcAccount(vaultPda),
                userUsdc: getUserUsdcAccount(userPublicKey),
                user: userPublicKey,
                tokenProgram: TOKEN_PROGRAM_ID,
            })
            .rpc();
    }
}

// Keeper bot for auto-compounding (runs every hour)
export async function runKeeperBot(vaultClient: VaultClient) {
    while (true) {
        try {
            const vaults = await getAllActiveVaults();
            
            for (const vault of vaults) {
                const shouldCompound = await checkCompoundNeeded(vault);
                
                if (shouldCompound) {
                    console.log(`Compounding vault ${vault.toBase58()}...`);
                    await vaultClient.autoCompound(KEEPER_WALLET);
                    console.log(`Successfully compounded vault ${vault.toBase58()}`);
                }
            }
        } catch (error) {
            console.error("Keeper bot error:", error);
        }
        
        // Wait 1 hour before next check
        await sleep(3600000);
    }
}
*/