use anchor_lang::prelude::*;

pub const PLATFORM_CONFIG_SEED: &[u8] = b"platform_config";
pub const ORDER_SEED: &[u8] = b"order";
pub const ORDER_VAULT_AUTH_SEED: &[u8] = b"order_vault_auth";
pub const ORDER_PAYMENT_SEED: &[u8] = b"order_payment";
pub const FEE_TREASURY_SEED: &[u8] = b"fee_treasury";
pub const FEE_TREASURY_AUTH_SEED: &[u8] = b"fee_treasury_auth";
pub const WITHDRAW_WHITELIST_SEED: &[u8] = b"withdraw_whitelist";

pub const PROGRAM_SEED_SCHEMA_VERSION: u16 = 1;
pub const MAX_RECIPIENTS: usize = 20;
pub const MAX_UNLOCK_PERIOD: u64 = 3 * 365 * 24 * 60 * 60;

pub const CLASSIC_TOKEN_PROGRAM_ID: Pubkey = pubkey!("TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA");
pub const ASSOCIATED_TOKEN_PROGRAM_ID: Pubkey =
    pubkey!("ATokenGPvbdGVxr1b2hvZbsiqW5xWH25efTNsLJA8knL");

include!(concat!(env!("OUT_DIR"), "/network_mints.rs"));

pub fn allowed_usdc_mint() -> Option<Pubkey> {
    ALLOWED_USDC_MINT_BYTES.map(Pubkey::new_from_array)
}

pub fn allowed_usdt_mint() -> Option<Pubkey> {
    ALLOWED_USDT_MINT_BYTES.map(Pubkey::new_from_array)
}
