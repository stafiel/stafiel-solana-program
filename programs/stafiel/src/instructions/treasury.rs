use anchor_lang::prelude::*;

use crate::{
    constants::{
        FEE_TREASURY_AUTH_SEED, FEE_TREASURY_SEED, PLATFORM_CONFIG_SEED, WITHDRAW_WHITELIST_SEED,
    },
    errors::CmsError,
    events::TreasuryWithdrawal,
    helpers::{
        ensure_fixed_ata, read_mint_account, read_token_account, require_classic_programs,
        require_fee_withdrawer, require_seed_schema, require_token_ata, transfer_tokens,
        withdrawable_fee_balance, write_account,
    },
    state::{FeeTreasuryState, PlatformConfig, WithdrawalWhitelistEntry},
};

#[derive(Accounts)]
pub struct SetWithdrawalWhitelist<'info> {
    #[account(seeds = [PLATFORM_CONFIG_SEED], bump = platform_config.bump)]
    pub platform_config: Account<'info, PlatformConfig>,
    #[account(mut)]
    pub deployment: Signer<'info>,
    #[account(
        init_if_needed,
        payer = deployment,
        space = WithdrawalWhitelistEntry::SPACE,
        seeds = [WITHDRAW_WHITELIST_SEED, recipient.key().as_ref()],
        bump
    )]
    pub withdrawal_whitelist_entry: Account<'info, WithdrawalWhitelistEntry>,
    /// CHECK: only used for PDA derivation.
    pub recipient: UncheckedAccount<'info>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct WithdrawFee<'info> {
    #[account(seeds = [PLATFORM_CONFIG_SEED], bump = platform_config.bump)]
    pub platform_config: Account<'info, PlatformConfig>,
    #[account(mut)]
    pub deployment: Signer<'info>,
    /// CHECK: PDA signer only.
    #[account(seeds = [FEE_TREASURY_AUTH_SEED], bump)]
    pub fee_treasury_authority: UncheckedAccount<'info>,
    #[account(mut, seeds = [FEE_TREASURY_SEED, mint.key().as_ref()], bump = fee_treasury_state.bump)]
    pub fee_treasury_state: Account<'info, FeeTreasuryState>,
    /// CHECK: validated in handler as ATA(fee_treasury_authority, mint).
    #[account(mut)]
    pub fee_treasury_vault: UncheckedAccount<'info>,
    /// CHECK: validated in handler as ATA(to_owner, mint).
    #[account(mut)]
    pub to_token_account: UncheckedAccount<'info>,
    #[account(
        seeds = [WITHDRAW_WHITELIST_SEED, to_owner.key().as_ref()],
        bump = withdrawal_whitelist_entry.bump,
        constraint = withdrawal_whitelist_entry.enabled @ CmsError::WithdrawalRecipientNotWhitelisted,
    )]
    pub withdrawal_whitelist_entry: Account<'info, WithdrawalWhitelistEntry>,
    /// CHECK: owner of target ATA.
    pub to_owner: UncheckedAccount<'info>,
    /// CHECK: validated as classic SPL mint in handler.
    pub mint: UncheckedAccount<'info>,
    /// CHECK: validated in handler.
    pub token_program: UncheckedAccount<'info>,
    /// CHECK: validated in handler.
    pub associated_token_program: UncheckedAccount<'info>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct BatchWithdrawFee<'info> {
    #[account(seeds = [PLATFORM_CONFIG_SEED], bump = platform_config.bump)]
    pub platform_config: Account<'info, PlatformConfig>,
    #[account(mut)]
    pub deployment: Signer<'info>,
    /// CHECK: PDA signer only.
    #[account(seeds = [FEE_TREASURY_AUTH_SEED], bump)]
    pub fee_treasury_authority: UncheckedAccount<'info>,
    #[account(
        seeds = [WITHDRAW_WHITELIST_SEED, to_owner.key().as_ref()],
        bump = withdrawal_whitelist_entry.bump,
        constraint = withdrawal_whitelist_entry.enabled @ CmsError::WithdrawalRecipientNotWhitelisted,
    )]
    pub withdrawal_whitelist_entry: Account<'info, WithdrawalWhitelistEntry>,
    /// CHECK: owner of target ATA.
    pub to_owner: UncheckedAccount<'info>,
    /// CHECK: validated in handler.
    pub token_program: UncheckedAccount<'info>,
    /// CHECK: validated in handler.
    pub associated_token_program: UncheckedAccount<'info>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct EmergencyRecover<'info> {
    #[account(seeds = [PLATFORM_CONFIG_SEED], bump = platform_config.bump)]
    pub platform_config: Account<'info, PlatformConfig>,
    #[account(mut)]
    pub deployment_or_withdrawal_signer: Signer<'info>,
    /// CHECK: PDA signer only.
    #[account(seeds = [FEE_TREASURY_AUTH_SEED], bump)]
    pub fee_treasury_authority: UncheckedAccount<'info>,
    #[account(mut, seeds = [FEE_TREASURY_SEED, mint.key().as_ref()], bump = fee_treasury_state.bump)]
    pub fee_treasury_state: Account<'info, FeeTreasuryState>,
    /// CHECK: validated in handler as ATA(fee_treasury_authority, mint).
    #[account(mut)]
    pub fee_treasury_vault: UncheckedAccount<'info>,
    /// CHECK: validated in handler as ATA(to_owner, mint).
    #[account(mut)]
    pub to_token_account: UncheckedAccount<'info>,
    #[account(
        seeds = [WITHDRAW_WHITELIST_SEED, to_owner.key().as_ref()],
        bump = withdrawal_whitelist_entry.bump,
        constraint = withdrawal_whitelist_entry.enabled @ CmsError::WithdrawalRecipientNotWhitelisted,
    )]
    pub withdrawal_whitelist_entry: Account<'info, WithdrawalWhitelistEntry>,
    /// CHECK: owner of target ATA.
    pub to_owner: UncheckedAccount<'info>,
    /// CHECK: validated as classic SPL mint in handler.
    pub mint: UncheckedAccount<'info>,
    /// CHECK: validated in handler.
    pub token_program: UncheckedAccount<'info>,
    /// CHECK: validated in handler.
    pub associated_token_program: UncheckedAccount<'info>,
    pub system_program: Program<'info, System>,
}

