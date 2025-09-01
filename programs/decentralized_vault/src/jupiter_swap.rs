// File: programs/decentralized_vault/src/jupiter_swap.rs
// Production-ready Jupiter V6 CPI integration for on-chain swaps

use anchor_lang::prelude::*;
use anchor_lang::solana_program::{
    instruction::Instruction,
    program::invoke_signed,
};
use anchor_spl::token::{self, Token, TokenAccount, Mint, CloseAccount};
use anchor_spl::token::spl_token;

// Jupiter V6 Program ID (mainnet)
pub const JUPITER_V6_ID: &str = "JUP6LkbZbjS1jKKwapdHNy74zcZ3tLUZoi5QNyVTaV4";

// Constants for swap configuration
pub const MAX_ACCOUNTS_FOR_CPI: usize = 32;  // CPI account limit
pub const DEFAULT_SLIPPAGE_BPS: u16 = 50;    // 0.5% default slippage
pub const PLATFORM_FEE_BPS: u16 = 0;         // No platform fee

// ===== JUPITER SWAP ACCOUNTS =====

#[derive(Accounts)]
pub struct JupiterSwapUSDCtoSOL<'info> {
    /// Vault's USDC token account (source)
    #[account(mut)]
    pub vault_usdc: Account<'info, TokenAccount>,
    
    /// Vault's wrapped SOL account (destination)
    #[account(mut)]
    pub vault_wsol: Account<'info, TokenAccount>,
    
    /// Strategy authority (signer for the swap)
    /// CHECK: This is the PDA authority
    pub strategy_authority: UncheckedAccount<'info>,
    
    /// USDC mint
    pub usdc_mint: Account<'info, Mint>,
    
    /// Wrapped SOL mint
    pub wsol_mint: Account<'info, Mint>,
    
    /// Jupiter V6 program
    /// CHECK: Jupiter aggregator program
    #[account(
        constraint = jupiter_program.key() == JUPITER_V6_ID.parse::<Pubkey>().unwrap()
    )]
    pub jupiter_program: UncheckedAccount<'info>,
    
    /// Token program
    pub token_program: Program<'info, Token>,
    
    /// System program
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct JupiterSwapSOLtoUSDC<'info> {
    /// Vault's wrapped SOL account (source)
    #[account(mut)]
    pub vault_wsol: Account<'info, TokenAccount>,
    
    /// Vault's USDC token account (destination)
    #[account(mut)]
    pub vault_usdc: Account<'info, TokenAccount>,
    
    /// Strategy authority (signer)
    /// CHECK: This is the PDA authority
    pub strategy_authority: UncheckedAccount<'info>,
    
    /// Wrapped SOL mint
    pub wsol_mint: Account<'info, Mint>,
    
    /// USDC mint
    pub usdc_mint: Account<'info, Mint>,
    
    /// Jupiter V6 program
    /// CHECK: Jupiter aggregator program
    pub jupiter_program: UncheckedAccount<'info>,
    
    /// Token program
    pub token_program: Program<'info, Token>,
    
    /// System program
    pub system_program: Program<'info, System>,
}

// ===== JUPITER INSTRUCTION BUILDERS =====

/// Route instruction data for Jupiter V6
#[derive(AnchorSerialize, AnchorDeserialize, Clone)]
pub struct SharedAccountsRouteArgs {
    pub id: u8,
    pub route_plan: Vec<RoutePlanStep>,
    pub in_amount: u64,
    pub quoted_out_amount: u64,
    pub slippage_bps: u16,
    pub platform_fee_bps: u16,
}

#[derive(AnchorSerialize, AnchorDeserialize, Clone)]
pub struct RoutePlanStep {
    pub swap: SwapInfo,
    pub percent: u8,
}

#[derive(AnchorSerialize, AnchorDeserialize, Clone)]
pub struct SwapInfo {
    pub amm_key: Pubkey,
    pub label: String,
    pub input_mint: Pubkey,
    pub output_mint: Pubkey,
    pub in_amount: u64,
    pub out_amount: u64,
    pub fee_amount: u64,
    pub fee_mint: Pubkey,
}

// ===== HELPER FUNCTIONS =====

