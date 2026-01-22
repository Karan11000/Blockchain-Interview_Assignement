use anchor_lang::prelude::*;
use anchor_spl::token::{self, Mint, Token, TokenAccount, Transfer, MintTo, Burn};

declare_id!("Fg6PaFpoGXkYsidMpWTK6W2BeZ7FEfcYkg476zPFsLnS");

// ============================================================================
// CONSTANTS
// ============================================================================

/// Token weights for the index (in basis points, 10000 = 100%)
pub const TOKEN_A_WEIGHT: u64 = 4000; // 40%
pub const TOKEN_B_WEIGHT: u64 = 3000; // 30%
pub const TOKEN_C_WEIGHT: u64 = 3000; // 30%

/// Staking parameters
pub const LOCK_PERIOD_SECONDS: i64 = 30 * 24 * 60 * 60; // 30 days in seconds
pub const REWARD_RATE_BPS: u64 = 100; // 1% reward after lock period (in basis points)
pub const MAX_PENALTY_BPS: u64 = 3000; // 30% max penalty (in basis points)
pub const BASIS_POINTS: u64 = 10000;

/// Hardcoded prices for PoC (in lamports per token, scaled by 1e6)
pub const TOKEN_A_PRICE: u64 = 1_000_000; // $1.00
pub const TOKEN_B_PRICE: u64 = 2_000_000; // $2.00
pub const TOKEN_C_PRICE: u64 = 500_000;   // $0.50

// ============================================================================
// PROGRAM
// ============================================================================

#[program]
pub mod depin_index_token {
    use super::*;

    /// Initialize the DPIT index with token vaults and configuration
    pub fn initialize(ctx: Context<Initialize>) -> Result<()> {
        let index_state = &mut ctx.accounts.index_state;

        index_state.authority = ctx.accounts.authority.key();
        index_state.dpit_mint = ctx.accounts.dpit_mint.key();
        index_state.token_a_vault = ctx.accounts.token_a_vault.key();
        index_state.token_b_vault = ctx.accounts.token_b_vault.key();
        index_state.token_c_vault = ctx.accounts.token_c_vault.key();
        index_state.total_staked = 0;
        index_state.total_penalty_pool = 0;
        index_state.bump = ctx.bumps.index_state;

        msg!("DePIN Index Token initialized successfully");
        Ok(())
    }

    /// Mint DPIT tokens by depositing underlying tokens (TokenA, TokenB, TokenC)
    /// User must deposit tokens according to the index weights
    pub fn mint_dpit(ctx: Context<MintDpit>, amount: u64) -> Result<()> {
        require!(amount > 0, DpitError::InvalidAmount);

        // Calculate required amounts of each underlying token based on weights
        let token_a_amount = amount
            .checked_mul(TOKEN_A_WEIGHT)
            .ok_or(DpitError::MathOverflow)?
            .checked_div(BASIS_POINTS)
            .ok_or(DpitError::MathOverflow)?;

        let token_b_amount = amount
            .checked_mul(TOKEN_B_WEIGHT)
            .ok_or(DpitError::MathOverflow)?
            .checked_div(BASIS_POINTS)
            .ok_or(DpitError::MathOverflow)?;

        let token_c_amount = amount
            .checked_mul(TOKEN_C_WEIGHT)
            .ok_or(DpitError::MathOverflow)?
            .checked_div(BASIS_POINTS)
            .ok_or(DpitError::MathOverflow)?;

        // Transfer TokenA from user to vault
        token::transfer(
            CpiContext::new(
                ctx.accounts.token_program.to_account_info(),
                Transfer {
                    from: ctx.accounts.user_token_a.to_account_info(),
                    to: ctx.accounts.token_a_vault.to_account_info(),
                    authority: ctx.accounts.user.to_account_info(),
                },
            ),
            token_a_amount,
        )?;

        // Transfer TokenB from user to vault
        token::transfer(
            CpiContext::new(
                ctx.accounts.token_program.to_account_info(),
                Transfer {
                    from: ctx.accounts.user_token_b.to_account_info(),
                    to: ctx.accounts.token_b_vault.to_account_info(),
                    authority: ctx.accounts.user.to_account_info(),
                },
            ),
            token_b_amount,
        )?;

        // Transfer TokenC from user to vault
        token::transfer(
            CpiContext::new(
                ctx.accounts.token_program.to_account_info(),
                Transfer {
                    from: ctx.accounts.user_token_c.to_account_info(),
                    to: ctx.accounts.token_c_vault.to_account_info(),
                    authority: ctx.accounts.user.to_account_info(),
                },
            ),
            token_c_amount,
        )?;

        // Mint DPIT tokens to user
        let seeds = &[
            b"index_state".as_ref(),
            &[ctx.accounts.index_state.bump],
        ];
        let signer_seeds = &[&seeds[..]];

        token::mint_to(
            CpiContext::new_with_signer(
                ctx.accounts.token_program.to_account_info(),
                MintTo {
                    mint: ctx.accounts.dpit_mint.to_account_info(),
                    to: ctx.accounts.user_dpit.to_account_info(),
                    authority: ctx.accounts.index_state.to_account_info(),
                },
                signer_seeds,
            ),
            amount,
        )?;

        msg!(
            "Minted {} DPIT tokens. Deposited: TokenA={}, TokenB={}, TokenC={}",
            amount, token_a_amount, token_b_amount, token_c_amount
        );

        Ok(())
    }

