use anchor_lang::{
  prelude::*,
  solana_program::{
    instruction::{AccountMeta, Instruction},
    program::invoke,
  },
};
use solana_program::keccak;

pub struct VerifyCompressedNftArgs<'info> {
  /// CHECK: Why are you yelling at me here, anchor?
  pub merkle_tree: AccountInfo<'info>,
  /// CHECK: Why are you yelling at me here, anchor?
  pub compression_program: AccountInfo<'info>,
  pub data_hash: [u8; 32],
  pub creator_hash: [u8; 32],
  pub owner: Pubkey,
  pub delegate: Pubkey,
  pub root: [u8; 32],
  pub index: u32,
  pub proof_accounts: Vec<AccountInfo<'info>>,
}

// Anchor discriminator for `verify_leaf`: sha256("global:verify_leaf")[..8]
const VERIFY_LEAF_DISCRIMINATOR: [u8; 8] = [124, 220, 22, 223, 104, 10, 250, 224];

// Bubblegum program ID
const BUBBLEGUM_ID: Pubkey = pubkey!("BGUMAp9Gq7iTEuizy4pqaxsTyUCBK68MDfK752saRPUY");

/// Computes the bubblegum asset ID PDA: find_pda(["asset", tree_id, nonce], bubblegum_program)
pub fn get_asset_id(tree_id: &Pubkey, nonce: u64) -> Pubkey {
  Pubkey::find_program_address(
    &[b"asset", tree_id.as_ref(), &nonce.to_le_bytes()],
    &BUBBLEGUM_ID,
  )
  .0
}

/// Computes the LeafSchema V1 hash (keccak of version|id|owner|delegate|nonce|data_hash|creator_hash)
fn leaf_node(
  id: &Pubkey,
  owner: &Pubkey,
  delegate: &Pubkey,
  nonce: u64,
  data_hash: &[u8; 32],
  creator_hash: &[u8; 32],
) -> [u8; 32] {
  keccak::hashv(&[
    &[1u8], // LeafSchema::V1 version byte
    id.as_ref(),
    owner.as_ref(),
    delegate.as_ref(),
    &nonce.to_le_bytes(),
    data_hash.as_ref(),
    creator_hash.as_ref(),
  ])
  .to_bytes()
}

pub fn verify_compressed_nft(args: VerifyCompressedNftArgs) -> Result<()> {
  let nonce = args.index as u64;
  let asset_id = get_asset_id(args.merkle_tree.key, nonce);
  let leaf = leaf_node(
    &asset_id,
    &args.owner,
    &args.delegate,
    nonce,
    &args.data_hash,
    &args.creator_hash,
  );

  // Build instruction data: discriminator + root + leaf_node + index (Borsh layout)
  let mut data = Vec::with_capacity(8 + 32 + 32 + 4);
  data.extend_from_slice(&VERIFY_LEAF_DISCRIMINATOR);
  data.extend_from_slice(&args.root);
  data.extend_from_slice(&leaf);
  data.extend_from_slice(&args.index.to_le_bytes());

  // Build account metas: merkle_tree (non-writable) + proof nodes
  let mut account_metas = Vec::with_capacity(1 + args.proof_accounts.len());
  account_metas.push(AccountMeta::new_readonly(*args.merkle_tree.key, false));
  for proof_account in &args.proof_accounts {
    account_metas.push(AccountMeta::new_readonly(*proof_account.key, false));
  }

  // Build account infos for invoke
  let mut account_infos = Vec::with_capacity(1 + args.proof_accounts.len());
  account_infos.push(args.merkle_tree.clone());
  account_infos.extend_from_slice(&args.proof_accounts);

  let ix = Instruction {
    program_id: *args.compression_program.key,
    accounts: account_metas,
    data,
  };

  invoke(&ix, &account_infos)?;

  Ok(())
}