pub fn set_withdrawal_whitelist(ctx: Context<SetWithdrawalWhitelist>, enabled: bool) -> Result<()> {
    crate::helpers::require_deployment(
        &ctx.accounts.platform_config,
        &ctx.accounts.deployment.key(),
    )?;
    let entry = &mut ctx.accounts.withdrawal_whitelist_entry;
    entry.recipient = ctx.accounts.recipient.key();
    entry.enabled = enabled;
    entry.bump = ctx.bumps.withdrawal_whitelist_entry;
    Ok(())
}

pub fn withdraw_fee(ctx: Context<WithdrawFee>, amount: u64) -> Result<()> {
    require!(amount > 0, CmsError::AmountMustBePositive);
    require_seed_schema(&ctx.accounts.platform_config)?;
    require_fee_withdrawer(
        &ctx.accounts.platform_config,
        &ctx.accounts.deployment.key(),
    )?;
    require_classic_programs(
        &ctx.accounts.token_program.key(),
        Some(&ctx.accounts.associated_token_program.key()),
    )?;
    read_mint_account(&ctx.accounts.mint.to_account_info())?;
    ensure_fixed_ata(
        ctx.accounts.deployment.to_account_info(),
        ctx.accounts.to_token_account.to_account_info(),
        ctx.accounts.to_owner.to_account_info(),
        ctx.accounts.mint.to_account_info(),
        ctx.accounts.system_program.to_account_info(),
        ctx.accounts.token_program.to_account_info(),
        ctx.accounts.associated_token_program.to_account_info(),
    )?;
    let to_token_account = read_token_account(&ctx.accounts.to_token_account.to_account_info())?;
    let fee_treasury_vault =
        read_token_account(&ctx.accounts.fee_treasury_vault.to_account_info())?;
    require_token_ata(
        &to_token_account,
        &ctx.accounts.to_token_account.key(),
        &ctx.accounts.to_owner.key(),
        &ctx.accounts.mint.key(),
    )?;
    require_token_ata(
        &fee_treasury_vault,
        &ctx.accounts.fee_treasury_vault.key(),
        &ctx.accounts.fee_treasury_authority.key(),
        &ctx.accounts.mint.key(),
    )?;
    require!(
        (amount as u128) <= withdrawable_fee_balance(&ctx.accounts.fee_treasury_state),
        CmsError::FeeWithdrawalExceedsCollected
    );

    transfer_tokens(
        ctx.accounts.fee_treasury_vault.to_account_info(),
        ctx.accounts.to_token_account.to_account_info(),
        ctx.accounts.fee_treasury_authority.to_account_info(),
        ctx.accounts.token_program.to_account_info(),
        &[FEE_TREASURY_AUTH_SEED, &[ctx.bumps.fee_treasury_authority]],
        amount,
    )?;

    ctx.accounts.fee_treasury_state.total_withdrawn = ctx
        .accounts
        .fee_treasury_state
        .total_withdrawn
        .checked_add(amount as u128)
        .ok_or(CmsError::MathOverflow)?;

    emit!(TreasuryWithdrawal {
        mint: ctx.accounts.mint.key(),
        to: ctx.accounts.to_owner.key(),
        amount,
        withdrawer: ctx.accounts.deployment.key(),
        mode: 0,
        timestamp: Clock::get()?.unix_timestamp,
    });
    Ok(())
}

