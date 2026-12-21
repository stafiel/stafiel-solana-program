use std::collections::BTreeMap;

use anchor_lang::{
    prelude::*,
    solana_program::{
        program::{invoke, invoke_signed},
        program_pack::Pack,
    },
    system_program,
};
use spl_associated_token_account_client::{
    address::get_associated_token_address_with_program_id,
    instruction::create_associated_token_account_idempotent,
};
use spl_token::{
    instruction as token_instruction,
    state::{Account as SplTokenAccount, Mint as SplMint},
};

use crate::{
    constants::*,
    errors::CmsError,
    state::{FeeTreasuryState, OrderPaymentEntry, OrderState, PaymentEntryInput, PlatformConfig},
};

pub fn require_deployment(config: &PlatformConfig, signer: &Pubkey) -> Result<()> {
    require_keys_eq!(config.deployment, *signer, CmsError::Unauthorized);
    Ok(())
}

pub fn require_governor(config: &PlatformConfig, signer: &Pubkey) -> Result<()> {
    require_keys_eq!(config.governor, *signer, CmsError::Unauthorized);
    Ok(())
}

pub fn require_operator(config: &PlatformConfig, signer: &Pubkey) -> Result<()> {
    require_keys_eq!(config.operator, *signer, CmsError::Unauthorized);
    Ok(())
}

pub fn require_refunder(config: &PlatformConfig, signer: &Pubkey) -> Result<()> {
    require_keys_eq!(config.refunder, *signer, CmsError::Unauthorized);
    Ok(())
}

pub fn require_fee_withdrawer(config: &PlatformConfig, signer: &Pubkey) -> Result<()> {
    if !config.requires_one_of_two {
        require_keys_eq!(config.deployment, *signer, CmsError::Unauthorized);
        return Ok(());
    }
    require!(
        config.deployment == *signer || config.withdrawal_signer == *signer,
        CmsError::Unauthorized
    );
    Ok(())
}

pub fn require_non_zero_pubkey(value: &Pubkey) -> Result<()> {
    require!(*value != Pubkey::default(), CmsError::InvalidRoleAddress);
    Ok(())
}

pub fn require_operational(config: &PlatformConfig, order_state: &OrderState) -> Result<()> {
    require!(!config.paused, CmsError::ProgramPaused);
    require!(!order_state.closed, CmsError::OrderClosed);
    require!(!order_state.paused, CmsError::OrderPaused);
    Ok(())
}

pub fn require_seed_schema(config: &PlatformConfig) -> Result<()> {
    require!(
        config.seed_schema_version == PROGRAM_SEED_SCHEMA_VERSION,
        CmsError::InvalidSeedSchemaVersion
    );
    Ok(())
}

pub fn require_classic_programs(
    token_program: &Pubkey,
    associated_token_program: Option<&Pubkey>,
) -> Result<()> {
    require_keys_eq!(
        *token_program,
        CLASSIC_TOKEN_PROGRAM_ID,
        CmsError::UnsupportedTokenProgram
    );
    if let Some(ata_program) = associated_token_program {
        require_keys_eq!(
            *ata_program,
            ASSOCIATED_TOKEN_PROGRAM_ID,
            CmsError::UnsupportedTokenProgram
        );
    }
    Ok(())
}

pub fn require_supported_mint(mint: &Pubkey) -> Result<()> {
    let allowed = [allowed_usdc_mint(), allowed_usdt_mint()]
        .into_iter()
        .flatten()
        .any(|allowed| allowed == *mint);
    require!(allowed, CmsError::UnsupportedMint);
    Ok(())
}

pub fn expected_ata(owner: &Pubkey, mint: &Pubkey) -> Pubkey {
    get_associated_token_address_with_program_id(owner, mint, &CLASSIC_TOKEN_PROGRAM_ID)
}

pub fn require_token_ata(
    account: &SplTokenAccount,
    account_key: &Pubkey,
    owner: &Pubkey,
    mint: &Pubkey,
) -> Result<()> {
    require_keys_eq!(account.owner, *owner, CmsError::InvalidTokenAccount);
    require_keys_eq!(account.mint, *mint, CmsError::InvalidTokenAccount);
    let expected = expected_ata(owner, mint);
    require_keys_eq!(expected, *account_key, CmsError::ExpectedAta);
    Ok(())
}