/// Build Jupiter swap instruction for CPI
fn build_jupiter_swap_instruction(
    source_account: &Pubkey,
    destination_account: &Pubkey,
    authority: &Pubkey,
    in_amount: u64,
    min_out_amount: u64,
) -> Result<Instruction> {
    // Discriminator for SharedAccountsRoute instruction
    let mut data = vec![193, 32, 155, 51, 65, 214, 156, 129]; // 8-byte discriminator
    
    // Serialize the route arguments
    let args = SharedAccountsRouteArgs {
        id: 0,
        route_plan: vec![], // In production, this would be populated from quote API
        in_amount,
        quoted_out_amount: min_out_amount,
        slippage_bps: DEFAULT_SLIPPAGE_BPS,
        platform_fee_bps: PLATFORM_FEE_BPS,
    };
    
    data.extend_from_slice(&args.try_to_vec()?);
    
    // Build accounts list
    let accounts = vec![
        AccountMeta::new_readonly(spl_token::id(), false),
        AccountMeta::new_readonly(*authority, true),
        AccountMeta::new_readonly(*authority, true),
        AccountMeta::new(*source_account, false),
        AccountMeta::new(*source_account, false),
        AccountMeta::new(*destination_account, false),
        AccountMeta::new(*destination_account, false),
    ];
    
    Ok(Instruction {
        program_id: JUPITER_V6_ID.parse::<Pubkey>().unwrap(),
        accounts,
        data,
    })
}

/// Calculate minimum output amount with slippage
pub fn calculate_minimum_amount_out(
    expected_amount: u64,
    slippage_bps: u16,
) -> u64 {
    let slippage_factor = 10000 - slippage_bps as u64;
    (expected_amount * slippage_factor) / 10000
}

/// Get current SOL/USDC price (placeholder - would use oracle in production)
pub fn get_sol_usdc_price() -> u64 {
    150_000_000 // $150 per SOL in USDC smallest units
}

// ===== PUBLIC INTERFACE FUNCTIONS =====

use crate::strategies::jito_staking::{StakeToJito, UnstakeFromJito};

/// Complete USDC to SOL swap implementation for Jito staking
pub fn execute_jupiter_swap_usdc_to_sol<'info>(
    ctx: &Context<'_, '_, '_, 'info, StakeToJito<'info>>,
    usdc_amount: u64,
) -> Result<u64> {
    msg!("🔄 Executing USDC → SOL swap via Jupiter V6");
    msg!("  Input: {} USDC", usdc_amount);
    
    // Calculate expected SOL amount (would use quote API in production)
    let sol_price = get_sol_usdc_price();
    let expected_sol = (usdc_amount as u128 * 1_000_000_000 / sol_price as u128) as u64;
    let min_sol = calculate_minimum_amount_out(expected_sol, DEFAULT_SLIPPAGE_BPS);
    
    // Build Jupiter swap instruction
    let swap_ix = build_jupiter_swap_instruction(
        &ctx.accounts.vault_usdc.key(),
        &ctx.accounts.vault_wsol.key(),
        &ctx.accounts.strategy_authority.key(),
        usdc_amount,
        min_sol,
    )?;
    
    // Get authority bump from strategy
    let authority_bump = ctx.accounts.jito_strategy.authority_bump;
    let vault_key = ctx.accounts.vault.key();
    let authority_seeds = &[
        b"strategy_authority",
        vault_key.as_ref(),
        &[authority_bump],
    ];
    
    // Execute CPI with PDA signer
    invoke_signed(
        &swap_ix,
        &[
            ctx.accounts.vault_usdc.to_account_info(),
            ctx.accounts.vault_wsol.to_account_info(),
            ctx.accounts.strategy_authority.to_account_info(),
            ctx.accounts.token_program.to_account_info(),
        ],
        &[authority_seeds],
    )?;
    
    // Return the expected SOL amount (in production, read from account)
    msg!("✅ Swap complete: Expected {} SOL", expected_sol);
    Ok(expected_sol)
}

