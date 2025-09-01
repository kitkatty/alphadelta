// File: programs/decentralized_vault/src/lib.rs
// Main entry point for the decentralized vault program

use anchor_lang::prelude::*;
use anchor_spl::token::{Token, TokenAccount, Mint};

declare_id!("11111111111111111111111111111111"); // Replace with your program ID

// Module declarations - MUST come after declare_id!
pub mod jupiter_swap;
pub mod strategies;

// Import necessary types from modules
use crate::strategies::jito_staking::{
    InitializeJitoStrategy, StakeToJito, UnstakeFromJito, HarvestJitoYield,
    jito_instructions,
};

// ===== CONSTANTS =====

pub const VAULT_SEED: &[u8] = b"vault";
pub const VAULT_AUTHORITY_SEED: &[u8] = b"vault_authority";
pub const VAULT_USDC_SEED: &[u8] = b"vault_usdc";
pub const DEPOSITOR_SEED: &[u8] = b"depositor";

pub const MIN_DEPOSIT: u64 = 1_000_000; // 1 USDC minimum
pub const PERFORMANCE_FEE_BPS: u16 = 1000; // 10% performance fee
pub const MANAGEMENT_FEE_BPS: u16 = 200; // 2% annual management fee

// ===== PROGRAM =====


pub mod decentralized_vault {
    use super::*;

    /// Initialize a new vault
    pub fn initialize_vault(
        ctx: Context<InitializeVault>,
        vault_name: String,
        vault_symbol: String,
    ) -> Result<()> {
        let vault = &mut ctx.accounts.vault;
        let clock = Clock::get()?;
        
        vault.authority = ctx.accounts.authority.key();
        vault.usdc_mint = ctx.accounts.usdc_mint.key();
        vault.vault_token_mint = ctx.accounts.vault_token_mint.key();
        vault.vault_usdc_account = ctx.accounts.vault_usdc.key();
        vault.bump = ctx.bumps.vault;
        vault.authority_bump = ctx.bumps.vault_authority;
        
        vault.name = vault_name;
        vault.symbol = vault_symbol;
        
        vault.total_deposits = 0;
        vault.total_shares = 0;
        vault.total_yield_generated = 0;
        vault.total_performance_fees = 0;
        vault.total_management_fees = 0;
        
        vault.creation_timestamp = clock.unix_timestamp;
        vault.last_update_timestamp = clock.unix_timestamp;
        vault.last_harvest_timestamp = clock.unix_timestamp;
        
        vault.is_paused = false;
        vault.strategy_active = false;
        
        vault.deposits_count = 0;
        vault.withdrawals_count = 0;
        vault.unique_depositors = 0;
        
        msg!("✅ Vault {} initialized successfully", vault.name);
        Ok(())
    }

    /// Deposit USDC into the vault
    pub fn deposit(
        ctx: Context<Deposit>,
        amount: u64,
    ) -> Result<()> {
        require!(amount >= MIN_DEPOSIT, VaultError::DepositTooSmall);
        require!(!ctx.accounts.vault.is_paused, VaultError::VaultPaused);
        
        let vault = &mut ctx.accounts.vault;
        let depositor = &mut ctx.accounts.depositor;
        let clock = Clock::get()?;
        
        // Calculate shares to mint
        let shares = if vault.total_shares == 0 {
            amount // First deposit: 1:1 ratio
        } else {
            (amount as u128 * vault.total_shares as u128 / vault.total_deposits as u128) as u64
        };
        
        // Transfer USDC from user to vault
        let cpi_accounts = anchor_spl::token::Transfer {
            from: ctx.accounts.user_usdc.to_account_info(),
            to: ctx.accounts.vault_usdc.to_account_info(),
            authority: ctx.accounts.user.to_account_info(),
        };
        let cpi_program = ctx.accounts.token_program.to_account_info();
        let cpi_ctx = CpiContext::new(cpi_program, cpi_accounts);
        anchor_spl::token::transfer(cpi_ctx, amount)?;
        
        // Mint vault tokens to user
        let vault_key = vault.key();
        let seeds = &[
            VAULT_AUTHORITY_SEED,
            vault_key.as_ref(),
            &[vault.authority_bump],
        ];
        let signer = &[&seeds[..]];
        
        let mint_accounts = anchor_spl::token::MintTo {
            mint: ctx.accounts.vault_token_mint.to_account_info(),
            to: ctx.accounts.user_vault_tokens.to_account_info(),
            authority: ctx.accounts.vault_authority.to_account_info(),
        };
        let mint_ctx = CpiContext::new_with_signer(
            ctx.accounts.token_program.to_account_info(),
            mint_accounts,
            signer,
        );
        anchor_spl::token::mint_to(mint_ctx, shares)?;
        
        // Update depositor account
        if depositor.total_deposited == 0 {
            depositor.user = ctx.accounts.user.key();
            depositor.vault = vault.key();
            depositor.first_deposit_timestamp = clock.unix_timestamp;
            vault.unique_depositors += 1;
        }
        
        depositor.total_deposited += amount;
        depositor.total_shares += shares;
        depositor.last_deposit_timestamp = clock.unix_timestamp;
        depositor.deposits_count += 1;
        
        // Update vault state
        vault.total_deposits += amount;
        vault.total_shares += shares;
        vault.deposits_count += 1;
        vault.last_update_timestamp = clock.unix_timestamp;
        
        msg!("✅ Deposited {} USDC, minted {} shares", amount, shares);
        
        emit!(DepositEvent {
            vault: vault.key(),
            user: ctx.accounts.user.key(),
            amount,
            shares,
            timestamp: clock.unix_timestamp,
        });
        
        Ok(())
    }