pub fn read_token_account(info: &AccountInfo) -> Result<SplTokenAccount> {
    require_keys_eq!(
        *info.owner,
        CLASSIC_TOKEN_PROGRAM_ID,
        CmsError::InvalidTokenAccount
    );
    let data = info.try_borrow_data()?;
    SplTokenAccount::unpack(&data).map_err(Into::into)
}

pub fn read_mint_account(info: &AccountInfo) -> Result<SplMint> {
    require_keys_eq!(
        *info.owner,
        CLASSIC_TOKEN_PROGRAM_ID,
        CmsError::InvalidTokenAccount
    );
    let data = info.try_borrow_data()?;
    SplMint::unpack(&data).map_err(Into::into)
}

fn ensure_ata_core<'info>(
    payer: AccountInfo<'info>,
    ata: AccountInfo<'info>,
    owner: AccountInfo<'info>,
    mint: AccountInfo<'info>,
    system_program: AccountInfo<'info>,
    token_program: AccountInfo<'info>,
    associated_token_program: AccountInfo<'info>,
) -> Result<bool> {
    let owner_key = owner.key();
    let mint_key = mint.key();
    require_classic_programs(&token_program.key(), Some(&associated_token_program.key()))?;
    require_keys_eq!(
        expected_ata(&owner_key, &mint_key),
        ata.key(),
        CmsError::ExpectedAta
    );

    if ata.owner == &CLASSIC_TOKEN_PROGRAM_ID && !ata.data_is_empty() {
        let account = read_token_account(&ata)?;
        require_token_ata(&account, &ata.key(), &owner_key, &mint_key)?;
        return Ok(false);
    }

    let ix = create_associated_token_account_idempotent(
        &payer.key(),
        &owner_key,
        &mint_key,
        &token_program.key(),
    );
    invoke(
        &ix,
        &[
            payer,
            ata.clone(),
            owner,
            mint,
            system_program,
            token_program,
        ],
    )?;

    let account = read_token_account(&ata)?;
    require_token_ata(&account, &ata.key(), &owner_key, &mint_key)?;
    Ok(true)
}

pub fn ensure_fixed_ata<'info>(
    payer: AccountInfo<'info>,
    ata: AccountInfo<'info>,
    owner: AccountInfo<'info>,
    mint: AccountInfo<'info>,
    system_program: AccountInfo<'info>,
    token_program: AccountInfo<'info>,
    associated_token_program: AccountInfo<'info>,
) -> Result<bool> {
    ensure_ata_core(
        payer,
        ata,
        owner,
        mint,
        system_program,
        token_program,
        associated_token_program,
    )
}

pub fn ensure_remaining_ata<'info>(
    expected_owner: &Pubkey,
    payer: AccountInfo<'info>,
    owner: AccountInfo<'info>,
    ata: AccountInfo<'info>,
    mint: AccountInfo<'info>,
    system_program: AccountInfo<'info>,
    token_program: AccountInfo<'info>,
    associated_token_program: AccountInfo<'info>,
) -> Result<bool> {
    require_keys_eq!(owner.key(), *expected_owner, CmsError::InvalidTokenAccount);
    ensure_ata_core(
        payer,
        ata,
        owner,
        mint,
        system_program,
        token_program,
        associated_token_program,
    )
}

pub fn calculate_fee(
    initialization_net: u128,
    fee_bps: u16,
    min_fee: u64,
    max_fee: u64,
) -> Result<u128> {
    if initialization_net == 0 {
        return Ok(0);
    }

    let base = initialization_net
        .checked_mul(fee_bps as u128)
        .ok_or(CmsError::MathOverflow)?
        / 10_000u128;
    let mut fee = base.max(min_fee as u128);
    if max_fee > 0 {
        fee = fee.min(max_fee as u128);
    }
    Ok(fee.min(initialization_net))
}

pub fn initialization_net(order: &OrderState) -> u128 {
    order.total_initialized.saturating_sub(order.total_refunded)
}

pub fn tracked_remaining(order: &OrderState) -> u128 {
    initialization_net(order).saturating_sub(order.total_swept)
}

pub fn effective_balance(vault_amount: u64, order: &OrderState) -> u128 {
    tracked_remaining(order).min(vault_amount as u128)
}

pub fn refundable_balance(vault_amount: u64, order: &OrderState) -> u128 {
    effective_balance(vault_amount, order).saturating_sub(order.last_settled_effective_balance)
}

