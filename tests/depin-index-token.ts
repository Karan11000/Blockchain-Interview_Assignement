import * as anchor from "@coral-xyz/anchor";
import { Program } from "@coral-xyz/anchor";
import { DepinIndexToken } from "../target/types/depin_index_token";
import {
  TOKEN_PROGRAM_ID,
  createMint,
  createAccount,
  mintTo,
  getAccount,
} from "@solana/spl-token";
import { expect } from "chai";

describe("depin-index-token", () => {
  // Configure the client to use the local cluster
  const provider = anchor.AnchorProvider.env();
  anchor.setProvider(provider);

  const program = anchor.workspace.DepinIndexToken as Program<DepinIndexToken>;
  const authority = provider.wallet;

  // Token mints for underlying tokens
  let tokenAMint: anchor.web3.PublicKey;
  let tokenBMint: anchor.web3.PublicKey;
  let tokenCMint: anchor.web3.PublicKey;

  // PDAs
  let indexStatePda: anchor.web3.PublicKey;
  let dpitMintPda: anchor.web3.PublicKey;
  let tokenAVaultPda: anchor.web3.PublicKey;
  let tokenBVaultPda: anchor.web3.PublicKey;
  let tokenCVaultPda: anchor.web3.PublicKey;
  let stakeVaultPda: anchor.web3.PublicKey;

  // User token accounts
  let userTokenA: anchor.web3.PublicKey;
  let userTokenB: anchor.web3.PublicKey;
  let userTokenC: anchor.web3.PublicKey;
  let userDpit: anchor.web3.PublicKey;

  // Test user
  const user = anchor.web3.Keypair.generate();

  // Constants from the contract
  const TOKEN_A_WEIGHT = 4000; // 40%
  const TOKEN_B_WEIGHT = 3000; // 30%
  const TOKEN_C_WEIGHT = 3000; // 30%
  const BASIS_POINTS = 10000;
  const LOCK_PERIOD_SECONDS = 30 * 24 * 60 * 60; // 30 days
  const MAX_PENALTY_BPS = 3000; // 30%
  const REWARD_RATE_BPS = 100; // 1%

  before(async () => {
    // Airdrop SOL to user for transaction fees
    const airdropSig = await provider.connection.requestAirdrop(
      user.publicKey,
      10 * anchor.web3.LAMPORTS_PER_SOL
    );
    await provider.connection.confirmTransaction(airdropSig);

    // Create underlying token mints
    tokenAMint = await createMint(
      provider.connection,
      (authority as any).payer,
      authority.publicKey,
      null,
      9
    );

    tokenBMint = await createMint(
      provider.connection,
      (authority as any).payer,
      authority.publicKey,
      null,
      9
    );

    tokenCMint = await createMint(
      provider.connection,
      (authority as any).payer,
      authority.publicKey,
      null,
      9
    );

    // Derive PDAs
    [indexStatePda] = anchor.web3.PublicKey.findProgramAddressSync(
      [Buffer.from("index_state")],
      program.programId
    );

    [dpitMintPda] = anchor.web3.PublicKey.findProgramAddressSync(
      [Buffer.from("dpit_mint")],
      program.programId
    );

    [tokenAVaultPda] = anchor.web3.PublicKey.findProgramAddressSync(
      [Buffer.from("vault_a")],
      program.programId
    );

    [tokenBVaultPda] = anchor.web3.PublicKey.findProgramAddressSync(
      [Buffer.from("vault_b")],
      program.programId
    );

    [tokenCVaultPda] = anchor.web3.PublicKey.findProgramAddressSync(
      [Buffer.from("vault_c")],
      program.programId
    );

    [stakeVaultPda] = anchor.web3.PublicKey.findProgramAddressSync(
      [Buffer.from("stake_vault")],
      program.programId
    );

    // Create user token accounts for underlying tokens
    userTokenA = await createAccount(
      provider.connection,
      (authority as any).payer,
      tokenAMint,
      user.publicKey
    );

    userTokenB = await createAccount(
      provider.connection,
      (authority as any).payer,
      tokenBMint,
      user.publicKey
    );

    userTokenC = await createAccount(
      provider.connection,
      (authority as any).payer,
      tokenCMint,
      user.publicKey
    );

    // Mint underlying tokens to user
    const mintAmount = 1_000_000_000_000; // 1000 tokens with 9 decimals

    await mintTo(
      provider.connection,
      (authority as any).payer,
      tokenAMint,
      userTokenA,
      authority.publicKey,
      mintAmount
    );

    await mintTo(
      provider.connection,
      (authority as any).payer,
      tokenBMint,
      userTokenB,
      authority.publicKey,
      mintAmount
    );

    await mintTo(
      provider.connection,
      (authority as any).payer,
      tokenCMint,
      userTokenC,
      authority.publicKey,
      mintAmount
    );
  });

  describe("Initialize", () => {
    it("should initialize the DPIT index", async () => {
      const tx = await program.methods
        .initialize()
        .accounts({
          authority: authority.publicKey,
          indexState: indexStatePda,
          dpitMint: dpitMintPda,
          tokenAVault: tokenAVaultPda,
          tokenBVault: tokenBVaultPda,
          tokenCVault: tokenCVaultPda,
          stakeVault: stakeVaultPda,
          tokenAMint: tokenAMint,
          tokenBMint: tokenBMint,
          tokenCMint: tokenCMint,
          systemProgram: anchor.web3.SystemProgram.programId,
          tokenProgram: TOKEN_PROGRAM_ID,
          rent: anchor.web3.SYSVAR_RENT_PUBKEY,
        })
        .rpc();

      console.log("Initialize transaction:", tx);

      // Verify index state
      const indexState = await program.account.indexState.fetch(indexStatePda);
      expect(indexState.authority.toString()).to.equal(authority.publicKey.toString());
      expect(indexState.dpitMint.toString()).to.equal(dpitMintPda.toString());
      expect(indexState.totalStaked.toNumber()).to.equal(0);
      expect(indexState.totalPenaltyPool.toNumber()).to.equal(0);

      // Create user DPIT account after mint is initialized
      userDpit = await createAccount(
        provider.connection,
        (authority as any).payer,
        dpitMintPda,
        user.publicKey
      );
    });
  });

  describe("Mint DPIT", () => {
    it("should mint DPIT tokens when depositing underlying tokens", async () => {
      const mintAmount = new anchor.BN(100_000_000_000); // 100 DPIT

      // Calculate expected deposits
      const expectedTokenA = mintAmount.muln(TOKEN_A_WEIGHT).divn(BASIS_POINTS);
      const expectedTokenB = mintAmount.muln(TOKEN_B_WEIGHT).divn(BASIS_POINTS);
      const expectedTokenC = mintAmount.muln(TOKEN_C_WEIGHT).divn(BASIS_POINTS);

      // Get balances before
      const tokenABefore = await getAccount(provider.connection, userTokenA);
      const tokenBBefore = await getAccount(provider.connection, userTokenB);
      const tokenCBefore = await getAccount(provider.connection, userTokenC);

      const tx = await program.methods
        .mintDpit(mintAmount)
        .accounts({
          user: user.publicKey,
          indexState: indexStatePda,
          dpitMint: dpitMintPda,
          userDpit: userDpit,
          userTokenA: userTokenA,
          userTokenB: userTokenB,
          userTokenC: userTokenC,
          tokenAVault: tokenAVaultPda,
          tokenBVault: tokenBVaultPda,
          tokenCVault: tokenCVaultPda,
          tokenProgram: TOKEN_PROGRAM_ID,
        })
        .signers([user])
        .rpc();

      console.log("Mint DPIT transaction:", tx);

      // Verify DPIT balance
      const dpitAccount = await getAccount(provider.connection, userDpit);
      expect(Number(dpitAccount.amount)).to.equal(mintAmount.toNumber());

      // Verify underlying token deductions
      const tokenAAfter = await getAccount(provider.connection, userTokenA);
      const tokenBAfter = await getAccount(provider.connection, userTokenB);
      const tokenCAfter = await getAccount(provider.connection, userTokenC);

      expect(Number(tokenABefore.amount) - Number(tokenAAfter.amount)).to.equal(
        expectedTokenA.toNumber()
      );
      expect(Number(tokenBBefore.amount) - Number(tokenBAfter.amount)).to.equal(
        expectedTokenB.toNumber()
      );
      expect(Number(tokenCBefore.amount) - Number(tokenCAfter.amount)).to.equal(
        expectedTokenC.toNumber()
      );

      // Verify vault balances
      const vaultA = await getAccount(provider.connection, tokenAVaultPda);
      const vaultB = await getAccount(provider.connection, tokenBVaultPda);
      const vaultC = await getAccount(provider.connection, tokenCVaultPda);

      expect(Number(vaultA.amount)).to.equal(expectedTokenA.toNumber());
      expect(Number(vaultB.amount)).to.equal(expectedTokenB.toNumber());
      expect(Number(vaultC.amount)).to.equal(expectedTokenC.toNumber());
    });

    it("should fail to mint with zero amount", async () => {
      try {
        await program.methods
          .mintDpit(new anchor.BN(0))
          .accounts({
            user: user.publicKey,
            indexState: indexStatePda,
            dpitMint: dpitMintPda,
            userDpit: userDpit,
            userTokenA: userTokenA,
            userTokenB: userTokenB,
            userTokenC: userTokenC,
            tokenAVault: tokenAVaultPda,
            tokenBVault: tokenBVaultPda,
            tokenCVault: tokenCVaultPda,
            tokenProgram: TOKEN_PROGRAM_ID,
          })
          .signers([user])
          .rpc();
        expect.fail("Should have thrown an error");
      } catch (error: any) {
        expect(error.error.errorCode.code).to.equal("InvalidAmount");
      }
    });
  });

  describe("Staking", () => {
    let stakePda: anchor.web3.PublicKey;

    before(() => {
      [stakePda] = anchor.web3.PublicKey.findProgramAddressSync(
        [Buffer.from("stake"), user.publicKey.toBuffer()],
        program.programId
      );
    });

    it("should stake DPIT tokens", async () => {
      const stakeAmount = new anchor.BN(50_000_000_000); // 50 DPIT

      const dpitBefore = await getAccount(provider.connection, userDpit);

      const tx = await program.methods
        .stake(stakeAmount)
        .accounts({
          user: user.publicKey,
          indexState: indexStatePda,
          stakeAccount: stakePda,
          userDpit: userDpit,
          stakeVault: stakeVaultPda,
          systemProgram: anchor.web3.SystemProgram.programId,
          tokenProgram: TOKEN_PROGRAM_ID,
        })
        .signers([user])
        .rpc();

      console.log("Stake transaction:", tx);

      // Verify stake account
      const stakeAccount = await program.account.stakeAccount.fetch(stakePda);
      expect(stakeAccount.owner.toString()).to.equal(user.publicKey.toString());
      expect(stakeAccount.amount.toNumber()).to.equal(stakeAmount.toNumber());

      // Verify DPIT was transferred
      const dpitAfter = await getAccount(provider.connection, userDpit);
      expect(Number(dpitBefore.amount) - Number(dpitAfter.amount)).to.equal(
        stakeAmount.toNumber()
      );

      // Verify global state updated
      const indexState = await program.account.indexState.fetch(indexStatePda);
      expect(indexState.totalStaked.toNumber()).to.equal(stakeAmount.toNumber());
    });

    it("should fail to stake when already staked", async () => {
      try {
        await program.methods
          .stake(new anchor.BN(10_000_000_000))
          .accounts({
            user: user.publicKey,
            indexState: indexStatePda,
            stakeAccount: stakePda,
            userDpit: userDpit,
            stakeVault: stakeVaultPda,
            systemProgram: anchor.web3.SystemProgram.programId,
            tokenProgram: TOKEN_PROGRAM_ID,
          })
          .signers([user])
          .rpc();
        expect.fail("Should have thrown an error");
      } catch (error: any) {
        expect(error.error.errorCode.code).to.equal("AlreadyStaked");
      }
    });
  });

  describe("Early Unstake with Penalty", () => {
    // For this test, we'll use a second user to test early unstaking
    const user2 = anchor.web3.Keypair.generate();
    let user2Dpit: anchor.web3.PublicKey;
    let user2TokenA: anchor.web3.PublicKey;
    let user2TokenB: anchor.web3.PublicKey;
    let user2TokenC: anchor.web3.PublicKey;
    let stake2Pda: anchor.web3.PublicKey;

    before(async () => {
      // Airdrop SOL to user2
      const airdropSig = await provider.connection.requestAirdrop(
        user2.publicKey,
        10 * anchor.web3.LAMPORTS_PER_SOL
      );
      await provider.connection.confirmTransaction(airdropSig);

      // Create token accounts for user2
      user2TokenA = await createAccount(
        provider.connection,
        (authority as any).payer,
        tokenAMint,
        user2.publicKey
      );

      user2TokenB = await createAccount(
        provider.connection,
        (authority as any).payer,
        tokenBMint,
        user2.publicKey
      );

      user2TokenC = await createAccount(
        provider.connection,
        (authority as any).payer,
        tokenCMint,
        user2.publicKey
      );

      user2Dpit = await createAccount(
        provider.connection,
        (authority as any).payer,
        dpitMintPda,
        user2.publicKey
      );

      // Mint underlying tokens to user2
      const mintAmount = 1_000_000_000_000;

      await mintTo(
        provider.connection,
        (authority as any).payer,
        tokenAMint,
        user2TokenA,
        authority.publicKey,
        mintAmount
      );

      await mintTo(
        provider.connection,
        (authority as any).payer,
        tokenBMint,
        user2TokenB,
        authority.publicKey,
        mintAmount
      );

      await mintTo(
        provider.connection,
        (authority as any).payer,
        tokenCMint,
        user2TokenC,
        authority.publicKey,
        mintAmount
      );

      [stake2Pda] = anchor.web3.PublicKey.findProgramAddressSync(
        [Buffer.from("stake"), user2.publicKey.toBuffer()],
        program.programId
      );

      // Mint DPIT for user2
      await program.methods
        .mintDpit(new anchor.BN(100_000_000_000))
        .accounts({
          user: user2.publicKey,
          indexState: indexStatePda,
          dpitMint: dpitMintPda,
          userDpit: user2Dpit,
          userTokenA: user2TokenA,
          userTokenB: user2TokenB,
          userTokenC: user2TokenC,
          tokenAVault: tokenAVaultPda,
          tokenBVault: tokenBVaultPda,
          tokenCVault: tokenCVaultPda,
          tokenProgram: TOKEN_PROGRAM_ID,
        })
        .signers([user2])
        .rpc();

      // Stake DPIT for user2
      await program.methods
        .stake(new anchor.BN(50_000_000_000))
        .accounts({
          user: user2.publicKey,
          indexState: indexStatePda,
          stakeAccount: stake2Pda,
          userDpit: user2Dpit,
          stakeVault: stakeVaultPda,
          systemProgram: anchor.web3.SystemProgram.programId,
          tokenProgram: TOKEN_PROGRAM_ID,
        })
        .signers([user2])
        .rpc();
    });

    it("should apply early redemption penalty on unstake", async () => {
      const stakeAccountBefore = await program.account.stakeAccount.fetch(stake2Pda);
      const stakedAmount = stakeAccountBefore.amount.toNumber();
      const dpitBefore = await getAccount(provider.connection, user2Dpit);

      // Unstake immediately (should have ~30% penalty)
      const tx = await program.methods
        .unstake()
        .accounts({
          user: user2.publicKey,
          indexState: indexStatePda,
          stakeAccount: stake2Pda,
          userDpit: user2Dpit,
          stakeVault: stakeVaultPda,
          tokenProgram: TOKEN_PROGRAM_ID,
        })
        .signers([user2])
        .rpc();

      console.log("Early unstake transaction:", tx);

      // Verify penalty was applied (close to 30% since we unstaked immediately)
      const dpitAfter = await getAccount(provider.connection, user2Dpit);
      const returned = Number(dpitAfter.amount) - Number(dpitBefore.amount);

      // Expected return is stakedAmount - penalty (penalty should be close to 30%)
      // With immediate unstake, penalty should be MAX_PENALTY_BPS (30%)
      const expectedPenalty = Math.floor((stakedAmount * MAX_PENALTY_BPS) / BASIS_POINTS);
      const expectedReturn = stakedAmount - expectedPenalty;

      // Allow small tolerance due to timing
      expect(returned).to.be.closeTo(expectedReturn, expectedReturn * 0.01);

      // Verify penalty pool was updated
      const indexState = await program.account.indexState.fetch(indexStatePda);
      expect(indexState.totalPenaltyPool.toNumber()).to.be.greaterThan(0);

      console.log(`Staked: ${stakedAmount}, Returned: ${returned}, Penalty Pool: ${indexState.totalPenaltyPool.toNumber()}`);
    });
  });

  describe("Burn DPIT", () => {
    it("should burn DPIT and return underlying tokens", async () => {
      // First mint some more DPIT
      const mintAmount = new anchor.BN(50_000_000_000); // 50 DPIT

      await program.methods
        .mintDpit(mintAmount)
        .accounts({
          user: user.publicKey,
          indexState: indexStatePda,
          dpitMint: dpitMintPda,
          userDpit: userDpit,
          userTokenA: userTokenA,
          userTokenB: userTokenB,
          userTokenC: userTokenC,
          tokenAVault: tokenAVaultPda,
          tokenBVault: tokenBVaultPda,
          tokenCVault: tokenCVaultPda,
          tokenProgram: TOKEN_PROGRAM_ID,
        })
        .signers([user])
        .rpc();

      const burnAmount = new anchor.BN(25_000_000_000); // 25 DPIT

      const expectedTokenA = burnAmount.muln(TOKEN_A_WEIGHT).divn(BASIS_POINTS);
      const expectedTokenB = burnAmount.muln(TOKEN_B_WEIGHT).divn(BASIS_POINTS);
      const expectedTokenC = burnAmount.muln(TOKEN_C_WEIGHT).divn(BASIS_POINTS);

      const tokenABefore = await getAccount(provider.connection, userTokenA);
      const tokenBBefore = await getAccount(provider.connection, userTokenB);
      const tokenCBefore = await getAccount(provider.connection, userTokenC);

      const tx = await program.methods
        .burnDpit(burnAmount)
        .accounts({
          user: user.publicKey,
          indexState: indexStatePda,
          dpitMint: dpitMintPda,
          userDpit: userDpit,
          userTokenA: userTokenA,
          userTokenB: userTokenB,
          userTokenC: userTokenC,
          tokenAVault: tokenAVaultPda,
          tokenBVault: tokenBVaultPda,
          tokenCVault: tokenCVaultPda,
          tokenProgram: TOKEN_PROGRAM_ID,
        })
        .signers([user])
        .rpc();

      console.log("Burn DPIT transaction:", tx);

      // Verify underlying tokens returned
      const tokenAAfter = await getAccount(provider.connection, userTokenA);
      const tokenBAfter = await getAccount(provider.connection, userTokenB);
      const tokenCAfter = await getAccount(provider.connection, userTokenC);

      expect(Number(tokenAAfter.amount) - Number(tokenABefore.amount)).to.equal(
        expectedTokenA.toNumber()
      );
      expect(Number(tokenBAfter.amount) - Number(tokenBBefore.amount)).to.equal(
        expectedTokenB.toNumber()
      );
      expect(Number(tokenCAfter.amount) - Number(tokenCBefore.amount)).to.equal(
        expectedTokenC.toNumber()
      );
    });
  });

  describe("Penalty Rate Calculation", () => {
    it("should calculate correct penalty rates", () => {
      // Helper function to calculate penalty locally
      const calculatePenalty = (durationSeconds: number): number => {
        if (durationSeconds >= LOCK_PERIOD_SECONDS) return 0;
        if (durationSeconds <= 0) return MAX_PENALTY_BPS;

        const remainingTime = LOCK_PERIOD_SECONDS - durationSeconds;
        return Math.floor((MAX_PENALTY_BPS * remainingTime) / LOCK_PERIOD_SECONDS);
      };

      // Day 1 (0 seconds): 30% penalty
      expect(calculatePenalty(0)).to.equal(3000);

      // Day 1 (1 day = 86400 seconds): ~29% penalty
      const day1Penalty = calculatePenalty(86400);
      expect(day1Penalty).to.be.closeTo(2900, 50);

      // Day 15 (15 days): ~15% penalty
      const day15Penalty = calculatePenalty(15 * 86400);
      expect(day15Penalty).to.be.closeTo(1500, 50);

      // Day 29 (29 days): ~3.3% penalty
      const day29Penalty = calculatePenalty(29 * 86400);
      expect(day29Penalty).to.be.closeTo(100, 50);

      // Day 30+ (30 days): 0% penalty
      expect(calculatePenalty(LOCK_PERIOD_SECONDS)).to.equal(0);
      expect(calculatePenalty(LOCK_PERIOD_SECONDS + 86400)).to.equal(0);

      console.log("Penalty rates verified:");
      console.log(`  Day 0:  ${calculatePenalty(0) / 100}%`);
      console.log(`  Day 1:  ${day1Penalty / 100}%`);
      console.log(`  Day 15: ${day15Penalty / 100}%`);
      console.log(`  Day 29: ${day29Penalty / 100}%`);
      console.log(`  Day 30: ${calculatePenalty(LOCK_PERIOD_SECONDS) / 100}%`);
    });
  });

  describe("Price Feed", () => {
    it("should calculate correct DPIT price based on weights", () => {
      // Hardcoded prices from contract
      const TOKEN_A_PRICE = 1_000_000; // $1.00
      const TOKEN_B_PRICE = 2_000_000; // $2.00
      const TOKEN_C_PRICE = 500_000;   // $0.50

      // Calculate weighted price
      const weightedA = Math.floor((TOKEN_A_PRICE * TOKEN_A_WEIGHT) / BASIS_POINTS);
      const weightedB = Math.floor((TOKEN_B_PRICE * TOKEN_B_WEIGHT) / BASIS_POINTS);
      const weightedC = Math.floor((TOKEN_C_PRICE * TOKEN_C_WEIGHT) / BASIS_POINTS);

      const dpitPrice = weightedA + weightedB + weightedC;

      // Expected: 0.40 * $1.00 + 0.30 * $2.00 + 0.30 * $0.50 = $0.40 + $0.60 + $0.15 = $1.15
      // In our units: 400000 + 600000 + 150000 = 1150000
      expect(dpitPrice).to.equal(1150000);

      console.log(`DPIT Price: $${dpitPrice / 1_000_000}`);
      console.log(`  TokenA contribution: $${weightedA / 1_000_000} (40% of $1.00)`);
      console.log(`  TokenB contribution: $${weightedB / 1_000_000} (30% of $2.00)`);
      console.log(`  TokenC contribution: $${weightedC / 1_000_000} (30% of $0.50)`);
    });
  });
});
