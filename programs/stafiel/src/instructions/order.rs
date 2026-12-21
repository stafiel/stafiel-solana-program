use anchor_lang::prelude::*;
use anchor_lang::solana_program::program::invoke_signed;

use crate::{
    constants::{
        FEE_TREASURY_AUTH_SEED, FEE_TREASURY_SEED, MAX_UNLOCK_PERIOD, ORDER_SEED,
        ORDER_VAULT_AUTH_SEED, PLATFORM_CONFIG_SEED,
    },
    errors::CmsError,
    events::{
        OrderPauseChanged, OrderReceiverCreated, OrderRefunded, OrderSwept, PaymentsInitialized,
    },
    helpers::{
        aggregate_entries, calculate_fee, close_program_account, close_token_account,
        create_payment_entry, effective_balance, ensure_fixed_ata, ensure_remaining_ata,
        expected_ata, expected_payment_entry_pda, expiry_payments, initialization_net,
        read_mint_account, read_payment_entry, read_token_account, refundable_balance,
        require_classic_programs, require_deployment, require_operational, require_operator,
        require_refunder, require_seed_schema, require_supported_mint, require_token_ata,
        tracked_remaining, transfer_tokens, write_account,
    },
    state::{FeeTreasuryState, OrderPaymentEntry, OrderState, PaymentEntryInput, PlatformConfig},
};

#[derive(Accounts)]
#[instruction(merchant: Pubkey, order_business_id_hash: [u8; 32], mint: Pubkey, api_version: u16)]
pub struct CreateOrderReceiver<'info> {
    #[account(seeds = [PLATFORM_CONFIG_SEED], bump = platform_config.bump)]
    pub platform_config: Account<'info, PlatformConfig>,
    #[account(mut)]
    pub deployment: Signer<'info>,
    #[account(
        init,
        payer = deployment,
        space = OrderState::SPACE,
        seeds = [ORDER_SEED, merchant.key().as_ref(), order_business_id_hash.as_ref(), mint.key().as_ref(), &api_version.to_be_bytes()],
        bump
    )]
    pub order_state: Account<'info, OrderState>,
    /// CHECK: PDA signer only.
    #[account(seeds = [ORDER_VAULT_AUTH_SEED, order_state.key().as_ref()], bump)]
    pub order_vault_authority: UncheckedAccount<'info>,
    /// CHECK: canonical ATA for order_vault_authority + mint.
    #[account(mut)]
    pub order_vault: UncheckedAccount<'info>,
    /// CHECK: merchant pubkey is validated against the instruction arg in `lib.rs`
    /// and is only used as a PDA seed plus ATA owner reference.
    pub merchant: UncheckedAccount<'info>,
    /// CHECK: validated as classic SPL mint in handler.
    pub mint: UncheckedAccount<'info>,
    pub system_program: Program<'info, System>,
    /// CHECK: validated in handler.
    pub token_program: UncheckedAccount<'info>,
    /// CHECK: validated in handler.
    pub associated_token_program: UncheckedAccount<'info>,
}

#[derive(Accounts)]
pub struct InitializePayments<'info> {
    #[account(seeds = [PLATFORM_CONFIG_SEED], bump = platform_config.bump)]
    pub platform_config: Account<'info, PlatformConfig>,
    #[account(mut)]
    pub deployment: Signer<'info>,
    #[account(mut)]
    pub order_state: Account<'info, OrderState>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct Sweep<'info> {
    #[account(seeds = [PLATFORM_CONFIG_SEED], bump = platform_config.bump)]
    pub platform_config: Account<'info, PlatformConfig>,
    #[account(mut)]
    pub operator: Signer<'info>,
    #[account(mut)]
    pub order_state: Account<'info, OrderState>,
    /// CHECK: PDA signer only.
    #[account(seeds = [ORDER_VAULT_AUTH_SEED, order_state.key().as_ref()], bump)]
    pub order_vault_authority: UncheckedAccount<'info>,
    /// CHECK: validated in handler as the canonical ATA for order_vault_authority + mint.
    #[account(mut)]
    pub order_vault: UncheckedAccount<'info>,
    /// CHECK: PDA signer only.
    #[account(seeds = [FEE_TREASURY_AUTH_SEED], bump)]
    pub fee_treasury_authority: UncheckedAccount<'info>,
    #[account(
        init_if_needed,
        payer = operator,
        space = FeeTreasuryState::SPACE,
        seeds = [FEE_TREASURY_SEED, mint.key().as_ref()],
        bump
    )]
    pub fee_treasury_state: Account<'info, FeeTreasuryState>,
    /// CHECK: canonical ATA for fee_treasury_authority + mint.
    #[account(mut)]
    pub fee_treasury_vault: UncheckedAccount<'info>,
    /// CHECK: owner of merchant ATA, validated in handler.
    pub merchant: UncheckedAccount<'info>,
    /// CHECK: validated in handler as ATA(merchant, mint).
    #[account(mut)]
    pub merchant_token_account: UncheckedAccount<'info>,
    /// CHECK: validated as classic SPL mint in handler.
    pub mint: UncheckedAccount<'info>,
    /// CHECK: validated in handler.
    pub token_program: UncheckedAccount<'info>,
    /// CHECK: validated in handler.
    pub associated_token_program: UncheckedAccount<'info>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct Refund<'info> {
    #[account(seeds = [PLATFORM_CONFIG_SEED], bump = platform_config.bump)]
    pub platform_config: Account<'info, PlatformConfig>,
    #[account(mut)]
    pub authority: Signer<'info>,
    #[account(mut)]
    pub order_state: Account<'info, OrderState>,
    /// CHECK: PDA signer only.
    #[account(seeds = [ORDER_VAULT_AUTH_SEED, order_state.key().as_ref()], bump)]
    pub order_vault_authority: UncheckedAccount<'info>,
    /// CHECK: validated in handler as the canonical ATA for order_vault_authority + order_state.mint.
    #[account(mut)]
    pub order_vault: UncheckedAccount<'info>,
    /// CHECK: validated as classic SPL mint in handler.
    pub mint: UncheckedAccount<'info>,
    /// CHECK: validated in handler.
    pub token_program: UncheckedAccount<'info>,
    /// CHECK: validated in handler.
    pub associated_token_program: UncheckedAccount<'info>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct ExtendSweepUnlock<'info> {
    #[account(seeds = [PLATFORM_CONFIG_SEED], bump = platform_config.bump)]
    pub platform_config: Account<'info, PlatformConfig>,
    pub governor: Signer<'info>,
    #[account(mut)]
    pub order_state: Account<'info, OrderState>,
}

#[derive(Accounts)]
pub struct CloseOrder<'info> {
    #[account(seeds = [PLATFORM_CONFIG_SEED], bump = platform_config.bump)]
    pub platform_config: Account<'info, PlatformConfig>,
    pub governor: Signer<'info>,
    #[account(mut)]
    pub order_state: Account<'info, OrderState>,
}