pub fn expiry_payments(vault_amount: u64, order: &OrderState) -> u128 {
    (vault_amount as u128).saturating_sub(tracked_remaining(order))
}

pub fn withdrawable_fee_balance(state: &FeeTreasuryState) -> u128 {
    state.total_collected.saturating_sub(state.total_withdrawn)
}

pub fn aggregate_entries(entries: &[PaymentEntryInput]) -> Result<Vec<(Pubkey, u64)>> {
    require!(!entries.is_empty(), CmsError::ArrayLengthMismatch);
    let mut map = BTreeMap::<Pubkey, u64>::new();
    for entry in entries {
        require!(entry.amount > 0, CmsError::AmountMustBePositive);
        let next = map
            .get(&entry.payer)
            .copied()
            .unwrap_or_default()
            .checked_add(entry.amount)
            .ok_or(CmsError::MathOverflow)?;
        map.insert(entry.payer, next);
    }
    require!(map.len() <= MAX_RECIPIENTS, CmsError::TooManyRecipients);
    Ok(map.into_iter().collect())
}

pub fn write_account<T: AccountSerialize>(value: &T, info: &AccountInfo) -> Result<()> {
    let mut data = info.try_borrow_mut_data()?;
    let mut dst: &mut [u8] = &mut data;
    value.try_serialize(&mut dst)
}

pub fn create_payment_entry<'info>(
    payer_signer: &Signer<'info>,
    target: &AccountInfo<'info>,
    system_program_info: &AccountInfo<'info>,
    program_id: &Pubkey,
    order_state_key: &Pubkey,
    payer_key: &Pubkey,
) -> Result<u8> {
    let (expected, bump) = Pubkey::find_program_address(
        &[
            ORDER_PAYMENT_SEED,
            order_state_key.as_ref(),
            payer_key.as_ref(),
        ],
        program_id,
    );
    require_keys_eq!(expected, target.key(), CmsError::InvalidPaymentEntry);
    require!(
        target.owner == &system_program::ID && target.data_is_empty() && !target.executable,
        CmsError::InvalidPaymentEntry
    );

    let lamports = Rent::get()?.minimum_balance(OrderPaymentEntry::SPACE);
    let bump_seed = [bump];
    let seeds: &[&[u8]] = &[
        ORDER_PAYMENT_SEED, order_state_key.as_ref(), payer_key.as_ref(), &bump_seed,
    ];
    let signer_seeds = &[seeds];
    if target.lamports() == 0 {
        system_program::create_account(
            CpiContext::new(system_program_info.clone(), system_program::CreateAccount {
                from: payer_signer.to_account_info(),
                to: target.clone(),
            }).with_signer(signer_seeds),
            lamports,
            OrderPaymentEntry::SPACE as u64,
            program_id,
        )?;
    } else {
        // System-owned prefunded PDAs cannot use CreateAccount; retain their existing SOL.
        let top_up = lamports.saturating_sub(target.lamports());
        if top_up > 0 {
            system_program::transfer(
                CpiContext::new(system_program_info.clone(), system_program::Transfer {
                    from: payer_signer.to_account_info(),
                    to: target.clone(),
                }),
                top_up,
            )?;
        }
        system_program::allocate(
            CpiContext::new(system_program_info.clone(), system_program::Allocate {
                account_to_allocate: target.clone(),
            }).with_signer(signer_seeds),
            OrderPaymentEntry::SPACE as u64,
        )?;
        system_program::assign(
            CpiContext::new(system_program_info.clone(), system_program::Assign {
                account_to_assign: target.clone(),
            }).with_signer(signer_seeds),
            program_id,
        )?;
    }
    Ok(bump)
}

pub fn expected_payment_entry_pda(
    program_id: &Pubkey,
    order_state_key: &Pubkey,
    payer_key: &Pubkey,
) -> Pubkey {
    Pubkey::find_program_address(
        &[
            ORDER_PAYMENT_SEED,
            order_state_key.as_ref(),
            payer_key.as_ref(),
        ],
        program_id,
    )
    .0
}

pub fn read_payment_entry(info: &AccountInfo) -> Result<OrderPaymentEntry> {
    let data = info.try_borrow_data()?;
    let mut slice: &[u8] = &data;
    OrderPaymentEntry::try_deserialize(&mut slice)
}

