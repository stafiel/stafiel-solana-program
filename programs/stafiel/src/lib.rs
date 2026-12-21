#![allow(unexpected_cfgs)]

use anchor_lang::prelude::*;

pub mod constants;
pub mod errors;
pub mod events;
pub mod helpers;
pub mod instructions;
pub mod state;

use instructions::*;
use state::PaymentEntryInput;

include!(concat!(env!("OUT_DIR"), "/program_id.rs"));

#[program]
pub mod stafiel {
    use super::*;

    pub fn bootstrap_platform_config(
        ctx: Context<BootstrapPlatformConfig>,
        deployment: Pubkey,
        operator: Pubkey,
        governor: Pubkey,
        refunder: Pubkey,
        expiry_payments_receiver: Pubkey,
        seed_schema_version: u16,
    ) -> Result<()> {
        require_keys_eq!(
            deployment,
            ctx.accounts.deployment.key(),
            errors::CmsError::Unauthorized
        );
        governance::bootstrap_platform_config(
            ctx,
            operator,
            governor,
            refunder,
            expiry_payments_receiver,
            seed_schema_version,
        )
    }

    pub fn update_platform_role(
        ctx: Context<UpdatePlatformRole>,
        role_type: u8,
        new_pubkey: Pubkey,
    ) -> Result<()> {
        governance::update_platform_role(ctx, role_type, new_pubkey)
    }

    pub fn pause_program(ctx: Context<ToggleProgramPause>) -> Result<()> {
        governance::pause_program(ctx)
    }

    pub fn resume_program(ctx: Context<ToggleProgramPause>) -> Result<()> {
        governance::resume_program(ctx)
    }

    pub fn create_order_receiver(
        ctx: Context<CreateOrderReceiver>,
        merchant: Pubkey,
        order_business_id_hash: [u8; 32],
        mint: Pubkey,
        api_version: u16,
        fee_bps: u16,
        min_fee: u64,
        max_fee: u64,
        sweep_unlock_at: u64,
    ) -> Result<()> {
        require_keys_eq!(
            merchant,
            ctx.accounts.merchant.key(),
            errors::CmsError::Unauthorized
        );
        require!(
            merchant != Pubkey::default(),
            errors::CmsError::InvalidMerchantAddress
        );
        require_keys_eq!(
            mint,
            ctx.accounts.mint.key(),
            errors::CmsError::InvalidTokenAccount
        );
        order::create_order_receiver(
            ctx,
            order_business_id_hash,
            api_version,
            fee_bps,
            min_fee,
            max_fee,
            sweep_unlock_at,
        )
    }

    pub fn initialize_payments<'info>(
        ctx: Context<'_, '_, 'info, 'info, InitializePayments<'info>>,
        entries: Vec<PaymentEntryInput>,
    ) -> Result<()> {
        order::initialize_payments(ctx, entries)
    }

    pub fn sweep(ctx: Context<Sweep>) -> Result<()> {
        order::sweep(ctx)
    }

    pub fn merchant_refund<'info>(
        ctx: Context<'_, '_, 'info, 'info, Refund<'info>>,
        entries: Vec<PaymentEntryInput>,
    ) -> Result<()> {
        order::merchant_refund(ctx, entries)
    }

    pub fn meta_refund<'info>(
        ctx: Context<'_, '_, 'info, 'info, Refund<'info>>,
        entries: Vec<PaymentEntryInput>,
    ) -> Result<()> {
        order::meta_refund(ctx, entries)
    }

    pub fn extend_sweep_unlock(
        ctx: Context<ExtendSweepUnlock>,
        updated_sweep_unlock_at: u64,
        reason_code: u32,
        case_id: [u8; 32],
    ) -> Result<()> {
        order::extend_sweep_unlock(ctx, updated_sweep_unlock_at, reason_code, case_id)
    }

    pub fn close_order(ctx: Context<CloseOrder>) -> Result<()> {
        order::close_order(ctx)
    }

    pub fn set_order_paused(
        ctx: Context<SetOrderPaused>,
        merchant: Pubkey,
        order_business_id_hash: [u8; 32],
        mint: Pubkey,
        api_version: u16,
        paused: bool,
        sequence: u32,
    ) -> Result<()> {
        order::set_order_paused(
            ctx,
            merchant,
            order_business_id_hash,
            mint,
            api_version,
            paused,
            sequence,
        )
    }

    pub fn close_accounts(
        ctx: Context<CloseAccounts>,
        payer_keys_to_close: Vec<Pubkey>,
    ) -> Result<()> {
        order::close_accounts(ctx, payer_keys_to_close)
    }

    pub fn recover_nested_payment(ctx: Context<RecoverNestedPayment>) -> Result<()> {
        order::recover_nested_payment(ctx)
    }

    pub fn set_withdrawal_whitelist(
        ctx: Context<SetWithdrawalWhitelist>,
        _recipient: Pubkey,
        enabled: bool,
    ) -> Result<()> {
        treasury::set_withdrawal_whitelist(ctx, enabled)
    }

    pub fn withdraw_fee(
        ctx: Context<WithdrawFee>,
        _mint: Pubkey,
        _to_owner: Pubkey,
        amount: u64,
    ) -> Result<()> {
        treasury::withdraw_fee(ctx, amount)
    }

    pub fn batch_withdraw_fee<'info>(
        ctx: Context<'_, '_, 'info, 'info, BatchWithdrawFee<'info>>,
        mints: Vec<Pubkey>,
        _to_owner: Pubkey,
        amounts: Vec<u64>,
    ) -> Result<()> {
        treasury::batch_withdraw_fee(ctx, mints, amounts)
    }

    pub fn set_withdrawal_signer(
        ctx: Context<SetWithdrawalSigner>,
        updated_signer: Pubkey,
    ) -> Result<()> {
        governance::set_withdrawal_signer(ctx, updated_signer)
    }

    pub fn set_one_of_two_requirement(
        ctx: Context<SetOneOfTwoRequirement>,
        required: bool,
    ) -> Result<()> {
        governance::set_one_of_two_requirement(ctx, required)
    }

    pub fn emergency_recover(
        ctx: Context<EmergencyRecover>,
        _mint: Pubkey,
        _to_owner: Pubkey,
        amount: u64,
        reason_code: u32,
    ) -> Result<()> {
        treasury::emergency_recover(ctx, amount, reason_code)
    }
}