#[derive(Accounts)]
#[instruction(
    merchant: Pubkey,
    order_business_id_hash: [u8; 32],
    mint: Pubkey,
    api_version: u16
)]
pub struct SetOrderPaused<'info> {
    #[account(seeds = [PLATFORM_CONFIG_SEED], bump = platform_config.bump)]
    pub platform_config: Account<'info, PlatformConfig>,
    pub governor: Signer<'info>,
    #[account(
        mut,
        seeds = [
            ORDER_SEED,
            merchant.as_ref(),
            order_business_id_hash.as_ref(),
            mint.as_ref(),
            &api_version.to_be_bytes()
        ],
        bump = order_state.bump,
        constraint = order_state.merchant == merchant @ CmsError::Unauthorized,
        constraint = order_state.order_business_id_hash == order_business_id_hash @ CmsError::Unauthorized,
        constraint = order_state.mint == mint @ CmsError::InvalidTokenAccount,
        constraint = order_state.api_version == api_version @ CmsError::InvalidSeedSchemaVersion
    )]
    pub order_state: Account<'info, OrderState>,
}

#[derive(Accounts)]
pub struct CloseAccounts<'info> {
    #[account(seeds = [PLATFORM_CONFIG_SEED], bump = platform_config.bump)]
    pub platform_config: Account<'info, PlatformConfig>,
    #[account(mut)]
    pub operator: Signer<'info>,
    #[account(mut)]
    pub order_state: Account<'info, OrderState>,
    /// CHECK: PDA signer only.
    #[account(seeds = [ORDER_VAULT_AUTH_SEED, order_state.key().as_ref()], bump)]
    pub order_vault_authority: UncheckedAccount<'info>,
    /// CHECK: validated in handler as the canonical ATA for order_vault_authority + order_state.mint.
    #[account(mut)]
    pub order_vault: UncheckedAccount<'info>,
    /// CHECK: validated in handler as ATA(order_vault, order_state.mint).
    pub possible_nested_vault_ata: UncheckedAccount<'info>,
    /// CHECK: validated as classic SPL mint in handler.
    pub mint: UncheckedAccount<'info>,
    /// CHECK: only used as the ATA owner for expiry payment collection when expiry > 0.
    pub expiry_payments_receiver: UncheckedAccount<'info>,
    /// CHECK: validated in handler as ATA(expiry_payments_receiver, mint).
    #[account(mut)]
    pub expiry_payments_receiver_token_account: UncheckedAccount<'info>,
    /// CHECK: destination for lamports.
    #[account(mut, constraint = rent_receiver.key() == platform_config.rent_receiver @ CmsError::Unauthorized)]
    pub rent_receiver: UncheckedAccount<'info>,
    /// CHECK: validated in handler.
    pub token_program: UncheckedAccount<'info>,
    /// CHECK: validated in handler.
    pub associated_token_program: UncheckedAccount<'info>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct RecoverNestedPayment<'info> {
    #[account(seeds = [PLATFORM_CONFIG_SEED], bump = platform_config.bump)]
    pub platform_config: Account<'info, PlatformConfig>,
    #[account(mut)]
    pub operator: Signer<'info>,
    pub order_state: Account<'info, OrderState>,
    /// CHECK: PDA signer only.
    #[account(mut, seeds = [ORDER_VAULT_AUTH_SEED, order_state.key().as_ref()], bump)]
    pub order_vault_authority: UncheckedAccount<'info>,
    /// CHECK: validated in handler as the canonical ATA for order_vault_authority + order_state.mint.
    #[account(mut)]
    pub order_vault: UncheckedAccount<'info>,
    /// CHECK: validated in handler as ATA(order_vault, order_state.mint).
    #[account(mut)]
    pub possible_nested_vault_ata: UncheckedAccount<'info>,
    /// CHECK: validated as classic SPL mint in handler.
    pub mint: UncheckedAccount<'info>,
    /// CHECK: validated in handler.
    pub token_program: UncheckedAccount<'info>,
    /// CHECK: validated in handler.
    pub associated_token_program: UncheckedAccount<'info>,
}