    /// Withdraw from the vault
    pub fn withdraw(
        ctx: Context<Withdraw>,
        shares: u64,
    ) -> Result<()> {
        require!(!ctx.accounts.vault.is_paused, VaultError::VaultPaused);
        require!(shares > 0, VaultError::InvalidAmount);
        require!(
            ctx.accounts.user_vault_tokens.amount >= shares,
            VaultError::InsufficientShares
        );
        
        let vault = &mut ctx.accounts.vault;
        let depositor = &mut ctx.accounts.depositor;
        let clock = Clock::get()?;
        
        // Calculate USDC to return
        let usdc_amount = (shares as u128 * vault.total_deposits as u128 / vault.total_shares as u128) as u64;
        
        // Burn vault tokens
        let burn_accounts = anchor_spl::token::Burn {
            mint: ctx.accounts.vault_token_mint.to_account_info(),
            from: ctx.accounts.user_vault_tokens.to_account_info(),
            authority: ctx.accounts.user.to_account_info(),
        };
        let burn_ctx = CpiContext::new(
            ctx.accounts.token_program.to_account_info(),
            burn_accounts,
        );
        anchor_spl::token::burn(burn_ctx, shares)?;
        
        // Transfer USDC back to user
        let vault_key = vault.key();
        let seeds = &[
            VAULT_AUTHORITY_SEED,
            vault_key.as_ref(),
            &[vault.authority_bump],
        ];
        let signer = &[&seeds[..]];
        
        let transfer_accounts = anchor_spl::token::Transfer {
            from: ctx.accounts.vault_usdc.to_account_info(),
            to: ctx.accounts.user_usdc.to_account_info(),
            authority: ctx.accounts.vault_authority.to_account_info(),
        };
        let transfer_ctx = CpiContext::new_with_signer(
            ctx.accounts.token_program.to_account_info(),
            transfer_accounts,
            signer,
        );
        anchor_spl::token::transfer(transfer_ctx, usdc_amount)?;
        
        // Update depositor state
        depositor.total_shares = depositor.total_shares.saturating_sub(shares);
        depositor.total_withdrawn += usdc_amount;
        depositor.last_withdrawal_timestamp = clock.unix_timestamp;
        depositor.withdrawals_count += 1;
        
        // Update vault state
        vault.total_deposits = vault.total_deposits.saturating_sub(usdc_amount);
        vault.total_shares = vault.total_shares.saturating_sub(shares);
        vault.withdrawals_count += 1;
        vault.last_update_timestamp = clock.unix_timestamp;
        
        msg!("✅ Withdrew {} shares for {} USDC", shares, usdc_amount);
        
        emit!(WithdrawEvent {
            vault: vault.key(),
            user: ctx.accounts.user.key(),
            shares,
            amount: usdc_amount,
            timestamp: clock.unix_timestamp,
        });
        
        Ok(())
    }

    /// Initialize Jito staking strategy
    pub fn initialize_jito_strategy(
        ctx: Context<InitializeJitoStrategy>,
    ) -> Result<()> {
        let vault = &mut ctx.accounts.vault;
        vault.strategy_active = true;
        
        jito_instructions::initialize_strategy(ctx)?;
        
        msg!("✅ Jito strategy initialized");
        Ok(())
    }