    /// Burn DPIT tokens and receive underlying tokens back
    pub fn burn_dpit(ctx: Context<BurnDpit>, amount: u64) -> Result<()> {
        require!(amount > 0, DpitError::InvalidAmount);

        // Calculate amounts of underlying tokens to return
        let token_a_amount = amount
            .checked_mul(TOKEN_A_WEIGHT)
            .ok_or(DpitError::MathOverflow)?
            .checked_div(BASIS_POINTS)
            .ok_or(DpitError::MathOverflow)?;

        let token_b_amount = amount
            .checked_mul(TOKEN_B_WEIGHT)
            .ok_or(DpitError::MathOverflow)?
            .checked_div(BASIS_POINTS)
            .ok_or(DpitError::MathOverflow)?;

        let token_c_amount = amount
            .checked_mul(TOKEN_C_WEIGHT)
            .ok_or(DpitError::MathOverflow)?
            .checked_div(BASIS_POINTS)
            .ok_or(DpitError::MathOverflow)?;

        // Burn DPIT tokens from user
        token::burn(
            CpiContext::new(
                ctx.accounts.token_program.to_account_info(),
                Burn {
                    mint: ctx.accounts.dpit_mint.to_account_info(),
                    from: ctx.accounts.user_dpit.to_account_info(),
                    authority: ctx.accounts.user.to_account_info(),
                },
            ),
            amount,
        )?;

        // Transfer underlying tokens back to user
        let seeds = &[
            b"index_state".as_ref(),
            &[ctx.accounts.index_state.bump],
        ];
        let signer_seeds = &[&seeds[..]];

        // Transfer TokenA
        token::transfer(
            CpiContext::new_with_signer(
                ctx.accounts.token_program.to_account_info(),
                Transfer {
                    from: ctx.accounts.token_a_vault.to_account_info(),
                    to: ctx.accounts.user_token_a.to_account_info(),
                    authority: ctx.accounts.index_state.to_account_info(),
                },
                signer_seeds,
            ),
            token_a_amount,
        )?;

        // Transfer TokenB
        token::transfer(
            CpiContext::new_with_signer(
                ctx.accounts.token_program.to_account_info(),
                Transfer {
                    from: ctx.accounts.token_b_vault.to_account_info(),
                    to: ctx.accounts.user_token_b.to_account_info(),
                    authority: ctx.accounts.index_state.to_account_info(),
                },
                signer_seeds,
            ),
            token_b_amount,
        )?;

        // Transfer TokenC
        token::transfer(
            CpiContext::new_with_signer(
                ctx.accounts.token_program.to_account_info(),
                Transfer {
                    from: ctx.accounts.token_c_vault.to_account_info(),
                    to: ctx.accounts.user_token_c.to_account_info(),
                    authority: ctx.accounts.index_state.to_account_info(),
                },
                signer_seeds,
            ),
            token_c_amount,
        )?;

        msg!(
            "Burned {} DPIT tokens. Returned: TokenA={}, TokenB={}, TokenC={}",
            amount, token_a_amount, token_b_amount, token_c_amount
        );

        Ok(())
    }