pub fn create_order_receiver(
    ctx: Context<CreateOrderReceiver>,
    order_business_id_hash: [u8; 32],
    api_version: u16,
    fee_bps: u16,
    min_fee: u64,
    max_fee: u64,
    sweep_unlock_at: u64,
) -> Result<()> {
    require_seed_schema(&ctx.accounts.platform_config)?;
    require_deployment(
        &ctx.accounts.platform_config,
        &ctx.accounts.deployment.key(),
    )?;
    require_supported_mint(&ctx.accounts.mint.key())?;
    require_classic_programs(
        &ctx.accounts.token_program.key(),
        Some(&ctx.accounts.associated_token_program.key()),
    )?;
    read_mint_account(&ctx.accounts.mint.to_account_info())?;
    ensure_fixed_ata(
        ctx.accounts.deployment.to_account_info(),
        ctx.accounts.order_vault.to_account_info(),
        ctx.accounts.order_vault_authority.to_account_info(),
        ctx.accounts.mint.to_account_info(),
        ctx.accounts.system_program.to_account_info(),
        ctx.accounts.token_program.to_account_info(),
        ctx.accounts.associated_token_program.to_account_info(),
    )?;
    require!(fee_bps <= 10_000, CmsError::MathOverflow);
    require!(max_fee == 0 || max_fee >= min_fee, CmsError::MathOverflow);

    let now = Clock::get()?.unix_timestamp as u64;
    require!(sweep_unlock_at > now, CmsError::InvalidSweepUnlockAt);
    let max_unlock = now
        .checked_add(MAX_UNLOCK_PERIOD)
        .ok_or(CmsError::MathOverflow)?;
    require!(
        sweep_unlock_at <= max_unlock,
        CmsError::SweepUnlockExceedsMax
    );

    let state = &mut ctx.accounts.order_state;
    state.merchant = ctx.accounts.merchant.key();
    state.mint = ctx.accounts.mint.key();
    state.order_business_id_hash = order_business_id_hash;
    state.api_version = api_version;
    state.fee_bps = fee_bps;
    state.min_fee = min_fee;
    state.max_fee = max_fee;
    state.sweep_unlock_at = sweep_unlock_at;
    state.sweep_unlock_max_at = max_unlock;
    state.payments_initialized = false;
    state.has_merchant_refunded = false;
    state.payment_entry_count = 0;
    state.payment_entries_closed = 0;
    state.total_initialized = 0;
    state.total_refunded = 0;
    state.total_swept = 0;
    state.fee_paid = 0;
    state.merchant_paid = 0;
    state.last_settled_effective_balance = 0;
    state.closed = false;
    state.bump = ctx.bumps.order_state;
    state.paused = false;
    state.pause_sequence = 0;

    emit!(OrderReceiverCreated {
        order_state: state.key(),
        merchant: state.merchant,
        mint: state.mint,
        order_business_id_hash,
        fee_bps,
        sweep_unlock_at,
        creator: ctx.accounts.deployment.key(),
        timestamp: Clock::get()?.unix_timestamp,
    });
    Ok(())
}

pub fn initialize_payments<'info>(
    ctx: Context<'_, '_, 'info, 'info, InitializePayments<'info>>,
    entries: Vec<PaymentEntryInput>,
) -> Result<()> {
    require_seed_schema(&ctx.accounts.platform_config)?;
    require_deployment(
        &ctx.accounts.platform_config,
        &ctx.accounts.deployment.key(),
    )?;
    let state = &mut ctx.accounts.order_state;
    require!(
        !state.payments_initialized,
        CmsError::PaymentsAlreadyInitialized
    );

    let aggregated = aggregate_entries(&entries)?;
    require!(
        ctx.remaining_accounts.len() == aggregated.len(),
        CmsError::MissingRemainingAccounts
    );

    let mut total_initialized: u128 = 0;
    for (idx, (payer, amount)) in aggregated.iter().enumerate() {
        total_initialized = total_initialized
            .checked_add(*amount as u128)
            .ok_or(CmsError::MathOverflow)?;
        let info = &ctx.remaining_accounts[idx];
        let expected_entry = expected_payment_entry_pda(ctx.program_id, &state.key(), payer);
        require_keys_eq!(expected_entry, info.key(), CmsError::InvalidPaymentEntry);
        require!(!info.executable, CmsError::InvalidPaymentEntry);
        let mut entry = if info.owner == ctx.program_id && !info.data_is_empty() {
            read_payment_entry(info)?
        } else {
            let bump = create_payment_entry(
                &ctx.accounts.deployment,
                info,
                &ctx.accounts.system_program.to_account_info(),
                ctx.program_id,
                &state.key(),
                payer,
            )?;
            OrderPaymentEntry {
                payer: *payer,
                initialized_amount: 0,
                refunded_amount: 0,
                bump,
            }
        };

        require_keys_eq!(entry.payer, *payer, CmsError::InvalidPaymentEntry);
        entry.initialized_amount = entry
            .initialized_amount
            .checked_add(*amount as u128)
            .ok_or(CmsError::MathOverflow)?;
        write_account(&entry, info)?;
    }

    state.payments_initialized = true;
    state.payment_entry_count = aggregated.len() as u16;
    state.total_initialized = total_initialized;

    emit!(PaymentsInitialized {
        order_state: state.key(),
        initializer: ctx.accounts.deployment.key(),
        payer_count: state.payment_entry_count,
        initialization_total: state.total_initialized,
        timestamp: Clock::get()?.unix_timestamp,
    });
    Ok(())
}