pub fn close_program_account(source: &AccountInfo, destination: &AccountInfo) -> Result<()> {
    let source_lamports = source.lamports();
    **destination.try_borrow_mut_lamports()? = destination
        .lamports()
        .checked_add(source_lamports)
        .ok_or(CmsError::MathOverflow)?;
    **source.try_borrow_mut_lamports()? = 0;
    source.assign(&system_program::ID);
    source.resize(0)?;
    Ok(())
}

pub fn transfer_tokens<'info>(
    from: AccountInfo<'info>,
    to: AccountInfo<'info>,
    authority: AccountInfo<'info>,
    token_program: AccountInfo<'info>,
    signer_seeds: &[&[u8]],
    amount: u64,
) -> Result<()> {
    let ix = token_instruction::transfer(
        &token_program.key(),
        &from.key(),
        &to.key(),
        &authority.key(),
        &[],
        amount,
    )?;
    invoke_signed(&ix, &[from, to, authority, token_program], &[signer_seeds]).map_err(Into::into)
}

pub fn close_token_account<'info>(
    account: AccountInfo<'info>,
    destination: AccountInfo<'info>,
    authority: AccountInfo<'info>,
    token_program: AccountInfo<'info>,
    signer_seeds: &[&[u8]],
) -> Result<()> {
    let ix = token_instruction::close_account(
        &token_program.key(),
        &account.key(),
        &destination.key(),
        &authority.key(),
        &[],
    )?;
    invoke_signed(
        &ix,
        &[account, destination, authority, token_program],
        &[signer_seeds],
    )
    .map_err(Into::into)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::OrderState;

    #[test]
    fn payment_entry_creation_rejects_invalid_accounts_before_cpi() {
        let program_id = crate::ID;
        let order = Pubkey::new_unique();
        let payer_key = Pubkey::new_unique();
        let expected = expected_payment_entry_pda(&program_id, &order, &payer_key);
        let system_id = system_program::ID;
        let signer_key = Pubkey::new_unique();
        for (key, owner, data_size, executable) in [
            (Pubkey::new_unique(), system_id, 0, false),
            (expected, Pubkey::new_unique(), 0, false),
            (expected, system_id, 1, false),
            (expected, system_id, 0, true),
            (expected, program_id, 0, false),
        ] {
            let mut signer_lamports = 10_000_000;
            let mut signer_data = [];
            let signer_info = AccountInfo::new(
                &signer_key, true, true, &mut signer_lamports, &mut signer_data,
                &system_id, false, 0,
            );
            let signer = Signer::try_from(&signer_info).unwrap();
            let mut lamports = 1;
            let mut data = vec![0; data_size];
            let info = AccountInfo::new(
                &key, false, true, &mut lamports, &mut data, &owner, executable, 0,
            );
            let error = create_payment_entry(
                &signer, &info, &signer_info, &program_id, &order, &payer_key,
            ).unwrap_err();
            assert_eq!(error, error!(CmsError::InvalidPaymentEntry));
            assert_eq!(info.lamports(), 1);
        }
    }

    #[test]
    fn fee_formula_respects_min_and_max() {
        assert_eq!(calculate_fee(100_000, 500, 100, 0).unwrap(), 5_000);
        assert_eq!(calculate_fee(100, 1, 100, 0).unwrap(), 100);
        assert_eq!(calculate_fee(1_000_000, 1_000, 0, 50_000).unwrap(), 50_000);
        assert_eq!(calculate_fee(50, 0, 100, 0).unwrap(), 50);
    }

    #[test]
    fn tracked_amounts_follow_spec() {
        let mut order = OrderState::default();
        order.total_initialized = 1_000;
        order.total_refunded = 200;
        order.total_swept = 300;
        order.last_settled_effective_balance = 100;
        assert_eq!(initialization_net(&order), 800);
        assert_eq!(tracked_remaining(&order), 500);
        assert_eq!(effective_balance(450, &order), 450);
        assert_eq!(refundable_balance(450, &order), 350);
        assert_eq!(expiry_payments(800, &order), 300);
    }

    #[test]
    fn operational_guard_distinguishes_order_pause_from_program_pause() {
        let config = PlatformConfig::default();
        let mut order = OrderState::default();

        assert!(require_operational(&config, &order).is_ok());

        order.paused = true;
        assert!(require_operational(&config, &order).is_err());

        order.paused = false;
        order.closed = true;
        assert!(require_operational(&config, &order).is_err());
    }
}