    /// Stake DPIT tokens for the lock period to earn rewards
    pub fn stake(ctx: Context<Stake>, amount: u64) -> Result<()> {
        require!(amount > 0, DpitError::InvalidAmount);

        let stake_account = &mut ctx.accounts.stake_account;
        let index_state = &mut ctx.accounts.index_state;
        let clock = Clock::get()?;

        // If user already has a stake, they must unstake first
        require!(stake_account.amount == 0, DpitError::AlreadyStaked);

        // Transfer DPIT from user to stake vault
        token::transfer(
            CpiContext::new(
                ctx.accounts.token_program.to_account_info(),
                Transfer {
                    from: ctx.accounts.user_dpit.to_account_info(),
                    to: ctx.accounts.stake_vault.to_account_info(),
                    authority: ctx.accounts.user.to_account_info(),
                },
            ),
            amount,
        )?;

        // Initialize stake account
        stake_account.owner = ctx.accounts.user.key();
        stake_account.amount = amount;
        stake_account.stake_timestamp = clock.unix_timestamp;
        stake_account.bump = ctx.bumps.stake_account;

        // Update global staking stats
        index_state.total_staked = index_state
            .total_staked
            .checked_add(amount)
            .ok_or(DpitError::MathOverflow)?;

        msg!(
            "Staked {} DPIT tokens at timestamp {}",
            amount, clock.unix_timestamp
        );

        Ok(())
    }

    /// Unstake DPIT tokens - applies penalty if before lock period ends
    /// Rewards are given if unstaking after the full lock period
    pub fn unstake(ctx: Context<Unstake>) -> Result<()> {
        let stake_account = &mut ctx.accounts.stake_account;
        let index_state = &mut ctx.accounts.index_state;
        let clock = Clock::get()?;

        require!(stake_account.amount > 0, DpitError::NoStake);

        let staked_amount = stake_account.amount;
        let stake_duration = clock.unix_timestamp
            .checked_sub(stake_account.stake_timestamp)
            .ok_or(DpitError::MathOverflow)?;

        let (amount_to_return, penalty_amount, reward_amount) =
            calculate_unstake_amounts(staked_amount, stake_duration)?;

        let seeds = &[
            b"index_state".as_ref(),
            &[index_state.bump],
        ];
        let signer_seeds = &[&seeds[..]];

        // Transfer tokens back to user (minus penalty, plus rewards if applicable)
        token::transfer(
            CpiContext::new_with_signer(
                ctx.accounts.token_program.to_account_info(),
                Transfer {
                    from: ctx.accounts.stake_vault.to_account_info(),
                    to: ctx.accounts.user_dpit.to_account_info(),
                    authority: ctx.accounts.index_state.to_account_info(),
                },
                signer_seeds,
            ),
            amount_to_return,
        )?;

        // Update global state
        index_state.total_staked = index_state
            .total_staked
            .checked_sub(staked_amount)
            .ok_or(DpitError::MathOverflow)?;

        // Add penalty to the pool for distribution to remaining stakers
        if penalty_amount > 0 {
            index_state.total_penalty_pool = index_state
                .total_penalty_pool
                .checked_add(penalty_amount)
                .ok_or(DpitError::MathOverflow)?;
        }

        // Reset stake account
        stake_account.amount = 0;
        stake_account.stake_timestamp = 0;

        msg!(
            "Unstaked {} DPIT. Returned: {}, Penalty: {}, Reward: {}",
            staked_amount, amount_to_return, penalty_amount, reward_amount
        );

        Ok(())
    }