    /// Stake vault funds to Jito
    pub fn stake_to_jito(
        ctx: Context<StakeToJito>,
        usdc_amount: u64,
    ) -> Result<()> {
        require!(ctx.accounts.vault.strategy_active, VaultError::StrategyNotActive);
        require!(!ctx.accounts.vault.is_paused, VaultError::VaultPaused);
        
        jito_instructions::stake_to_jito(ctx, usdc_amount)?;
        
        Ok(())
    }

    /// Unstake from Jito
    pub fn unstake_from_jito<'info>(
        ctx: Context<'_, '_, '_, 'info, UnstakeFromJito<'info>>,
        jitosol_amount: u64,
    ) -> Result<()> {
        jito_instructions::unstake_from_jito(ctx, jitosol_amount)?;
        Ok(())
    }



    /// Harvest Jito yield
    /// Harvest Jito yield
    pub fn harvest_jito_yield(
        ctx: Context<HarvestJitoYield>,
    ) -> Result<()> {
        // Remove the unused variable since we're not using it
        let yield_amount = jito_instructions::harvest_yield(ctx)?;
        
        if yield_amount > 0 {
            // Calculate performance fee
            let performance_fee = (yield_amount as u128 * PERFORMANCE_FEE_BPS as u128 / 10000) as u64;
            msg!("✅ Harvested {} yield, {} performance fee", yield_amount, performance_fee);
        }
        
        Ok(())
    }
    /// Pause the vault (admin only)
    pub fn pause_vault(ctx: Context<AdminAction>) -> Result<()> {
        ctx.accounts.vault.is_paused = true;
        msg!("⏸️ Vault paused");
        Ok(())
    }

    /// Unpause the vault (admin only)
    pub fn unpause_vault(ctx: Context<AdminAction>) -> Result<()> {
        ctx.accounts.vault.is_paused = false;
        msg!("▶️ Vault unpaused");
        Ok(())
    }

    /// Update vault parameters (admin only)
    pub fn update_vault_params(
        ctx: Context<AdminAction>,
        new_name: Option<String>,
        new_symbol: Option<String>,
    ) -> Result<()> {
        let vault = &mut ctx.accounts.vault;
        
        if let Some(name) = new_name {
            vault.name = name;
        }
        
        if let Some(symbol) = new_symbol {
            vault.symbol = symbol;
        }
        
        msg!("✅ Vault parameters updated");
        Ok(())
    }
}

// ===== ACCOUNT STRUCTURES =====

#[derive(Accounts)]
#[instruction(vault_name: String, vault_symbol: String)]
pub struct InitializeVault<'info> {
    #[account(
        init,
        payer = authority,
        space = 8 + Vault::SPACE,
        seeds = [VAULT_SEED, authority.key().as_ref()],
        bump
    )]
    pub vault: Account<'info, Vault>,
    
    /// PDA that will be the authority for vault operations
    /// CHECK: This is a PDA
    #[account(
        seeds = [VAULT_AUTHORITY_SEED, vault.key().as_ref()],
        bump
    )]
    pub vault_authority: UncheckedAccount<'info>,
    
    /// USDC mint
    pub usdc_mint: Account<'info, Mint>,
    
    /// Vault's USDC token account
    #[account(
        init,
        payer = authority,
        token::mint = usdc_mint,
        token::authority = vault_authority,
        seeds = [VAULT_USDC_SEED, vault.key().as_ref()],
        bump
    )]
    pub vault_usdc: Account<'info, TokenAccount>,
    
    /// Vault token mint (shares)
    #[account(
        init,
        payer = authority,
        mint::decimals = 6,
        mint::authority = vault_authority,
        seeds = [b"vault_mint", vault.key().as_ref()],
        bump
    )]
    pub vault_token_mint: Account<'info, Mint>,
    
    #[account(mut)]
    pub authority: Signer<'info>,
    
    pub system_program: Program<'info, System>,
    pub token_program: Program<'info, Token>,
    pub rent: Sysvar<'info, Rent>,
}

