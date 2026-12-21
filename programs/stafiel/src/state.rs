use anchor_lang::prelude::*;

#[account]
#[derive(Default)]
pub struct PlatformConfig {
    pub deployment: Pubkey,
    pub operator: Pubkey,
    pub governor: Pubkey,
    pub refunder: Pubkey,
    pub expiry_payments_receiver: Pubkey,
    pub withdrawal_signer: Pubkey,
    pub paused: bool,
    pub requires_one_of_two: bool,
    pub rent_receiver: Pubkey,
    pub seed_schema_version: u16,
    pub bump: u8,
}

impl PlatformConfig {
    pub const SPACE: usize = 240;
}

#[account]
#[derive(Default)]
pub struct FeeTreasuryState {
    pub mint: Pubkey,
    pub total_collected: u128,
    pub total_withdrawn: u128,
    pub bump: u8,
}

impl FeeTreasuryState {
    pub const SPACE: usize = 80;
}

#[account]
#[derive(Default)]
pub struct WithdrawalWhitelistEntry {
    pub recipient: Pubkey,
    pub enabled: bool,
    pub bump: u8,
}

impl WithdrawalWhitelistEntry {
    pub const SPACE: usize = 48;
}

#[account]
#[derive(Default)]
pub struct OrderState {
    pub merchant: Pubkey,
    pub mint: Pubkey,
    pub order_business_id_hash: [u8; 32],
    pub api_version: u16,
    pub fee_bps: u16,
    pub min_fee: u64,
    pub max_fee: u64,
    pub sweep_unlock_at: u64,
    pub sweep_unlock_max_at: u64,
    pub payments_initialized: bool,
    pub has_merchant_refunded: bool,
    pub payment_entry_count: u16,
    pub payment_entries_closed: u16,
    pub total_initialized: u128,
    pub total_refunded: u128,
    pub total_swept: u128,
    pub fee_paid: u128,
    pub merchant_paid: u128,
    pub last_settled_effective_balance: u128,
    pub closed: bool,
    pub bump: u8,
    pub paused: bool,
    pub pause_sequence: u32,
}

impl OrderState {
    pub const SPACE: usize = 256;
}

#[account]
#[derive(Default)]
pub struct OrderPaymentEntry {
    pub payer: Pubkey,
    pub initialized_amount: u128,
    pub refunded_amount: u128,
    pub bump: u8,
}

impl OrderPaymentEntry {
    pub const SPACE: usize = 80;
}

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Debug)]
pub struct PaymentEntryInput {
    pub payer: Pubkey,
    pub amount: u64,
}

#[cfg(test)]
mod tests {
    use super::*;
    use anchor_lang::{AccountDeserialize, AccountSerialize, Discriminator};

    #[test]
    fn order_state_pause_fields_use_reserved_tail_without_resizing() {
        let mut state = OrderState::default();
        state.closed = true;
        state.bump = 9;
        state.paused = true;
        state.pause_sequence = 0x0403_0201;

        let mut serialized = Vec::new();
        state.try_serialize(&mut serialized).unwrap();

        assert_eq!(OrderState::SPACE, 256);
        assert_eq!(serialized.len(), 249);
        assert_eq!(serialized[242], 1);
        assert_eq!(serialized[243], 9);
        assert_eq!(serialized[244], 1);
        assert_eq!(&serialized[245..249], &[1, 2, 3, 4]);
        assert_eq!(OrderState::SPACE - serialized.len(), 7);
    }

    #[test]
    fn legacy_zero_filled_tail_deserializes_as_unpaused_sequence_zero() {
        let mut legacy_account_data = vec![0u8; OrderState::SPACE];
        legacy_account_data[..8].copy_from_slice(OrderState::DISCRIMINATOR);
        let mut data = legacy_account_data.as_slice();

        let state = OrderState::try_deserialize(&mut data).unwrap();

        assert!(!state.paused);
        assert_eq!(state.pause_sequence, 0);
    }
}