    /// Claim rewards from the penalty pool (proportional to stake amount)
    pub fn claim_penalty_rewards(ctx: Context<ClaimPenaltyRewards>) -> Result<()> {
        let stake_account = &ctx.accounts.stake_account;
        let index_state = &mut ctx.accounts.index_state;

        require!(stake_account.amount > 0, DpitError::NoStake);
        require!(index_state.total_penalty_pool > 0, DpitError::NoPenaltyPool);
        require!(index_state.total_staked > 0, DpitError::NoStakers);

        // Calculate user's share of penalty pool
        let user_share = stake_account.amount
            .checked_mul(index_state.total_penalty_pool)
            .ok_or(DpitError::MathOverflow)?
            .checked_div(index_state.total_staked)
            .ok_or(DpitError::MathOverflow)?;

        require!(user_share > 0, DpitError::InvalidAmount);

        let seeds = &[
            b"index_state".as_ref(),
            &[index_state.bump],
        ];
        let signer_seeds = &[&seeds[..]];

        // Transfer penalty rewards to user
        token::transfer(
            CpiContext::new_with_signer(
                ctx.accounts.token_program.to_account_info(),
                Transfer {
                    from: ctx.accounts.stake_vault.to_account_info(),
                    to: ctx.accounts.user_dpit.to_account_info(),
                    authority: ctx.accounts.index_state.to_account_info(),
                },
                signer_seeds,
            ),
            user_share,
        )?;

        // Reduce penalty pool
        index_state.total_penalty_pool = index_state
            .total_penalty_pool
            .checked_sub(user_share)
            .ok_or(DpitError::MathOverflow)?;

        msg!("Claimed {} DPIT from penalty pool", user_share);

        Ok(())
    }

    /// Get current price of DPIT based on underlying token prices and weights
    pub fn get_dpit_price(_ctx: Context<GetPrice>) -> Result<u64> {
        let price = calculate_dpit_price();
        msg!("Current DPIT price: {}", price);
        Ok(price)
    }

    /// Calculate penalty rate for a given stake duration (for UI display)
    pub fn get_penalty_rate(_ctx: Context<GetPenaltyRate>, stake_duration_seconds: i64) -> Result<u64> {
        let penalty_rate = calculate_penalty_rate(stake_duration_seconds);
        msg!("Penalty rate for {} seconds: {}%", stake_duration_seconds, penalty_rate * 100 / BASIS_POINTS);
        Ok(penalty_rate)
    }
}

// ============================================================================
// HELPER FUNCTIONS
// ============================================================================

/// Calculate the linear penalty rate based on stake duration
/// Day 1: 30% penalty, Day 30: 0% penalty (linear decrease)
fn calculate_penalty_rate(stake_duration_seconds: i64) -> u64 {
    if stake_duration_seconds >= LOCK_PERIOD_SECONDS {
        return 0;
    }

    if stake_duration_seconds <= 0 {
        return MAX_PENALTY_BPS;
    }

    // Linear decrease: penalty = MAX_PENALTY * (1 - duration / LOCK_PERIOD)
    let remaining_time = LOCK_PERIOD_SECONDS - stake_duration_seconds;
    let penalty = (MAX_PENALTY_BPS as i64)
        .checked_mul(remaining_time)
        .unwrap_or(0)
        .checked_div(LOCK_PERIOD_SECONDS)
        .unwrap_or(0);

    penalty as u64
}

