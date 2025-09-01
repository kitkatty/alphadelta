// File: scripts/jupiter-integration.ts

import { Connection, PublicKey, Transaction, VersionedTransaction } from '@solana/web3.js';
import fetch from 'cross-fetch';
import { Wallet } from '@coral-xyz/anchor';
import bs58 from 'bs58';

/**
 * Jupiter API v6 Integration for ONE Token Buybacks
 */
export class JupiterSwapManager {
    private connection: Connection;
    private wallet: Wallet;
    private readonly JUPITER_API_URL = 'https://quote-api.jup.ag/v6';
    
    constructor(connection: Connection, wallet: Wallet) {
        this.connection = connection;
        this.wallet = wallet;
    }
    
    /**
     * Execute TWAP (Time-Weighted Average Price) buyback of ONE tokens
     */
    async executeTWAPBuyback(
        usdcAmount: number,
        intervals: number = 6,
        intervalMinutes: number = 10
    ): Promise<string[]> {
        console.log(`🔄 Starting TWAP buyback: ${usdcAmount} USDC over ${intervals} intervals`);
        
        const amountPerInterval = Math.floor(usdcAmount / intervals);
        const txSignatures: string[] = [];
        
        for (let i = 0; i < intervals; i++) {
            console.log(`  Interval ${i + 1}/${intervals}: Swapping ${amountPerInterval} USDC...`);
            
            try {
                const txid = await this.swapUSDCtoONE(amountPerInterval);
                txSignatures.push(txid);
                console.log(`  ✅ Swap ${i + 1} complete: ${txid}`);
                
                // Wait for next interval (except for last one)
                if (i < intervals - 1) {
                    await this.sleep(intervalMinutes * 60 * 1000);
                }
            } catch (error) {
                console.error(`  ❌ Swap ${i + 1} failed:`, error);
            }
        }
        
        return txSignatures;
    }
    
    /**
     * Swap USDC to ONE tokens using Jupiter API v6
     */
    async swapUSDCtoONE(usdcAmount: number): Promise<string> {
        const USDC_MINT = 'EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v';
        const ONE_MINT = process.env.ONE_TOKEN_MINT || 'ONE1111111111111111111111111111111111111111';
        
        // Convert to smallest unit (USDC has 6 decimals)
        const inputAmount = Math.floor(usdcAmount * 1_000_000);
        
        // Step 1: Get quote
        const quote = await this.getQuote(USDC_MINT, ONE_MINT, inputAmount);
        
        // Step 2: Get swap transaction
        const swapTransaction = await this.getSwapTransaction(quote);
        
        // Step 3: Execute transaction
        return await this.executeTransaction(swapTransaction);
    }
    
    /**
     * Get quote from Jupiter API v6
     */
    async getQuote(
        inputMint: string,
        outputMint: string,
        amount: number,
        slippageBps: number = 50 // 0.5% slippage
    ): Promise<any> {
        const params = new URLSearchParams({
            inputMint,
            outputMint,
            amount: amount.toString(),
            slippageBps: slippageBps.toString(),
            onlyDirectRoutes: 'false',
            asLegacyTransaction: 'false',
        });
        
        const response = await fetch(`${this.JUPITER_API_URL}/quote?${params}`);
        
        if (!response.ok) {
            throw new Error(`Failed to get quote: ${response.statusText}`);
        }
        
        const quoteResponse = await response.json();
        
        console.log(`📊 Quote received:`);
        console.log(`   Input: ${amount / 1_000_000} USDC`);
        console.log(`   Output: ${quoteResponse.outAmount / 1_000_000} ONE`);
        console.log(`   Price Impact: ${quoteResponse.priceImpactPct}%`);
        
        return quoteResponse;
    }
    
    /**
     * Get swap transaction from Jupiter API v6
     */
    async getSwapTransaction(quoteResponse: any): Promise<string> {
        const swapRequest = {
            quoteResponse,
            userPublicKey: this.wallet.publicKey.toString(),
            wrapAndUnwrapSol: true,
            computeUnitPriceMicroLamports: 'auto',
            dynamicComputeUnitLimit: true,
            prioritizationFeeLamports: 'auto',
        };
        
        const response = await fetch(`${this.JUPITER_API_URL}/swap`, {
            method: 'POST',
            headers: {
                'Content-Type': 'application/json',
            },
            body: JSON.stringify(swapRequest),
        });
        
        if (!response.ok) {
            throw new Error(`Failed to get swap transaction: ${response.statusText}`);
        }
        
        const { swapTransaction } = await response.json();
        return swapTransaction;
    }
    
    /**
     * Execute the swap transaction
     */
    async executeTransaction(swapTransaction: string): Promise<string> {
        // Deserialize the transaction
        const transactionBuf = Buffer.from(swapTransaction, 'base64');
        const transaction = VersionedTransaction.deserialize(transactionBuf);
        
        // Sign the transaction
        transaction.sign([this.wallet.payer]);
        
        // Execute the transaction
        const rawTransaction = transaction.serialize();
        const txid = await this.connection.sendRawTransaction(rawTransaction, {
            skipPreflight: true,
            maxRetries: 2,
        });
        
        // Wait for confirmation
        await this.connection.confirmTransaction(txid, 'confirmed');
        
        return txid;
    }
    
    /**
     * Helper function to sleep
     */
    private sleep(ms: number): Promise<void> {
        return new Promise(resolve => setTimeout(resolve, ms));
    }
}