pub fn sweep(ctx: Context<Sweep>) -> Result<()> {
    require_seed_schema(&ctx.accounts.platform_config)?;
    require_operator(&ctx.accounts.platform_config, &ctx.accounts.operator.key())?;
    require_operational(&ctx.accounts.platform_config, &ctx.accounts.order_state)?;
    require_classic_programs(
        &ctx.accounts.token_program.key(),
        Some(&ctx.accounts.associated_token_program.key()),
    )?;
    require_keys_eq!(
        ctx.accounts.mint.key(),
        ctx.accounts.order_state.mint,
        CmsError::InvalidTokenAccount
    );
    require_keys_eq!(
        ctx.accounts.merchant.key(),
        ctx.accounts.order_state.merchant,
        CmsError::Unauthorized
    );
    read_mint_account(&ctx.accounts.mint.to_account_info())?;
    ensure_fixed_ata(
        ctx.accounts.operator.to_account_info(),
        ctx.accounts.fee_treasury_vault.to_account_info(),
        ctx.accounts.fee_treasury_authority.to_account_info(),
        ctx.accounts.mint.to_account_info(),
        ctx.accounts.system_program.to_account_info(),
        ctx.accounts.token_program.to_account_info(),
        ctx.accounts.associated_token_program.to_account_info(),
    )?;
    ensure_fixed_ata(
        ctx.accounts.operator.to_account_info(),
        ctx.accounts.merchant_token_account.to_account_info(),
        ctx.accounts.merchant.to_account_info(),
        ctx.accounts.mint.to_account_info(),
        ctx.accounts.system_program.to_account_info(),
        ctx.accounts.token_program.to_account_info(),
        ctx.accounts.associated_token_program.to_account_info(),
    )?;
    let order_vault = read_token_account(&ctx.accounts.order_vault.to_account_info())?;
    let merchant_token_account =
        read_token_account(&ctx.accounts.merchant_token_account.to_account_info())?;
    let fee_treasury_vault =
        read_token_account(&ctx.accounts.fee_treasury_vault.to_account_info())?;
    require_token_ata(
        &order_vault,
        &ctx.accounts.order_vault.key(),
        &ctx.accounts.order_vault_authority.key(),
        &ctx.accounts.order_state.mint,
    )?;
    require_token_ata(
        &merchant_token_account,
        &ctx.accounts.merchant_token_account.key(),
        &ctx.accounts.order_state.merchant,
        &ctx.accounts.mint.key(),
    )?;
    require_keys_eq!(
        order_vault.mint,
        ctx.accounts.order_state.mint,
        CmsError::InvalidTokenAccount
    );
    require_keys_eq!(
        ctx.accounts.fee_treasury_state.key(),
        Pubkey::find_program_address(
            &[FEE_TREASURY_SEED, ctx.accounts.mint.key().as_ref()],
            ctx.program_id
        )
        .0,
        CmsError::InvalidFeeTreasuryVault
    );
    require_token_ata(
        &fee_treasury_vault,
        &ctx.accounts.fee_treasury_vault.key(),
        &ctx.accounts.fee_treasury_authority.key(),
        &ctx.accounts.mint.key(),
    )?;

    let now = Clock::get()?.unix_timestamp as u64;
    require!(
        now >= ctx.accounts.order_state.sweep_unlock_at,
        CmsError::SweepLocked
    );

    let state = &mut ctx.accounts.order_state;
    require!(state.payments_initialized, CmsError::PaymentsNotInitialized);

    let vault_amount = order_vault.amount;
    let init_net = initialization_net(state);
    let effective = effective_balance(vault_amount, state);
    require!(effective > 0, CmsError::NoFundsToSweep);

    let fee_target = calculate_fee(init_net, state.fee_bps, state.min_fee, state.max_fee)?;
    let merchant_target = init_net.saturating_sub(fee_target);
    let fee_due = fee_target.saturating_sub(state.fee_paid);
    let merchant_due = merchant_target.saturating_sub(state.merchant_paid);
    let sweep_amount = fee_due
        .checked_add(merchant_due)
        .ok_or(CmsError::MathOverflow)?;
    require!(
        sweep_amount > 0 && sweep_amount <= effective,
        CmsError::NoFundsToSweep
    );

    if ctx.accounts.fee_treasury_state.mint == Pubkey::default() {
        ctx.accounts.fee_treasury_state.mint = ctx.accounts.mint.key();
        ctx.accounts.fee_treasury_state.bump = ctx.bumps.fee_treasury_state;
    } else {
        require_keys_eq!(
            ctx.accounts.fee_treasury_state.mint,
            ctx.accounts.mint.key(),
            CmsError::InvalidFeeTreasuryVault
        );
    }

    if fee_due > 0 {
        transfer_tokens(
            ctx.accounts.order_vault.to_account_info(),
            ctx.accounts.fee_treasury_vault.to_account_info(),
            ctx.accounts.order_vault_authority.to_account_info(),
            ctx.accounts.token_program.to_account_info(),
            &[
                ORDER_VAULT_AUTH_SEED,
                state.key().as_ref(),
                &[ctx.bumps.order_vault_authority],
            ],
            fee_due as u64,
        )?;
        state.fee_paid = state
            .fee_paid
            .checked_add(fee_due)
            .ok_or(CmsError::MathOverflow)?;
        ctx.accounts.fee_treasury_state.total_collected = ctx
            .accounts
            .fee_treasury_state
            .total_collected
            .checked_add(fee_due)
            .ok_or(CmsError::MathOverflow)?;
    }

    if merchant_due > 0 {
        transfer_tokens(
            ctx.accounts.order_vault.to_account_info(),
            ctx.accounts.merchant_token_account.to_account_info(),
            ctx.accounts.order_vault_authority.to_account_info(),
            ctx.accounts.token_program.to_account_info(),
            &[
                ORDER_VAULT_AUTH_SEED,
                state.key().as_ref(),
                &[ctx.bumps.order_vault_authority],
            ],
            merchant_due as u64,
        )?;
        state.merchant_paid = state
            .merchant_paid
            .checked_add(merchant_due)
            .ok_or(CmsError::MathOverflow)?;
    }

    state.total_swept = state
        .total_swept
        .checked_add(sweep_amount)
        .ok_or(CmsError::MathOverflow)?;
    let tracked_after = tracked_remaining(state);
    let vault_after = vault_amount.saturating_sub(sweep_amount as u64);
    state.last_settled_effective_balance = (vault_after as u128).min(tracked_after);

    emit!(OrderSwept {
        order_state: state.key(),
        mint: state.mint,
        merchant_amount: merchant_due as u64,
        fee_amount: fee_due as u64,
        total_swept: state.total_swept,
        operator: ctx.accounts.operator.key(),
        timestamp: Clock::get()?.unix_timestamp,
    });
    Ok(())
}