/// Calculate amounts to return on unstake (principal, penalty, reward)
fn calculate_unstake_amounts(
    staked_amount: u64,
    stake_duration: i64,
) -> Result<(u64, u64, u64)> {
    let penalty_rate = calculate_penalty_rate(stake_duration);

    if penalty_rate > 0 {
        // Early withdrawal - apply penalty
        let penalty_amount = staked_amount
            .checked_mul(penalty_rate)
            .ok_or(DpitError::MathOverflow)?
            .checked_div(BASIS_POINTS)
            .ok_or(DpitError::MathOverflow)?;

        let amount_to_return = staked_amount
            .checked_sub(penalty_amount)
            .ok_or(DpitError::MathOverflow)?;

        Ok((amount_to_return, penalty_amount, 0))
    } else {
        // Full lock period completed - give rewards
        let reward_amount = staked_amount
            .checked_mul(REWARD_RATE_BPS)
            .ok_or(DpitError::MathOverflow)?
            .checked_div(BASIS_POINTS)
            .ok_or(DpitError::MathOverflow)?;

        let amount_to_return = staked_amount
            .checked_add(reward_amount)
            .ok_or(DpitError::MathOverflow)?;

        Ok((amount_to_return, 0, reward_amount))
    }
}

/// Calculate DPIT price based on underlying token prices and weights
fn calculate_dpit_price() -> u64 {
    let weighted_a = TOKEN_A_PRICE
        .checked_mul(TOKEN_A_WEIGHT)
        .unwrap_or(0)
        .checked_div(BASIS_POINTS)
        .unwrap_or(0);

    let weighted_b = TOKEN_B_PRICE
        .checked_mul(TOKEN_B_WEIGHT)
        .unwrap_or(0)
        .checked_div(BASIS_POINTS)
        .unwrap_or(0);

    let weighted_c = TOKEN_C_PRICE
        .checked_mul(TOKEN_C_WEIGHT)
        .unwrap_or(0)
        .checked_div(BASIS_POINTS)
        .unwrap_or(0);

    weighted_a
        .checked_add(weighted_b)
        .unwrap_or(0)
        .checked_add(weighted_c)
        .unwrap_or(0)
}

// ============================================================================
// ACCOUNT STRUCTURES
// ============================================================================

#[account]
#[derive(Default)]
pub struct IndexState {
    /// Program authority
    pub authority: Pubkey,
    /// DPIT token mint
    pub dpit_mint: Pubkey,
    /// Vault for TokenA
    pub token_a_vault: Pubkey,
    /// Vault for TokenB
    pub token_b_vault: Pubkey,
    /// Vault for TokenC
    pub token_c_vault: Pubkey,
    /// Total DPIT tokens currently staked
    pub total_staked: u64,
    /// Total penalty pool available for distribution
    pub total_penalty_pool: u64,
    /// PDA bump seed
    pub bump: u8,
}

impl IndexState {
    pub const LEN: usize = 8 + // discriminator
        32 + // authority
        32 + // dpit_mint
        32 + // token_a_vault
        32 + // token_b_vault
        32 + // token_c_vault
        8 +  // total_staked
        8 +  // total_penalty_pool
        1;   // bump
}

#[account]
#[derive(Default)]
pub struct StakeAccount {
    /// Owner of the stake
    pub owner: Pubkey,
    /// Amount of DPIT staked
    pub amount: u64,
    /// Timestamp when stake was created
    pub stake_timestamp: i64,
    /// PDA bump seed
    pub bump: u8,
}

impl StakeAccount {
    pub const LEN: usize = 8 + // discriminator
        32 + // owner
        8 +  // amount
        8 +  // stake_timestamp
        1;   // bump
}

// ============================================================================
// INSTRUCTION CONTEXTS
// ============================================================================

