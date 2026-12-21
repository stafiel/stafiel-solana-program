use anchor_lang::prelude::*;

use crate::{
    constants::PLATFORM_CONFIG_SEED,
    errors::CmsError,
    helpers::{require_deployment, require_governor, require_non_zero_pubkey},
    state::PlatformConfig,
};

#[derive(Accounts)]
pub struct BootstrapPlatformConfig<'info> {
    #[account(
        init,
        payer = deployment,
        space = PlatformConfig::SPACE,
        seeds = [PLATFORM_CONFIG_SEED],
        bump
    )]
    pub platform_config: Account<'info, PlatformConfig>,
    #[account(mut)]
    pub deployment: Signer<'info>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct UpdatePlatformRole<'info> {
    #[account(mut, seeds = [PLATFORM_CONFIG_SEED], bump = platform_config.bump)]
    pub platform_config: Account<'info, PlatformConfig>,
    pub governor: Signer<'info>,
}

#[derive(Accounts)]
pub struct ToggleProgramPause<'info> {
    #[account(mut, seeds = [PLATFORM_CONFIG_SEED], bump = platform_config.bump)]
    pub platform_config: Account<'info, PlatformConfig>,
    pub governor: Signer<'info>,
}

#[derive(Accounts)]
pub struct SetWithdrawalSigner<'info> {
    #[account(mut, seeds = [PLATFORM_CONFIG_SEED], bump = platform_config.bump)]
    pub platform_config: Account<'info, PlatformConfig>,
    pub deployment: Signer<'info>,
}

#[derive(Accounts)]
pub struct SetOneOfTwoRequirement<'info> {
    #[account(mut, seeds = [PLATFORM_CONFIG_SEED], bump = platform_config.bump)]
    pub platform_config: Account<'info, PlatformConfig>,
    pub deployment: Signer<'info>,
}

pub fn bootstrap_platform_config(
    ctx: Context<BootstrapPlatformConfig>,
    operator: Pubkey,
    governor: Pubkey,
    refunder: Pubkey,
    expiry_payments_receiver: Pubkey,
    seed_schema_version: u16,
) -> Result<()> {
    require!(
        seed_schema_version == crate::constants::PROGRAM_SEED_SCHEMA_VERSION,
        CmsError::InvalidSeedSchemaVersion
    );
    require_non_zero_pubkey(&operator)?;
    require_non_zero_pubkey(&governor)?;
    require_non_zero_pubkey(&refunder)?;
    require_non_zero_pubkey(&expiry_payments_receiver)?;

    let config = &mut ctx.accounts.platform_config;
    config.deployment = ctx.accounts.deployment.key();
    config.operator = operator;
    config.governor = governor;
    config.refunder = refunder;
    config.expiry_payments_receiver = expiry_payments_receiver;
    config.withdrawal_signer = ctx.accounts.deployment.key();
    config.paused = false;
    config.requires_one_of_two = false;
    config.rent_receiver = ctx.accounts.deployment.key();
    config.seed_schema_version = seed_schema_version;
    config.bump = ctx.bumps.platform_config;
    Ok(())
}

pub fn update_platform_role(
    ctx: Context<UpdatePlatformRole>,
    role_type: u8,
    new_pubkey: Pubkey,
) -> Result<()> {
    require_governor(&ctx.accounts.platform_config, &ctx.accounts.governor.key())?;
    require_non_zero_pubkey(&new_pubkey)?;
    let config = &mut ctx.accounts.platform_config;
    match role_type {
        0 => config.deployment = new_pubkey,
        1 => config.operator = new_pubkey,
        2 => config.governor = new_pubkey,
        3 => config.refunder = new_pubkey,
        4 => config.expiry_payments_receiver = new_pubkey,
        5 => config.rent_receiver = new_pubkey,
        _ => return err!(CmsError::InvalidRoleType),
    }
    Ok(())
}

pub fn pause_program(ctx: Context<ToggleProgramPause>) -> Result<()> {
    require_governor(&ctx.accounts.platform_config, &ctx.accounts.governor.key())?;
    ctx.accounts.platform_config.paused = true;
    Ok(())
}

pub fn resume_program(ctx: Context<ToggleProgramPause>) -> Result<()> {
    require_governor(&ctx.accounts.platform_config, &ctx.accounts.governor.key())?;
    ctx.accounts.platform_config.paused = false;
    Ok(())
}

pub fn set_withdrawal_signer(
    ctx: Context<SetWithdrawalSigner>,
    updated_signer: Pubkey,
) -> Result<()> {
    require_deployment(
        &ctx.accounts.platform_config,
        &ctx.accounts.deployment.key(),
    )?;
    require!(
        updated_signer != Pubkey::default(),
        CmsError::MissingWithdrawalSigner
    );
    ctx.accounts.platform_config.withdrawal_signer = updated_signer;
    Ok(())
}

pub fn set_one_of_two_requirement(
    ctx: Context<SetOneOfTwoRequirement>,
    required: bool,
) -> Result<()> {
    require_deployment(
        &ctx.accounts.platform_config,
        &ctx.accounts.deployment.key(),
    )?;
    if required {
        require!(
            ctx.accounts.platform_config.withdrawal_signer != Pubkey::default(),
            CmsError::MissingWithdrawalSigner
        );
    }
    ctx.accounts.platform_config.requires_one_of_two = required;
    Ok(())
}