pub fn batch_withdraw_fee<'info>(
    ctx: Context<'_, '_, 'info, 'info, BatchWithdrawFee<'info>>,
    mints: Vec<Pubkey>,
    amounts: Vec<u64>,
) -> Result<()> {
    require_seed_schema(&ctx.accounts.platform_config)?;
    require_fee_withdrawer(
        &ctx.accounts.platform_config,
        &ctx.accounts.deployment.key(),
    )?;
    require_classic_programs(
        &ctx.accounts.token_program.key(),
        Some(&ctx.accounts.associated_token_program.key()),
    )?;
    require!(!mints.is_empty(), CmsError::ArrayLengthMismatch);
    require!(mints.len() == amounts.len(), CmsError::ArrayLengthMismatch);

    let mut seen = std::collections::BTreeSet::new();
    for mint in &mints {
        require!(seen.insert(*mint), CmsError::DuplicateMint);
    }

    require!(
        ctx.remaining_accounts.len() == mints.len() * 4,
        CmsError::MissingRemainingAccounts
    );

    for (idx, mint) in mints.iter().enumerate() {
        let amount = amounts[idx];
        require!(amount > 0, CmsError::AmountMustBePositive);
        let base = idx * 4;
        let fee_vault_info = &ctx.remaining_accounts[base + 1];
        let mint_info = &ctx.remaining_accounts[base + 2];
        let to_token_info = &ctx.remaining_accounts[base + 3];
        let expected_fee_state =
            Pubkey::find_program_address(&[FEE_TREASURY_SEED, mint.as_ref()], ctx.program_id).0;
        require_keys_eq!(
            ctx.remaining_accounts[base].key(),
            expected_fee_state,
            CmsError::InvalidFeeTreasuryVault
        );
        let fee_state: Account<FeeTreasuryState> =
            Account::try_from(&ctx.remaining_accounts[base])?;
        require_keys_eq!(mint_info.key(), *mint, CmsError::InvalidTokenAccount);
        read_mint_account(mint_info)?;
        ensure_fixed_ata(
            ctx.accounts.deployment.to_account_info(),
            to_token_info.clone(),
            ctx.accounts.to_owner.to_account_info(),
            mint_info.clone(),
            ctx.accounts.system_program.to_account_info(),
            ctx.accounts.token_program.to_account_info(),
            ctx.accounts.associated_token_program.to_account_info(),
        )?;
        let fee_vault = read_token_account(fee_vault_info)?;
        let to_token = read_token_account(to_token_info)?;

        require_keys_eq!(fee_state.mint, *mint, CmsError::InvalidFeeTreasuryVault);
        require_token_ata(
            &fee_vault,
            &fee_vault_info.key(),
            &ctx.accounts.fee_treasury_authority.key(),
            mint,
        )?;
        require_token_ata(
            &to_token,
            &to_token_info.key(),
            &ctx.accounts.to_owner.key(),
            mint,
        )?;
        require!(
            (fee_vault.amount as u64) >= amount,
            CmsError::NoFundsToSweep
        );
        require!(
            (amount as u128) <= withdrawable_fee_balance(&fee_state),
            CmsError::FeeWithdrawalExceedsCollected
        );
    }

    for (idx, mint) in mints.iter().enumerate() {
        let amount = amounts[idx];
        let base = idx * 4;
        let fee_state_info = &ctx.remaining_accounts[base];
        let mut fee_state: Account<FeeTreasuryState> = Account::try_from(fee_state_info)?;
        let fee_vault_info = &ctx.remaining_accounts[base + 1];
        let to_token_info = &ctx.remaining_accounts[base + 3];

        transfer_tokens(
            fee_vault_info.clone(),
            to_token_info.clone(),
            ctx.accounts.fee_treasury_authority.to_account_info(),
            ctx.accounts.token_program.to_account_info(),
            &[FEE_TREASURY_AUTH_SEED, &[ctx.bumps.fee_treasury_authority]],
            amount,
        )?;
        fee_state.total_withdrawn = fee_state
            .total_withdrawn
            .checked_add(amount as u128)
            .ok_or(CmsError::MathOverflow)?;
        write_account(&*fee_state, fee_state_info)?;

        emit!(TreasuryWithdrawal {
            mint: *mint,
            to: ctx.accounts.to_owner.key(),
            amount,
            withdrawer: ctx.accounts.deployment.key(),
            mode: 1,
            timestamp: Clock::get()?.unix_timestamp,
        });
    }
    Ok(())
}