fn run_refund<'info>(
    ctx: Context<'_, '_, 'info, 'info, Refund<'info>>,
    entries: Vec<PaymentEntryInput>,
    is_merchant: bool,
) -> Result<()> {
    require_seed_schema(&ctx.accounts.platform_config)?;
    require_classic_programs(
        &ctx.accounts.token_program.key(),
        Some(&ctx.accounts.associated_token_program.key()),
    )?;
    require_keys_eq!(
        ctx.accounts.mint.key(),
        ctx.accounts.order_state.mint,
        CmsError::InvalidTokenAccount
    );
    read_mint_account(&ctx.accounts.mint.to_account_info())?;
    let order_vault = read_token_account(&ctx.accounts.order_vault.to_account_info())?;
    require_token_ata(
        &order_vault,
        &ctx.accounts.order_vault.key(),
        &ctx.accounts.order_vault_authority.key(),
        &ctx.accounts.order_state.mint,
    )?;
    if is_merchant {
        require_keys_eq!(
            ctx.accounts.order_state.merchant,
            ctx.accounts.authority.key(),
            CmsError::Unauthorized
        );
        require_operational(&ctx.accounts.platform_config, &ctx.accounts.order_state)?;
        require!(
            !ctx.accounts.order_state.has_merchant_refunded,
            CmsError::MerchantRefundAlreadyExecuted
        );
        require!(
            ctx.accounts.order_state.total_swept == 0,
            CmsError::RefundWindowClosed
        );
        let now = Clock::get()?.unix_timestamp as u64;
        require!(
            now < ctx.accounts.order_state.sweep_unlock_at,
            CmsError::RefundWindowClosed
        );
    } else {
        require_refunder(&ctx.accounts.platform_config, &ctx.accounts.authority.key())?;
    }

    let aggregated = aggregate_entries(&entries)?;
    require!(
        ctx.remaining_accounts.len() == aggregated.len() * 3,
        CmsError::MissingRemainingAccounts
    );

    let vault_amount = order_vault.amount;
    let refund_limit = refundable_balance(vault_amount, &ctx.accounts.order_state);
    let mut refund_total: u128 = 0;

    for (idx, (payer, amount)) in aggregated.iter().enumerate() {
        let base = idx * 3;
        let entry_info = &ctx.remaining_accounts[base];
        let payer_info = &ctx.remaining_accounts[base + 1];
        let payer_token_info = &ctx.remaining_accounts[base + 2];
        let expected_entry =
            expected_payment_entry_pda(ctx.program_id, &ctx.accounts.order_state.key(), payer);
        require_keys_eq!(
            expected_entry,
            entry_info.key(),
            CmsError::InvalidPaymentEntry
        );
        let mut payment_entry = read_payment_entry(entry_info)?;
        require_keys_eq!(payment_entry.payer, *payer, CmsError::InvalidPaymentEntry);
        require!(
            payment_entry.refunded_amount + (*amount as u128) <= payment_entry.initialized_amount,
            CmsError::RefundExceedsPayerAllowance
        );
        ensure_remaining_ata(
            payer,
            ctx.accounts.authority.to_account_info(),
            payer_info.clone(),
            payer_token_info.clone(),
            ctx.accounts.mint.to_account_info(),
            ctx.accounts.system_program.to_account_info(),
            ctx.accounts.token_program.to_account_info(),
            ctx.accounts.associated_token_program.to_account_info(),
        )?;

        let payer_token_account = read_token_account(payer_token_info)?;
        require_token_ata(
            &payer_token_account,
            &payer_token_info.key(),
            payer,
            &ctx.accounts.order_state.mint,
        )?;

        refund_total = refund_total
            .checked_add(*amount as u128)
            .ok_or(CmsError::MathOverflow)?;
        payment_entry.refunded_amount = payment_entry
            .refunded_amount
            .checked_add(*amount as u128)
            .ok_or(CmsError::MathOverflow)?;
        write_account(&payment_entry, entry_info)?;

        transfer_tokens(
            ctx.accounts.order_vault.to_account_info(),
            payer_token_info.clone(),
            ctx.accounts.order_vault_authority.to_account_info(),
            ctx.accounts.token_program.to_account_info(),
            &[
                ORDER_VAULT_AUTH_SEED,
                ctx.accounts.order_state.key().as_ref(),
                &[ctx.bumps.order_vault_authority],
            ],
            *amount,
        )?;
    }

    require!(
        refund_total <= refund_limit,
        CmsError::RefundExceedsRefundableBalance
    );
    let state = &mut ctx.accounts.order_state;
    state.total_refunded = state
        .total_refunded
        .checked_add(refund_total)
        .ok_or(CmsError::MathOverflow)?;
    if is_merchant {
        state.has_merchant_refunded = true;
    }

    emit!(OrderRefunded {
        order_state: state.key(),
        mint: state.mint,
        refund_mode: if is_merchant { 0 } else { 1 },
        refund_total: refund_total as u64,
        refunder: ctx.accounts.authority.key(),
        timestamp: Clock::get()?.unix_timestamp,
    });
    Ok(())
}

