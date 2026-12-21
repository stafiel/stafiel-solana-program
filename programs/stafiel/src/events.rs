use anchor_lang::prelude::*;

#[event]
pub struct OrderReceiverCreated {
    pub order_state: Pubkey,
    pub merchant: Pubkey,
    pub mint: Pubkey,
    pub order_business_id_hash: [u8; 32],
    pub fee_bps: u16,
    pub sweep_unlock_at: u64,
    pub creator: Pubkey,
    pub timestamp: i64,
}

#[event]
pub struct PaymentsInitialized {
    pub order_state: Pubkey,
    pub initializer: Pubkey,
    pub payer_count: u16,
    pub initialization_total: u128,
    pub timestamp: i64,
}

#[event]
pub struct OrderSwept {
    pub order_state: Pubkey,
    pub mint: Pubkey,
    pub merchant_amount: u64,
    pub fee_amount: u64,
    pub total_swept: u128,
    pub operator: Pubkey,
    pub timestamp: i64,
}

#[event]
pub struct OrderRefunded {
    pub order_state: Pubkey,
    pub mint: Pubkey,
    pub refund_mode: u8,
    pub refund_total: u64,
    pub refunder: Pubkey,
    pub timestamp: i64,
}

#[event]
pub struct OrderPauseChanged {
    pub order_state: Pubkey,
    pub paused: bool,
    pub sequence: u32,
    pub governor: Pubkey,
    pub timestamp: i64,
}

#[event]
pub struct TreasuryWithdrawal {
    pub mint: Pubkey,
    pub to: Pubkey,
    pub amount: u64,
    pub withdrawer: Pubkey,
    pub mode: u8,
    pub timestamp: i64,
}
