pub struct DeltaNeutralStrategy<'info> {
    // Spot lending component (Kamino/MarginFi)
    pub lending_program: AccountInfo<'info>,
    pub lending_market: AccountInfo<'info>,
    pub lending_reserve: AccountInfo<'info>,
    
    // Perpetual short component (Drift)
    pub drift_program: AccountInfo<'info>,
    pub drift_state: AccountInfo<'info>,
    pub drift_user: AccountInfo<'info>,
    pub perp_market: AccountInfo<'info>,
    
    // Oracle for price feeds
    pub pyth_sol_oracle: AccountInfo<'info>,
    pub pyth_usdc_oracle: AccountInfo<'info>,
    
    // Vault accounts
    pub vault_authority: AccountInfo<'info>,
    pub vault_usdc: AccountInfo<'info>,
    pub vault_sol: AccountInfo<'info>,
}

impl<'info> Strategy for DeltaNeutralStrategy<'info> {
    fn deploy_capital(&self, amount: u64) -> Result<()> {
        msg!("Deploying {} to Delta-Neutral Strategy", amount);
        
        // Step 1: Calculate position sizes
        let sol_price = get_pyth_price(&self.pyth_sol_oracle)?;
        
        // Use 50% for spot SOL, 50% as collateral for perp short
        let spot_allocation = amount / 2;
        let perp_collateral = amount / 2;
        
        // Step 2: Buy spot SOL and deposit to lending
        let sol_amount = (spot_allocation as u128 * 1_000_000_000 / sol_price as u128) as u64;
        
        // Swap USDC to SOL
        swap_tokens(
            &self.vault_usdc,
            &self.vault_sol,
            spot_allocation,
            sol_amount,
        )?;
        
        // Deposit SOL to lending protocol for yield
        deposit_to_lending(
            &self.lending_program,
            &self.lending_market,
            &self.lending_reserve,
            &self.vault_sol,
            sol_amount,
        )?;
        
        // Step 3: Open perpetual short position on Drift
        let perp_size = sol_amount; // Same size as spot for delta neutrality
        
        // Deposit USDC as collateral to Drift
        deposit_collateral_to_drift(
            &self.drift_program,
            &self.drift_state,
            &self.drift_user,
            perp_collateral,
        )?;
        
        // Open short position
        open_perp_position(
            &self.drift_program,
            &self.drift_state,
            &self.drift_user,
            &self.perp_market,
            perp_size,
            false, // short
        )?;
        
        msg!("Delta-neutral position established: {} SOL spot, {} SOL short", 
             sol_amount, perp_size);
        
        Ok(())
    }
    
    fn withdraw_capital(&self, amount: u64) -> Result<()> {
        msg!("Withdrawing {} from Delta-Neutral Strategy", amount);
        
        let total_value = self.get_current_value()?;
        let withdraw_ratio = (amount as u128 * 1_000_000 / total_value as u128) as u64;
        
        // Step 1: Close proportional perp position
        let current_perp_size = get_perp_position_size(&self.drift_user)?;
        let perp_to_close = (current_perp_size as u128 * withdraw_ratio as u128 / 1_000_000) as u64;
        
        close_perp_position(
            &self.drift_program,
            &self.drift_state,
            &self.drift_user,
            &self.perp_market,
            perp_to_close,
        )?;
        
        // Step 2: Withdraw proportional collateral from Drift
        let collateral_to_withdraw = (get_drift_collateral(&self.drift_user)? as u128 
            * withdraw_ratio as u128 / 1_000_000) as u64;
        
        withdraw_collateral_from_drift(
            &self.drift_program,
            &self.drift_state,
            &self.drift_user,
            collateral_to_withdraw,
        )?;
        
        // Step 3: Withdraw SOL from lending
        let sol_to_withdraw = (get_lending_balance(&self.lending_reserve)? as u128 
            * withdraw_ratio as u128 / 1_000_000) as u64;
        
        withdraw_from_lending(
            &self.lending_program,
            &self.lending_market,
            &self.lending_reserve,
            sol_to_withdraw,
        )?;
        
        // Step 4: Swap SOL back to USDC
        let sol_price = get_pyth_price(&self.pyth_sol_oracle)?;
        let usdc_amount = (sol_to_withdraw as u128 * sol_price as u128 / 1_000_000_000) as u64;
        
        swap_tokens(
            &self.vault_sol,
            &self.vault_usdc,
            sol_to_withdraw,
            usdc_amount,
        )?;
        
        Ok(())
    }
    