#[derive(Accounts)]
pub struct Initialize<'info> {
    #[account(mut)]
    pub authority: Signer<'info>,

    #[account(
        init,
        payer = authority,
        space = IndexState::LEN,
        seeds = [b"index_state"],
        bump
    )]
    pub index_state: Account<'info, IndexState>,

    /// DPIT token mint - authority should be the index_state PDA
    #[account(
        init,
        payer = authority,
        mint::decimals = 9,
        mint::authority = index_state,
        seeds = [b"dpit_mint"],
        bump
    )]
    pub dpit_mint: Account<'info, Mint>,

    /// Vault for TokenA deposits
    #[account(
        init,
        payer = authority,
        token::mint = token_a_mint,
        token::authority = index_state,
        seeds = [b"vault_a"],
        bump
    )]
    pub token_a_vault: Account<'info, TokenAccount>,

    /// Vault for TokenB deposits
    #[account(
        init,
        payer = authority,
        token::mint = token_b_mint,
        token::authority = index_state,
        seeds = [b"vault_b"],
        bump
    )]
    pub token_b_vault: Account<'info, TokenAccount>,

    /// Vault for TokenC deposits
    #[account(
        init,
        payer = authority,
        token::mint = token_c_mint,
        token::authority = index_state,
        seeds = [b"vault_c"],
        bump
    )]
    pub token_c_vault: Account<'info, TokenAccount>,

    /// Vault for staked DPIT tokens
    #[account(
        init,
        payer = authority,
        token::mint = dpit_mint,
        token::authority = index_state,
        seeds = [b"stake_vault"],
        bump
    )]
    pub stake_vault: Account<'info, TokenAccount>,

    pub token_a_mint: Account<'info, Mint>,
    pub token_b_mint: Account<'info, Mint>,
    pub token_c_mint: Account<'info, Mint>,

    pub system_program: Program<'info, System>,
    pub token_program: Program<'info, Token>,
    pub rent: Sysvar<'info, Rent>,
}

#[derive(Accounts)]
pub struct MintDpit<'info> {
    #[account(mut)]
    pub user: Signer<'info>,

    #[account(
        mut,
        seeds = [b"index_state"],
        bump = index_state.bump
    )]
    pub index_state: Account<'info, IndexState>,

    #[account(
        mut,
        seeds = [b"dpit_mint"],
        bump
    )]
    pub dpit_mint: Account<'info, Mint>,

    #[account(
        mut,
        constraint = user_dpit.owner == user.key(),
        constraint = user_dpit.mint == dpit_mint.key()
    )]
    pub user_dpit: Account<'info, TokenAccount>,

    #[account(
        mut,
        constraint = user_token_a.owner == user.key()
    )]
    pub user_token_a: Account<'info, TokenAccount>,

    #[account(
        mut,
        constraint = user_token_b.owner == user.key()
    )]
    pub user_token_b: Account<'info, TokenAccount>,

    #[account(
        mut,
        constraint = user_token_c.owner == user.key()
    )]
    pub user_token_c: Account<'info, TokenAccount>,

    #[account(
        mut,
        seeds = [b"vault_a"],
        bump
    )]
    pub token_a_vault: Account<'info, TokenAccount>,

    #[account(
        mut,
        seeds = [b"vault_b"],
        bump
    )]
    pub token_b_vault: Account<'info, TokenAccount>,

    #[account(
        mut,
        seeds = [b"vault_c"],
        bump
    )]
    pub token_c_vault: Account<'info, TokenAccount>,

    pub token_program: Program<'info, Token>,
}

#[derive(Accounts)]
pub struct BurnDpit<'info> {
    #[account(mut)]
    pub user: Signer<'info>,

    #[account(
        mut,
        seeds = [b"index_state"],
        bump = index_state.bump
    )]
    pub index_state: Account<'info, IndexState>,

    #[account(
        mut,
        seeds = [b"dpit_mint"],
        bump
    )]
    pub dpit_mint: Account<'info, Mint>,

    #[account(
        mut,
        constraint = user_dpit.owner == user.key(),
        constraint = user_dpit.mint == dpit_mint.key()
    )]
    pub user_dpit: Account<'info, TokenAccount>,

    #[account(
        mut,
        constraint = user_token_a.owner == user.key()
    )]
    pub user_token_a: Account<'info, TokenAccount>,

    #[account(
        mut,
        constraint = user_token_b.owner == user.key()
    )]
    pub user_token_b: Account<'info, TokenAccount>,

    #[account(
        mut,
        constraint = user_token_c.owner == user.key()
    )]
    pub user_token_c: Account<'info, TokenAccount>,

    #[account(
        mut,
        seeds = [b"vault_a"],
        bump
    )]
    pub token_a_vault: Account<'info, TokenAccount>,

    #[account(
        mut,
        seeds = [b"vault_b"],
        bump
    )]
    pub token_b_vault: Account<'info, TokenAccount>,

    #[account(
        mut,
        seeds = [b"vault_c"],
        bump
    )]
    pub token_c_vault: Account<'info, TokenAccount>,

    pub token_program: Program<'info, Token>,
}