pub fn merchant_refund<'info>(
    ctx: Context<'_, '_, 'info, 'info, Refund<'info>>,
    entries: Vec<PaymentEntryInput>,
) -> Result<()> {
    run_refund(ctx, entries, true)
}

pub fn meta_refund<'info>(
    ctx: Context<'_, '_, 'info, 'info, Refund<'info>>,
    entries: Vec<PaymentEntryInput>,
) -> Result<()> {
    run_refund(ctx, entries, false)
}

pub fn extend_sweep_unlock(
    ctx: Context<ExtendSweepUnlock>,
    updated_sweep_unlock_at: u64,
    _reason_code: u32,
    _case_id: [u8; 32],
) -> Result<()> {
    crate::helpers::require_governor(&ctx.accounts.platform_config, &ctx.accounts.governor.key())?;
    let state = &mut ctx.accounts.order_state;
    require!(
        updated_sweep_unlock_at > state.sweep_unlock_at,
        CmsError::InvalidSweepUnlockAt
    );
    require!(
        updated_sweep_unlock_at <= state.sweep_unlock_max_at,
        CmsError::SweepUnlockExceedsMax
    );
    state.sweep_unlock_at = updated_sweep_unlock_at;
    Ok(())
}

pub fn close_order(ctx: Context<CloseOrder>) -> Result<()> {
    crate::helpers::require_governor(&ctx.accounts.platform_config, &ctx.accounts.governor.key())?;
    ctx.accounts.order_state.closed = true;
    Ok(())
}

fn apply_order_pause_transition(
    state: &mut OrderState,
    target_paused: bool,
    sequence: u32,
) -> Result<bool> {
    require!(!state.closed, CmsError::OrderClosed);

    if sequence < state.pause_sequence {
        return Ok(false);
    }
    if sequence == state.pause_sequence {
        if state.paused == target_paused {
            return Ok(false);
        }
        if state.pause_sequence == u32::MAX {
            return err!(CmsError::PauseSequenceExhausted);
        }
        return err!(CmsError::PauseSequenceConflict);
    }
    require!(
        state.pause_sequence < u32::MAX,
        CmsError::PauseSequenceExhausted
    );

    state.paused = target_paused;
    state.pause_sequence = sequence;
    Ok(true)
}

pub fn set_order_paused(
    ctx: Context<SetOrderPaused>,
    _merchant: Pubkey,
    _order_business_id_hash: [u8; 32],
    _mint: Pubkey,
    _api_version: u16,
    paused: bool,
    sequence: u32,
) -> Result<()> {
    require_seed_schema(&ctx.accounts.platform_config)?;
    crate::helpers::require_governor(&ctx.accounts.platform_config, &ctx.accounts.governor.key())?;

    if apply_order_pause_transition(&mut ctx.accounts.order_state, paused, sequence)? {
        emit!(OrderPauseChanged {
            order_state: ctx.accounts.order_state.key(),
            paused,
            sequence,
            governor: ctx.accounts.governor.key(),
            timestamp: Clock::get()?.unix_timestamp,
        });
    }
    Ok(())
}