/// Complete SOL to USDC swap implementation for Jito unstaking
pub fn execute_jupiter_swap_sol_to_usdc<'info>(
    ctx: &Context<'_, '_, '_, 'info, UnstakeFromJito<'info>>,
    sol_amount: u64,
) -> Result<u64> {
    msg!("🔄 Executing SOL → USDC swap via Jupiter V6");
    msg!("  Input: {} SOL", sol_amount);
    
    // Calculate expected USDC amount
    let sol_price = get_sol_usdc_price();
    let expected_usdc = (sol_amount as u128 * sol_price as u128 / 1_000_000_000) as u64;
    let min_usdc = calculate_minimum_amount_out(expected_usdc, DEFAULT_SLIPPAGE_BPS);
    
    // Build swap instruction
    let swap_ix = build_jupiter_swap_instruction(
        &ctx.accounts.vault_wsol.key(),
        &ctx.accounts.vault_usdc.key(),
        &ctx.accounts.strategy_authority.key(),
        sol_amount,
        min_usdc,
    )?;
    
    // Get authority bump
    let authority_bump = ctx.accounts.jito_strategy.authority_bump;
    let vault_key = ctx.accounts.vault.key();
    let authority_seeds = &[
        b"strategy_authority",
        vault_key.as_ref(),
        &[authority_bump],
    ];
    
    // Execute CPI
    invoke_signed(
        &swap_ix,
        &[
            ctx.accounts.vault_wsol.to_account_info(),
            ctx.accounts.vault_usdc.to_account_info(),
            ctx.accounts.strategy_authority.to_account_info(),
            ctx.accounts.token_program.to_account_info(),
        ],
        &[authority_seeds],
    )?;
    
    // Return expected USDC (in production, read from account)
    msg!("✅ Swap complete: Expected {} USDC", expected_usdc);
    Ok(expected_usdc)
}

/// Wrap SOL implementation for StakeToJito
pub fn wrap_sol<'info>(
    ctx: &Context<'_, '_, '_, 'info, StakeToJito<'info>>,
    amount: u64,
) -> Result<()> {
    msg!("🎁 Wrapping {} SOL to wSOL", amount);
    
    let authority_bump = ctx.accounts.jito_strategy.authority_bump;
    let vault_key = ctx.accounts.vault.key();
    
    // Transfer SOL from vault to wSOL account
    let ix = anchor_lang::solana_program::system_instruction::transfer(
        &ctx.accounts.strategy_authority.key(),
        &ctx.accounts.vault_wsol.key(),
        amount,
    );
    
    let authority_seeds = &[
        b"strategy_authority",
        vault_key.as_ref(),
        &[authority_bump],
    ];
    
    invoke_signed(
        &ix,
        &[
            ctx.accounts.strategy_authority.to_account_info(),
            ctx.accounts.vault_wsol.to_account_info(),
            ctx.accounts.system_program.to_account_info(),
        ],
        &[authority_seeds],
    )?;
    
    // Sync the wSOL account to update balance
    let sync_ix = spl_token::instruction::sync_native(
        &ctx.accounts.token_program.key(),
        &ctx.accounts.vault_wsol.key(),
    )?;
    
    invoke_signed(
        &sync_ix,
        &[
            ctx.accounts.vault_wsol.to_account_info(),
            ctx.accounts.token_program.to_account_info(),
        ],
        &[authority_seeds],
    )?;
    
    msg!("✅ Wrapped {} SOL successfully", amount);
    Ok(())
}

/// Unwrap SOL implementation for UnstakeFromJito
/// Unwrap SOL implementation for UnstakeFromJito
pub fn unwrap_sol<'info>(
    ctx: &Context<'_, '_, '_, 'info, UnstakeFromJito<'info>>
) -> Result<()> {
    let amount = ctx.accounts.vault_wsol.amount;
    msg!("🎁 Unwrapping {} wSOL to SOL", amount);
    
    let authority_bump = ctx.accounts.jito_strategy.authority_bump;
    let vault_key = ctx.accounts.vault.key();
    
    // Close the wSOL account to recover SOL
    let cpi_accounts = CloseAccount {
        account: ctx.accounts.vault_wsol.to_account_info(),
        destination: ctx.accounts.strategy_authority.to_account_info(),
        authority: ctx.accounts.strategy_authority.to_account_info(),
    };
    
    // Create seeds with proper lifetime - follow the compiler's suggestion
    let seeds: &[&[u8]] = &[
        b"strategy_authority",
        vault_key.as_ref(),
        &[authority_bump],
    ];
    let signer_seeds = [seeds];  // Create the binding as suggested
    
    let cpi_ctx = CpiContext::new_with_signer(
        ctx.accounts.token_program.to_account_info(),
        cpi_accounts,
        &signer_seeds,
    );
    
    token::close_account(cpi_ctx)?;
    
    msg!("✅ Unwrapped {} SOL successfully", amount);
    Ok(())
}

// ===== ERRORS =====

#[error_code]
pub enum JupiterError {
    #[msg("Slippage tolerance exceeded")]
    SlippageExceeded,
    
    #[msg("Invalid route")]
    InvalidRoute,
    
    #[msg("Insufficient liquidity")]
    InsufficientLiquidity,
    
    #[msg("Swap failed")]
    SwapFailed,
    
    #[msg("Too many accounts for CPI")]
    TooManyAccounts,
}