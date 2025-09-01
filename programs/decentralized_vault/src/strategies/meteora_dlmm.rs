
pub struct MeteoraDLMMStrategy<'info> {
    pub meteora_program: AccountInfo<'info>,
    pub lb_pair: AccountInfo<'info>,
    pub bin_array_bitmap: AccountInfo<'info>,
    pub reserve_x: AccountInfo<'info>,
    pub reserve_y: AccountInfo<'info>,
    pub vault_position: AccountInfo<'info>,
    pub oracle: AccountInfo<'info>,
}

impl<'info> Strategy for MeteoraDLMMStrategy<'info> {
    fn deploy_capital(&self, amount: u64) -> Result<()> {
        msg!("Deploying {} to Meteora DLMM", amount);
        
        // Calculate optimal bin distribution
        let current_price = get_oracle_price(&self.oracle)?;
        let (amount_x, amount_y) = calculate_balanced_amounts(amount, current_price)?;
        
        // Add liquidity to multiple bins for better capital efficiency
        let active_bin_id = get_active_bin_id(&self.lb_pair)?;
        let bin_range = 10; // Distribute across 10 bins
        
        for i in 0..bin_range {
            let bin_id = active_bin_id - (bin_range / 2) + i;
            let bin_amount_x = amount_x / bin_range;
            let bin_amount_y = amount_y / bin_range;
            
            add_liquidity_to_bin(
                &self.meteora_program,
                &self.lb_pair,
                bin_id,
                bin_amount_x,
                bin_amount_y,
            )?;
        }
        
        Ok(())
    }
    
    fn withdraw_capital(&self, amount: u64) -> Result<()> {
        msg!("Withdrawing {} from Meteora DLMM", amount);
        
        // Remove liquidity proportionally from all bins
        let position_bins = get_position_bins(&self.vault_position)?;
        let total_value = self.get_current_value()?;
        let withdraw_ratio = (amount as u128 * 1_000_000 / total_value as u128) as u64;
        
        for bin in position_bins {
            remove_liquidity_from_bin(
                &self.meteora_program,
                &self.lb_pair,
                bin.id,
                withdraw_ratio,
            )?;
        }
        
        Ok(())
    }
    
    fn harvest_yield(&self) -> Result<u64> {
        msg!("Harvesting fees from Meteora DLMM");
        
        // Claim all accumulated fees
        let fee_amount = claim_fees(
            &self.meteora_program,
            &self.lb_pair,
            &self.vault_position,
        )?;
        
        Ok(fee_amount)
    }
    
    fn get_current_value(&self) -> Result<u64> {
        // Calculate total position value including unclaimed fees
        let (amount_x, amount_y) = get_position_amounts(&self.vault_position)?;
        let price = get_oracle_price(&self.oracle)?;
        
        let value_x = amount_x;
        let value_y = (amount_y as u128 * price as u128 / 1_000_000) as u64;
        
        Ok(value_x + value_y)
    }
    
    fn get_risk_score(&self) -> u8 {
        4 // Medium risk for concentrated liquidity
    }
    
    fn emergency_withdraw(&self) -> Result<u64> {
        let position_bins = get_position_bins(&self.vault_position)?;
        
        for bin in position_bins {
            remove_liquidity_from_bin(
                &self.meteora_program,
                &self.lb_pair,
                bin.id,
                1_000_000, // 100% withdrawal
            )?;
        }
        
        self.harvest_yield()?;
        self.get_current_value()
    }
}