pub fn close_accounts(ctx: Context<CloseAccounts>, payer_keys_to_close: Vec<Pubkey>) -> Result<()> {
    require_seed_schema(&ctx.accounts.platform_config)?;
    require_operator(&ctx.accounts.platform_config, &ctx.accounts.operator.key())?;
    require_classic_programs(
        &ctx.accounts.token_program.key(),
        Some(&ctx.accounts.associated_token_program.key()),
    )?;
    let order_mint = ctx.accounts.order_state.mint;
    require_keys_eq!(
        ctx.accounts.mint.key(),
        order_mint,
        CmsError::InvalidTokenAccount
    );
    read_mint_account(&ctx.accounts.mint.to_account_info())?;
    let order_vault = read_token_account(&ctx.accounts.order_vault.to_account_info())?;
    require_token_ata(
        &order_vault,
        &ctx.accounts.order_vault.key(),
        &ctx.accounts.order_vault_authority.key(),
        &ctx.accounts.order_state.mint,
    )?;
    let expected_nested_vault_ata = expected_ata(&ctx.accounts.order_vault.key(), &order_mint);
    require_keys_eq!(
        ctx.accounts.possible_nested_vault_ata.key(),
        expected_nested_vault_ata,
        CmsError::ExpectedAta
    );
    let possible_nested_vault_ata = ctx.accounts.possible_nested_vault_ata.to_account_info();
    if !(possible_nested_vault_ata.owner == &system_program::ID
        && possible_nested_vault_ata.data_is_empty())
    {
        let nested_vault = read_token_account(&possible_nested_vault_ata)?;
        require_token_ata(
            &nested_vault,
            &ctx.accounts.possible_nested_vault_ata.key(),
            &ctx.accounts.order_vault.key(),
            &order_mint,
        )?;
        require!(nested_vault.amount == 0, CmsError::NestedAtaNotEmpty);
    }
    let state = &mut ctx.accounts.order_state;
    require!(
        payer_keys_to_close.len() == ctx.remaining_accounts.len(),
        CmsError::MissingRemainingAccounts
    );
    require!(tracked_remaining(state) == 0, CmsError::OrderNotClosable);
    let mut unique_payers = std::collections::BTreeSet::new();
    for payer in &payer_keys_to_close {
        require!(unique_payers.insert(*payer), CmsError::DuplicatePayer);
    }
    let unique_close_count =
        u16::try_from(unique_payers.len()).map_err(|_| CmsError::MathOverflow)?;

    let expiry = expiry_payments(order_vault.amount, state);
    if expiry > 0 {
        require_keys_eq!(
            ctx.accounts.expiry_payments_receiver.key(),
            ctx.accounts.platform_config.expiry_payments_receiver,
            CmsError::Unauthorized
        );
        ensure_fixed_ata(
            ctx.accounts.operator.to_account_info(),
            ctx.accounts
                .expiry_payments_receiver_token_account
                .to_account_info(),
            ctx.accounts.expiry_payments_receiver.to_account_info(),
            ctx.accounts.mint.to_account_info(),
            ctx.accounts.system_program.to_account_info(),
            ctx.accounts.token_program.to_account_info(),
            ctx.accounts.associated_token_program.to_account_info(),
        )?;
        let expiry_receiver_token = read_token_account(
            &ctx.accounts
                .expiry_payments_receiver_token_account
                .to_account_info(),
        )?;
        require_token_ata(
            &expiry_receiver_token,
            &ctx.accounts.expiry_payments_receiver_token_account.key(),
            &ctx.accounts.platform_config.expiry_payments_receiver,
            &order_mint,
        )?;
        transfer_tokens(
            ctx.accounts.order_vault.to_account_info(),
            ctx.accounts
                .expiry_payments_receiver_token_account
                .to_account_info(),
            ctx.accounts.order_vault_authority.to_account_info(),
            ctx.accounts.token_program.to_account_info(),
            &[
                ORDER_VAULT_AUTH_SEED,
                state.key().as_ref(),
                &[ctx.bumps.order_vault_authority],
            ],
            expiry as u64,
        )?;
    }

    let vault_after_expiry =
        read_token_account(&ctx.accounts.order_vault.to_account_info())?.amount;
    require!(vault_after_expiry == 0, CmsError::VaultNotEmpty);

    let final_close = state
        .payment_entries_closed
        .checked_add(unique_close_count)
        .ok_or(CmsError::MathOverflow)?
        == state.payment_entry_count;

    if final_close {
        close_token_account(
            ctx.accounts.order_vault.to_account_info(),
            ctx.accounts.rent_receiver.to_account_info(),
            ctx.accounts.order_vault_authority.to_account_info(),
            ctx.accounts.token_program.to_account_info(),
            &[
                ORDER_VAULT_AUTH_SEED,
                state.key().as_ref(),
                &[ctx.bumps.order_vault_authority],
            ],
        )?;
    }

    for (payer, info) in payer_keys_to_close
        .iter()
        .zip(ctx.remaining_accounts.iter())
    {
        let expected = expected_payment_entry_pda(ctx.program_id, &state.key(), payer);
        require_keys_eq!(expected, info.key(), CmsError::InvalidPaymentEntry);
        require!(
            info.owner == ctx.program_id && !info.data_is_empty(),
            CmsError::InvalidPaymentEntry
        );
        close_program_account(info, &ctx.accounts.rent_receiver.to_account_info())?;
        state.payment_entries_closed = state
            .payment_entries_closed
            .checked_add(1)
            .ok_or(CmsError::MathOverflow)?;
    }

    if final_close {
        close_program_account(
            &ctx.accounts.order_state.to_account_info(),
            &ctx.accounts.rent_receiver.to_account_info(),
        )?;
    }

    Ok(())
}

