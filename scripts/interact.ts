/**
 * DPIT Interaction Script
 *
 * This script demonstrates how to interact with the DePIN Index Token contract.
 * Run with: npx ts-node scripts/interact.ts
 */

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

async function main() {
  // Configure the client
  const provider = anchor.AnchorProvider.env();
  anchor.setProvider(provider);

  const program = anchor.workspace.DepinIndexToken as Program<DepinIndexToken>;
  const authority = provider.wallet;

  console.log("=".repeat(60));
  console.log("DePIN Index Token (DPIT) - Interaction Script");
  console.log("=".repeat(60));
  console.log(`Program ID: ${program.programId.toString()}`);
  console.log(`Authority: ${authority.publicKey.toString()}`);
  console.log("");

  // Derive PDAs
  const [indexStatePda] = anchor.web3.PublicKey.findProgramAddressSync(
    [Buffer.from("index_state")],
    program.programId
  );

  const [dpitMintPda] = anchor.web3.PublicKey.findProgramAddressSync(
    [Buffer.from("dpit_mint")],
    program.programId
  );

  console.log("PDAs:");
  console.log(`  Index State: ${indexStatePda.toString()}`);
  console.log(`  DPIT Mint: ${dpitMintPda.toString()}`);
  console.log("");

  // Try to fetch existing state
  try {
    const indexState = await program.account.indexState.fetch(indexStatePda);
    console.log("Contract State:");
    console.log(`  Total Staked: ${indexState.totalStaked.toString()}`);
    console.log(`  Penalty Pool: ${indexState.totalPenaltyPool.toString()}`);
    console.log("");
  } catch (e) {
    console.log("Contract not initialized yet. Run initialization first.");
  }

  // Calculate and display DPIT price
  const TOKEN_A_PRICE = 1_000_000;
  const TOKEN_B_PRICE = 2_000_000;
  const TOKEN_C_PRICE = 500_000;
  const TOKEN_A_WEIGHT = 4000;
  const TOKEN_B_WEIGHT = 3000;
  const TOKEN_C_WEIGHT = 3000;
  const BASIS_POINTS = 10000;

  const dpitPrice =
    Math.floor((TOKEN_A_PRICE * TOKEN_A_WEIGHT) / BASIS_POINTS) +
    Math.floor((TOKEN_B_PRICE * TOKEN_B_WEIGHT) / BASIS_POINTS) +
    Math.floor((TOKEN_C_PRICE * TOKEN_C_WEIGHT) / BASIS_POINTS);

  console.log("Price Information:");
  console.log(`  TokenA Price: $${TOKEN_A_PRICE / 1_000_000}`);
  console.log(`  TokenB Price: $${TOKEN_B_PRICE / 1_000_000}`);
  console.log(`  TokenC Price: $${TOKEN_C_PRICE / 1_000_000}`);
  console.log(`  DPIT Price: $${dpitPrice / 1_000_000}`);
  console.log("");

  // Display penalty schedule
  console.log("Penalty Schedule:");
  const LOCK_PERIOD = 30 * 24 * 60 * 60;
  const MAX_PENALTY = 3000;

  for (let day = 0; day <= 30; day += 5) {
    const duration = day * 24 * 60 * 60;
    let penalty;
    if (duration >= LOCK_PERIOD) {
      penalty = 0;
    } else {
      const remaining = LOCK_PERIOD - duration;
      penalty = Math.floor((MAX_PENALTY * remaining) / LOCK_PERIOD);
    }
    console.log(`  Day ${day.toString().padStart(2)}: ${(penalty / 100).toFixed(2)}% penalty`);
  }
  console.log("");

  console.log("=".repeat(60));
  console.log("Script completed successfully!");
}

main().catch((err) => {
  console.error("Error:", err);
  process.exit(1);
});
