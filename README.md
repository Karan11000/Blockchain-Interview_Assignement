# DePIN Index Token (DPIT) Smart Contract

A Solana smart contract implementing an index token that represents a basket of 3 DePIN tokens with staking and early redemption penalty mechanisms.

## Features

- **Index Token (DPIT):** Represents a weighted basket of 3 underlying tokens
  - TokenA: 40% weight
  - TokenB: 30% weight
  - TokenC: 30% weight

- **Mint/Burn:** Create and redeem DPIT tokens by depositing/withdrawing underlying tokens

- **Staking:** Lock DPIT for 30 days to earn 1% rewards

- **Early Redemption Penalty:** Linear penalty from 30% (day 1) to 0% (day 30)

- **Penalty Distribution:** Penalties collected are distributed to remaining stakers

## Project Structure

```
├── programs/
│   └── depin-index-token/
│       ├── Cargo.toml
│       └── src/
│           └── lib.rs          # Main contract code
├── tests/
│   └── depin-index-token.ts    # Test suite
├── docs/
│   └── TECHNICAL_DOCUMENT.md   # Technical documentation
├── Anchor.toml
├── Cargo.toml
└── package.json
```

## Prerequisites

- [Rust](https://rustup.rs/) (1.70+)
- [Solana CLI](https://docs.solana.com/cli/install-solana-cli-tools) (1.17+)
- [Anchor](https://www.anchor-lang.com/docs/installation) (0.29+)
- [Node.js](https://nodejs.org/) (18+)
- [Yarn](https://yarnpkg.com/)

## Installation

1. **Clone the repository:**
   ```bash
   git clone <repository-url>
   cd depin-index-token
   ```

2. **Install dependencies:**
   ```bash
   yarn install
   ```

3. **Build the program:**
   ```bash
   anchor build
   ```

4. **Update program ID (if needed):**
   ```bash
   # Get the generated program ID
   solana address -k target/deploy/depin_index_token-keypair.json

   # Update the ID in:
   # - programs/depin-index-token/src/lib.rs (declare_id!)
   # - Anchor.toml (programs.localnet/devnet)
   ```

## Running Tests

1. **Start local validator:**
   ```bash
   solana-test-validator
   ```

2. **Run tests:**
   ```bash
   anchor test
   ```

   Or run tests with local validator:
   ```bash
   anchor test --skip-local-validator
   ```

## Deployment

### Localnet

```bash
# Start local validator
solana-test-validator

# Configure CLI for localnet
solana config set --url localhost

# Deploy
anchor deploy
```

### Devnet

```bash
# Configure CLI for devnet
solana config set --url devnet

# Airdrop SOL for deployment fees
solana airdrop 2

# Deploy
anchor deploy --provider.cluster devnet
```

## Interacting with the Contract

### Using Anchor CLI

```bash
# Initialize the index
anchor run initialize

# Or use the TypeScript client
npx ts-node scripts/interact.ts
```

### Program Instructions

| Instruction | Description |
|-------------|-------------|
| `initialize` | Set up the DPIT index and vaults |
| `mint_dpit` | Mint DPIT by depositing underlying tokens |
| `burn_dpit` | Burn DPIT to receive underlying tokens |
| `stake` | Stake DPIT for the 30-day lock period |
| `unstake` | Withdraw stake (with penalty if early) |
| `claim_penalty_rewards` | Claim share of penalty pool |
| `get_dpit_price` | Get current DPIT price |
| `get_penalty_rate` | Calculate penalty for given duration |

### Account Structure

**IndexState (PDA: `["index_state"]`):**
- Global state including total staked, penalty pool

**StakeAccount (PDA: `["stake", user_pubkey]`):**
- Per-user stake information

**Token Vaults (PDAs):**
- `["vault_a"]` - TokenA vault
- `["vault_b"]` - TokenB vault
- `["vault_c"]` - TokenC vault
- `["stake_vault"]` - Staked DPIT vault

## Contract Constants

| Constant | Value | Description |
|----------|-------|-------------|
| `TOKEN_A_WEIGHT` | 4000 (40%) | Weight of TokenA in index |
| `TOKEN_B_WEIGHT` | 3000 (30%) | Weight of TokenB in index |
| `TOKEN_C_WEIGHT` | 3000 (30%) | Weight of TokenC in index |
| `LOCK_PERIOD` | 30 days | Staking lock period |
| `REWARD_RATE` | 1% | Reward for full lock period |
| `MAX_PENALTY` | 30% | Maximum early withdrawal penalty |

## Example: Penalty Calculation

```
Day 1:  30% penalty
Day 15: 15% penalty
Day 29: ~3% penalty
Day 30: 0% penalty + 1% reward
```

## Documentation

See [TECHNICAL_DOCUMENT.md](docs/TECHNICAL_DOCUMENT.md) for detailed technical documentation including:
- Function descriptions
- Index balance mechanics
- Penalty calculation formulas
- Security considerations

## Security Considerations

1. **Integer Overflow Protection:** All arithmetic uses checked operations
2. **Access Control:** PDA-based authority and signer verification
3. **State Validation:** Constraints prevent invalid state transitions
4. **Reentrancy Protection:** Follows checks-effects-interactions pattern

## License

MIT
