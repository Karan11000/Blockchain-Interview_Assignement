# DePIN Index Token (DPIT) - Technical Documentation

## Overview

The DePIN Index Token (DPIT) is a Solana-based smart contract that creates an index token representing a basket of three hypothetical DePIN (Decentralized Physical Infrastructure Network) tokens. The contract includes staking functionality with an innovative early redemption penalty mechanism.

---

## 1. Main Functions and How They Work

### 1.1 Initialize

**Purpose:** Sets up the DPIT index with all required accounts and vaults.

**Process:**
1. Creates the `IndexState` PDA to store global state
2. Initializes the DPIT token mint with the IndexState as authority
3. Creates three token vaults (TokenA, TokenB, TokenC) for underlying assets
4. Creates a stake vault to hold staked DPIT tokens

### 1.2 Mint DPIT

**Purpose:** Allows users to create DPIT tokens by depositing underlying tokens.

**Process:**
1. User specifies the amount of DPIT to mint
2. Contract calculates required deposits based on weights:
   - TokenA: 40% of DPIT amount
   - TokenB: 30% of DPIT amount
   - TokenC: 30% of DPIT amount
3. Underlying tokens are transferred from user to respective vaults
4. DPIT tokens are minted to user's account

**Example:** To mint 100 DPIT, user deposits:
- 40 TokenA
- 30 TokenB
- 30 TokenC

### 1.3 Burn DPIT

**Purpose:** Allows users to redeem DPIT for underlying tokens.

**Process:**
1. User specifies amount of DPIT to burn
2. Contract calculates underlying token amounts (same weights as minting)
3. DPIT tokens are burned from user's account
4. Underlying tokens are transferred from vaults to user

### 1.4 Stake

**Purpose:** Lock DPIT tokens for a 30-day period to earn rewards.

**Process:**
1. User specifies stake amount
2. DPIT transferred from user to stake vault
3. Stake account created with timestamp and amount
4. Global `total_staked` counter updated

### 1.5 Unstake

**Purpose:** Withdraw staked DPIT tokens with potential penalties or rewards.

**Process:**
1. Calculate stake duration from timestamp
2. If duration < 30 days: Apply linear penalty
3. If duration >= 30 days: Add 1% reward
4. Transfer calculated amount to user
5. Update global state and reset stake account

### 1.6 Claim Penalty Rewards

**Purpose:** Distribute penalty pool to remaining stakers.

**Process:**
1. Calculate user's share: `(user_stake / total_staked) * penalty_pool`
2. Transfer share from stake vault to user
3. Reduce penalty pool by claimed amount

---

## 2. Index Balance Maintenance

### Weight Configuration

The index maintains a fixed weight distribution:

| Token   | Weight | Percentage |
|---------|--------|------------|
| TokenA  | 4000   | 40%        |
| TokenB  | 3000   | 30%        |
| TokenC  | 3000   | 30%        |

### Balance Mechanism

**Minting:** When users mint DPIT, they must deposit underlying tokens in exact proportion to the weights. This ensures the vaults always maintain the correct ratio.

```
dpit_amount = 1000
tokenA_deposit = 1000 * 40% = 400
tokenB_deposit = 1000 * 30% = 300
tokenC_deposit = 1000 * 30% = 300
```

**Burning:** When users burn DPIT, they receive underlying tokens in the same proportions, preserving the index balance.

**No Rebalancing Required:** Since deposits and withdrawals are proportional, the index naturally stays balanced without active rebalancing mechanisms.

---

## 3. Staking Mechanism and Early Redemption Penalty

### Staking Parameters

| Parameter        | Value                    |
|------------------|--------------------------|
| Lock Period      | 30 days (2,592,000 sec)  |
| Reward Rate      | 1% (100 basis points)    |
| Max Penalty      | 30% (3000 basis points)  |

### Penalty Calculation

The penalty decreases **linearly** from 30% at day 0 to 0% at day 30:

```
penalty_rate = MAX_PENALTY × (LOCK_PERIOD - duration) / LOCK_PERIOD
```

**Examples:**

| Day | Duration (sec) | Remaining | Penalty Rate |
|-----|----------------|-----------|--------------|
| 0   | 0              | 30 days   | 30.00%       |
| 1   | 86,400         | 29 days   | 29.00%       |
| 15  | 1,296,000      | 15 days   | 15.00%       |
| 29  | 2,505,600      | 1 day     | 3.33%        |
| 30+ | 2,592,000+     | 0 days    | 0.00%        |

### Penalty Distribution

Penalties collected from early withdrawals are added to `total_penalty_pool`. Active stakers can claim their proportional share:

```
user_share = (user_stake / total_staked) × penalty_pool
```

This creates an incentive for users to:
1. Complete the full lock period
2. Keep funds staked to earn penalty distributions

### Reward Mechanism

Users who complete the full 30-day lock period receive a **1% reward** on their staked amount:

```
reward = staked_amount × 1%
total_return = staked_amount + reward
```

---

## 4. Security Risks and Mitigations

### Risk 1: Integer Overflow/Underflow

**Description:** Arithmetic operations on token amounts could overflow (exceed max value) or underflow (go below zero), leading to incorrect calculations or exploitable conditions.

**Mitigation Implemented:**
- All arithmetic uses Rust's `checked_*` operations (`checked_mul`, `checked_div`, `checked_add`, `checked_sub`)
- Operations return `Result` with explicit error handling
- Math overflow returns `DpitError::MathOverflow` error

```rust
let token_a_amount = amount
    .checked_mul(TOKEN_A_WEIGHT)
    .ok_or(DpitError::MathOverflow)?
    .checked_div(BASIS_POINTS)
    .ok_or(DpitError::MathOverflow)?;
```

### Risk 2: Reentrancy / Cross-Program Invocation Attacks

**Description:** Malicious programs could exploit CPI (Cross-Program Invocation) calls to re-enter the contract and manipulate state.

**Mitigation Implemented:**
- Use Anchor's account validation constraints
- State updates follow checks-effects-interactions pattern
- PDA-based authority prevents unauthorized access
- Token transfers use Anchor's built-in CPI helpers with proper signer seeds

```rust
#[account(
    mut,
    seeds = [b"stake", user.key().as_ref()],
    bump = stake_account.bump,
    constraint = stake_account.owner == user.key()
)]
pub stake_account: Account<'info, StakeAccount>,
```

### Additional Security Measures

1. **Access Control:** All sensitive operations require proper signer verification
2. **Amount Validation:** Zero amounts are rejected with `InvalidAmount` error
3. **State Constraints:** Users cannot stake twice or unstake without active stake
4. **PDA Seeds:** Deterministic account derivation prevents account substitution attacks

---

## Appendix: Contract Constants

```rust
// Token weights (basis points)
TOKEN_A_WEIGHT = 4000  // 40%
TOKEN_B_WEIGHT = 3000  // 30%
TOKEN_C_WEIGHT = 3000  // 30%

// Staking parameters
LOCK_PERIOD = 30 days (2,592,000 seconds)
REWARD_RATE = 100 bps (1%)
MAX_PENALTY = 3000 bps (30%)
BASIS_POINTS = 10000

// Price feed (hardcoded for PoC)
TOKEN_A_PRICE = $1.00
TOKEN_B_PRICE = $2.00
TOKEN_C_PRICE = $0.50
DPIT_PRICE = $1.15 (weighted average)
```