#[derive(Accounts)]
pub struct Deposit<'info> {
    #[account(mut)]
    pub vault: Account<'info, Vault>,
    
    #[account(
        init_if_needed,
        payer = user,
        space = 8 + Depositor::SPACE,
        seeds = [DEPOSITOR_SEED, vault.key().as_ref(), user.key().as_ref()],
        bump
    )]
    pub depositor: Account<'info, Depositor>,
    
    #[account(mut)]
    pub vault_usdc: Account<'info, TokenAccount>,
    
    #[account(mut)]
    pub user_usdc: Account<'info, TokenAccount>,
    
    #[account(mut)]
    pub vault_token_mint: Account<'info, Mint>,
    
    #[account(mut)]
    pub user_vault_tokens: Account<'info, TokenAccount>,
    
    /// CHECK: PDA authority
    #[account(
        seeds = [VAULT_AUTHORITY_SEED, vault.key().as_ref()],
        bump = vault.authority_bump
    )]
    pub vault_authority: UncheckedAccount<'info>,
    
    #[account(mut)]
    pub user: Signer<'info>,
    
    pub token_program: Program<'info, Token>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct Withdraw<'info> {
    #[account(mut)]
    pub vault: Account<'info, Vault>,
    
    #[account(mut)]
    pub depositor: Account<'info, Depositor>,
    
    #[account(mut)]
    pub vault_usdc: Account<'info, TokenAccount>,
    
    #[account(mut)]
    pub user_usdc: Account<'info, TokenAccount>,
    
    #[account(mut)]
    pub vault_token_mint: Account<'info, Mint>,
    
    #[account(mut)]
    pub user_vault_tokens: Account<'info, TokenAccount>,
    
    /// CHECK: PDA authority
    #[account(
        seeds = [VAULT_AUTHORITY_SEED, vault.key().as_ref()],
        bump = vault.authority_bump
    )]
    pub vault_authority: UncheckedAccount<'info>,
    
    pub user: Signer<'info>,
    pub token_program: Program<'info, Token>,
}

#[derive(Accounts)]
pub struct AdminAction<'info> {
    #[account(
        mut,
        constraint = vault.authority == authority.key() @ VaultError::Unauthorized
    )]
    pub vault: Account<'info, Vault>,
    
    pub authority: Signer<'info>,
}

// ===== STATE STRUCTURES =====

#[account]
pub struct Vault {
    pub authority: Pubkey,
    pub usdc_mint: Pubkey,
    pub vault_token_mint: Pubkey,
    pub vault_usdc_account: Pubkey,
    pub bump: u8,
    pub authority_bump: u8,
    
    pub name: String,
    pub symbol: String,
    
    pub total_deposits: u64,
    pub total_shares: u64,
    pub total_yield_generated: u64,
    pub total_performance_fees: u64,
    pub total_management_fees: u64,
    
    pub creation_timestamp: i64,
    pub last_update_timestamp: i64,
    pub last_harvest_timestamp: i64,
    
    pub is_paused: bool,
    pub strategy_active: bool,
    
    pub deposits_count: u64,
    pub withdrawals_count: u64,
    pub unique_depositors: u64,
}

impl Vault {
    pub const SPACE: usize = 32 + 32 + 32 + 32 + 1 + 1 + 
                             64 + 16 + // strings (conservative estimate)
                             8 + 8 + 8 + 8 + 8 + 
                             8 + 8 + 8 + 
                             1 + 1 + 
                             8 + 8 + 8;
}

#[account]
pub struct Depositor {
    pub user: Pubkey,
    pub vault: Pubkey,
    
    pub total_deposited: u64,
    pub total_withdrawn: u64,
    pub total_shares: u64,
    
    pub first_deposit_timestamp: i64,
    pub last_deposit_timestamp: i64,
    pub last_withdrawal_timestamp: i64,
    
    pub deposits_count: u64,
    pub withdrawals_count: u64,
}

impl Depositor {
    pub const SPACE: usize = 32 + 32 + 
                            8 + 8 + 8 + 
                            8 + 8 + 8 + 
                            8 + 8;
}

// ===== EVENTS =====

#[event]
pub struct DepositEvent {
    pub vault: Pubkey,
    pub user: Pubkey,
    pub amount: u64,
    pub shares: u64,
    pub timestamp: i64,
}

#[event]
pub struct WithdrawEvent {
    pub vault: Pubkey,
    pub user: Pubkey,
    pub shares: u64,
    pub amount: u64,
    pub timestamp: i64,
}

// ===== ERRORS =====

#[error_code]
pub enum VaultError {
    #[msg("Deposit amount too small")]
    DepositTooSmall,
    
    #[msg("Vault is paused")]
    VaultPaused,
    
    #[msg("Invalid amount")]
    InvalidAmount,
    
    #[msg("Insufficient shares")]
    InsufficientShares,
    
    #[msg("Strategy not active")]
    StrategyNotActive,
    
    #[msg("Unauthorized")]
    Unauthorized,
    
    #[msg("Math overflow")]
    MathOverflow,
}