pub fn recover_nested_payment(ctx: Context<RecoverNestedPayment>) -> Result<()> {
    require_seed_schema(&ctx.accounts.platform_config)?;
    require_operator(&ctx.accounts.platform_config, &ctx.accounts.operator.key())?;
    require_classic_programs(
        &ctx.accounts.token_program.key(),
        Some(&ctx.accounts.associated_token_program.key()),
    )?;
    let order_mint = ctx.accounts.order_state.mint;
    require_keys_eq!(
        ctx.accounts.mint.key(),
        order_mint,
        CmsError::InvalidTokenAccount
    );
    read_mint_account(&ctx.accounts.mint.to_account_info())?;

    let order_vault = read_token_account(&ctx.accounts.order_vault.to_account_info())?;
    require_token_ata(
        &order_vault,
        &ctx.accounts.order_vault.key(),
        &ctx.accounts.order_vault_authority.key(),
        &order_mint,
    )?;

    let expected_nested_vault_ata = expected_ata(&ctx.accounts.order_vault.key(), &order_mint);
    require_keys_eq!(
        ctx.accounts.possible_nested_vault_ata.key(),
        expected_nested_vault_ata,
        CmsError::ExpectedAta
    );

    let nested_vault =
        read_token_account(&ctx.accounts.possible_nested_vault_ata.to_account_info())?;
    require_token_ata(
        &nested_vault,
        &ctx.accounts.possible_nested_vault_ata.key(),
        &ctx.accounts.order_vault.key(),
        &order_mint,
    )?;
    require!(nested_vault.amount > 0, CmsError::NestedAtaEmpty);

    let recover_ix = spl_associated_token_account_client::instruction::recover_nested(
        &ctx.accounts.order_vault_authority.key(),
        &order_mint,
        &order_mint,
        &ctx.accounts.token_program.key(),
    );
    let order_state_key = ctx.accounts.order_state.key();
    let signer_seeds = &[
        ORDER_VAULT_AUTH_SEED,
        order_state_key.as_ref(),
        &[ctx.bumps.order_vault_authority],
    ];
    invoke_signed(
        &recover_ix,
        &[
            ctx.accounts.possible_nested_vault_ata.to_account_info(),
            ctx.accounts.mint.to_account_info(),
            ctx.accounts.order_vault.to_account_info(),
            ctx.accounts.order_vault.to_account_info(),
            ctx.accounts.mint.to_account_info(),
            ctx.accounts.order_vault_authority.to_account_info(),
            ctx.accounts.token_program.to_account_info(),
        ],
        &[signer_seeds],
    )
    .map_err(Into::into)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pause_sequence_is_monotonic_and_idempotent() {
        let mut state = OrderState::default();

        assert!(apply_order_pause_transition(&mut state, true, 1).unwrap());
        assert!(state.paused);
        assert_eq!(state.pause_sequence, 1);

        assert!(!apply_order_pause_transition(&mut state, true, 1).unwrap());
        assert!(!apply_order_pause_transition(&mut state, false, 0).unwrap());
        assert!(state.paused);
        assert_eq!(state.pause_sequence, 1);

        assert!(apply_order_pause_transition(&mut state, false, 3).unwrap());
        assert!(!state.paused);
        assert_eq!(state.pause_sequence, 3);
    }

    #[test]
    fn equal_sequence_with_different_target_is_rejected() {
        let mut state = OrderState {
            paused: true,
            pause_sequence: 7,
            ..OrderState::default()
        };

        assert!(apply_order_pause_transition(&mut state, false, 7).is_err());
        assert!(state.paused);
        assert_eq!(state.pause_sequence, 7);
    }

    #[test]
    fn closed_order_cannot_change_pause_state() {
        let mut state = OrderState {
            closed: true,
            ..OrderState::default()
        };

        assert!(apply_order_pause_transition(&mut state, true, 1).is_err());
        assert!(!state.paused);
        assert_eq!(state.pause_sequence, 0);
    }

    #[test]
    fn max_sequence_rejects_a_new_target_without_wrapping() {
        let mut state = OrderState {
            paused: true,
            pause_sequence: u32::MAX,
            ..OrderState::default()
        };

        assert!(apply_order_pause_transition(&mut state, false, u32::MAX).is_err());
        assert!(state.paused);
        assert_eq!(state.pause_sequence, u32::MAX);
    }
}