pub fn emergency_recover(
    ctx: Context<EmergencyRecover>,
    amount: u64,
    _reason_code: u32,
) -> Result<()> {
    require!(amount > 0, CmsError::AmountMustBePositive);
    require_seed_schema(&ctx.accounts.platform_config)?;
    require_fee_withdrawer(
        &ctx.accounts.platform_config,
        &ctx.accounts.deployment_or_withdrawal_signer.key(),
    )?;
    require_classic_programs(
        &ctx.accounts.token_program.key(),
        Some(&ctx.accounts.associated_token_program.key()),
    )?;
    read_mint_account(&ctx.accounts.mint.to_account_info())?;
    ensure_fixed_ata(
        ctx.accounts
            .deployment_or_withdrawal_signer
            .to_account_info(),
        ctx.accounts.to_token_account.to_account_info(),
        ctx.accounts.to_owner.to_account_info(),
        ctx.accounts.mint.to_account_info(),
        ctx.accounts.system_program.to_account_info(),
        ctx.accounts.token_program.to_account_info(),
        ctx.accounts.associated_token_program.to_account_info(),
    )?;
    let to_token_account = read_token_account(&ctx.accounts.to_token_account.to_account_info())?;
    let fee_treasury_vault =
        read_token_account(&ctx.accounts.fee_treasury_vault.to_account_info())?;
    require_token_ata(
        &to_token_account,
        &ctx.accounts.to_token_account.key(),
        &ctx.accounts.to_owner.key(),
        &ctx.accounts.mint.key(),
    )?;
    require_token_ata(
        &fee_treasury_vault,
        &ctx.accounts.fee_treasury_vault.key(),
        &ctx.accounts.fee_treasury_authority.key(),
        &ctx.accounts.mint.key(),
    )?;
    require!(
        fee_treasury_vault.amount >= amount,
        CmsError::NoFundsToSweep
    );
    let amount_u128 = amount as u128;
    let withdrawable_balance = withdrawable_fee_balance(&ctx.accounts.fee_treasury_state);
    let excess_balance = (fee_treasury_vault.amount as u128).saturating_sub(withdrawable_balance);
    if amount_u128 > excess_balance {
        let fee_withdrawal_amount = amount_u128
            .checked_sub(excess_balance)
            .ok_or(CmsError::MathOverflow)?;
        require!(
            fee_withdrawal_amount <= withdrawable_balance,
            CmsError::FeeWithdrawalExceedsCollected
        );
        ctx.accounts.fee_treasury_state.total_withdrawn = ctx
            .accounts
            .fee_treasury_state
            .total_withdrawn
            .checked_add(fee_withdrawal_amount)
            .ok_or(CmsError::MathOverflow)?;
    }

    transfer_tokens(
        ctx.accounts.fee_treasury_vault.to_account_info(),
        ctx.accounts.to_token_account.to_account_info(),
        ctx.accounts.fee_treasury_authority.to_account_info(),
        ctx.accounts.token_program.to_account_info(),
        &[FEE_TREASURY_AUTH_SEED, &[ctx.bumps.fee_treasury_authority]],
        amount,
    )?;

    emit!(TreasuryWithdrawal {
        mint: ctx.accounts.mint.key(),
        to: ctx.accounts.to_owner.key(),
        amount,
        withdrawer: ctx.accounts.deployment_or_withdrawal_signer.key(),
        mode: 2,
        timestamp: Clock::get()?.unix_timestamp,
    });

    Ok(())
}