    fn harvest_yield(&self) -> Result<u64> {
        msg!("Harvesting yield from Delta-Neutral Strategy");
        
        let mut total_yield = 0u64;
        
        // 1. Harvest lending yield (SOL staking + lending APY)
        let lending_yield = harvest_lending_yield(
            &self.lending_program,
            &self.lending_reserve,
        )?;
        total_yield += lending_yield;
        
        // 2. Harvest funding payments from short position
        let funding_payment = collect_funding_payment(
            &self.drift_program,
            &self.drift_user,
        )?;
        
        // Funding can be positive (we receive) or negative (we pay)
        // In trending markets, shorts often receive funding
        if funding_payment > 0 {
            total_yield += funding_payment;
        }
        
        // 3. Rebalance if delta has drifted
        self.rebalance_delta()?;
        
        msg!("Total yield harvested: {}", total_yield);
        Ok(total_yield)
    }
    
    fn get_current_value(&self) -> Result<u64> {
        // Calculate net value of delta-neutral position
        
        // Spot side value
        let sol_balance = get_lending_balance(&self.lending_reserve)?;
        let sol_price = get_pyth_price(&self.pyth_sol_oracle)?;
        let spot_value = (sol_balance as u128 * sol_price as u128 / 1_000_000_000) as u64;
        
        // Perp side value (collateral - unrealized PnL)
        let collateral = get_drift_collateral(&self.drift_user)?;
        let unrealized_pnl = get_unrealized_pnl(&self.drift_user, &self.perp_market)?;
        
        // For short position, negative PnL means profit
        let perp_value = if unrealized_pnl < 0 {
            collateral + (unrealized_pnl.abs() as u64)
        } else {
            collateral.saturating_sub(unrealized_pnl as u64)
        };
        
        Ok(spot_value + perp_value)
    }
    
    fn get_risk_score(&self) -> u8 {
        3 // Low-medium risk due to hedged exposure
    }
    
    fn emergency_withdraw(&self) -> Result<u64> {
        msg!("Emergency withdrawal from Delta-Neutral Strategy");
        
        // Close all perp positions
        let perp_size = get_perp_position_size(&self.drift_user)?;
        close_perp_position(
            &self.drift_program,
            &self.drift_state,
            &self.drift_user,
            &self.perp_market,
            perp_size,
        )?;
        
        // Withdraw all collateral
        let collateral = get_drift_collateral(&self.drift_user)?;
        withdraw_collateral_from_drift(
            &self.drift_program,
            &self.drift_state,
            &self.drift_user,
            collateral,
        )?;
        
        // Withdraw all SOL from lending
        let sol_balance = get_lending_balance(&self.lending_reserve)?;
        withdraw_from_lending(
            &self.lending_program,
            &self.lending_market,
            &self.lending_reserve,
            sol_balance,
        )?;
        
        // Swap all SOL to USDC
        let sol_price = get_pyth_price(&self.pyth_sol_oracle)?;
        let usdc_amount = (sol_balance as u128 * sol_price as u128 / 1_000_000_000) as u64;
        swap_tokens(
            &self.vault_sol,
            &self.vault_usdc,
            sol_balance,
            usdc_amount,
        )?;
        
        self.get_current_value()
    }
}

impl<'info> DeltaNeutralStrategy<'info> {
    fn rebalance_delta(&self) -> Result<()> {
        // Check if position is still delta-neutral
        let sol_balance = get_lending_balance(&self.lending_reserve)?;
        let perp_size = get_perp_position_size(&self.drift_user)?;
        
        let delta_drift = (sol_balance as i64 - perp_size as i64).abs();
        let threshold = sol_balance / 20; // 5% threshold
        
        if delta_drift > threshold as i64 {
            msg!("Rebalancing delta: drift = {}", delta_drift);
            
            if sol_balance > perp_size {
                // Increase short position
                let additional_short = sol_balance - perp_size;
                open_perp_position(
                    &self.drift_program,
                    &self.drift_state,
                    &self.drift_user,
                    &self.perp_market,
                    additional_short,
                    false,
                )?;
            } else {
                // Reduce short position
                let reduce_amount = perp_size - sol_balance;
                close_perp_position(
                    &self.drift_program,
                    &self.drift_state,
                    &self.drift_user,
                    &self.perp_market,
                    reduce_amount,
                )?;
            }
        }
        
        Ok(())
    }
}