#[derive(Accounts)]
pub struct Stake<'info> {
    #[account(mut)]
    pub user: Signer<'info>,

    #[account(
        mut,
        seeds = [b"index_state"],
        bump = index_state.bump
    )]
    pub index_state: Account<'info, IndexState>,

    #[account(
        init_if_needed,
        payer = user,
        space = StakeAccount::LEN,
        seeds = [b"stake", user.key().as_ref()],
        bump
    )]
    pub stake_account: Account<'info, StakeAccount>,

    #[account(
        mut,
        constraint = user_dpit.owner == user.key()
    )]
    pub user_dpit: Account<'info, TokenAccount>,

    #[account(
        mut,
        seeds = [b"stake_vault"],
        bump
    )]
    pub stake_vault: Account<'info, TokenAccount>,

    pub system_program: Program<'info, System>,
    pub token_program: Program<'info, Token>,
}

#[derive(Accounts)]
pub struct Unstake<'info> {
    #[account(mut)]
    pub user: Signer<'info>,

    #[account(
        mut,
        seeds = [b"index_state"],
        bump = index_state.bump
    )]
    pub index_state: Account<'info, IndexState>,

    #[account(
        mut,
        seeds = [b"stake", user.key().as_ref()],
        bump = stake_account.bump,
        constraint = stake_account.owner == user.key()
    )]
    pub stake_account: Account<'info, StakeAccount>,

    #[account(
        mut,
        constraint = user_dpit.owner == user.key()
    )]
    pub user_dpit: Account<'info, TokenAccount>,

    #[account(
        mut,
        seeds = [b"stake_vault"],
        bump
    )]
    pub stake_vault: Account<'info, TokenAccount>,

    pub token_program: Program<'info, Token>,
}

#[derive(Accounts)]
pub struct ClaimPenaltyRewards<'info> {
    #[account(mut)]
    pub user: Signer<'info>,

    #[account(
        mut,
        seeds = [b"index_state"],
        bump = index_state.bump
    )]
    pub index_state: Account<'info, IndexState>,

    #[account(
        seeds = [b"stake", user.key().as_ref()],
        bump = stake_account.bump,
        constraint = stake_account.owner == user.key()
    )]
    pub stake_account: Account<'info, StakeAccount>,

    #[account(
        mut,
        constraint = user_dpit.owner == user.key()
    )]
    pub user_dpit: Account<'info, TokenAccount>,

    #[account(
        mut,
        seeds = [b"stake_vault"],
        bump
    )]
    pub stake_vault: Account<'info, TokenAccount>,

    pub token_program: Program<'info, Token>,
}

#[derive(Accounts)]
pub struct GetPrice<'info> {
    pub index_state: Account<'info, IndexState>,
}

#[derive(Accounts)]
pub struct GetPenaltyRate<'info> {
    pub index_state: Account<'info, IndexState>,
}

// ============================================================================
// ERROR CODES
// ============================================================================

#[error_code]
pub enum DpitError {
    #[msg("Invalid amount provided")]
    InvalidAmount,
    #[msg("Math overflow occurred")]
    MathOverflow,
    #[msg("User already has an active stake")]
    AlreadyStaked,
    #[msg("No active stake found")]
    NoStake,
    #[msg("No penalty pool available")]
    NoPenaltyPool,
    #[msg("No stakers in the pool")]
    NoStakers,
    #[msg("Unauthorized access")]
    Unauthorized,
}
