use anchor_lang::prelude::*;

#[error_code]
pub enum CmsError {
    #[msg("Unauthorized caller")]
    Unauthorized,
    #[msg("Invalid seed schema version")]
    InvalidSeedSchemaVersion,
    #[msg("Program is paused")]
    ProgramPaused,
    #[msg("Order is closed")]
    OrderClosed,
    #[msg("Platform config already initialized")]
    PlatformConfigAlreadyInitialized,
    #[msg("Unsupported mint")]
    UnsupportedMint,
    #[msg("Unsupported token program")]
    UnsupportedTokenProgram,
    #[msg("Invalid token account")]
    InvalidTokenAccount,
    #[msg("Payments already initialized")]
    PaymentsAlreadyInitialized,
    #[msg("Payments not initialized")]
    PaymentsNotInitialized,
    #[msg("Too many recipients")]
    TooManyRecipients,
    #[msg("Amount must be positive")]
    AmountMustBePositive,
    #[msg("Array length mismatch")]
    ArrayLengthMismatch,
    #[msg("Duplicate mint")]
    DuplicateMint,
    #[msg("Duplicate payer")]
    DuplicatePayer,
    #[msg("Missing remaining accounts")]
    MissingRemainingAccounts,
    #[msg("Invalid payment entry PDA")]
    InvalidPaymentEntry,
    #[msg("Invalid whitelist PDA")]
    InvalidWhitelistEntry,
    #[msg("Invalid fee treasury vault")]
    InvalidFeeTreasuryVault,
    #[msg("Invalid fee treasury authority")]
    InvalidFeeTreasuryAuthority,
    #[msg("Invalid order vault authority")]
    InvalidOrderVaultAuthority,
    #[msg("Invalid sweep unlock time")]
    InvalidSweepUnlockAt,
    #[msg("Sweep is locked")]
    SweepLocked,
    #[msg("Sweep unlock exceeds max")]
    SweepUnlockExceedsMax,
    #[msg("No funds available to sweep")]
    NoFundsToSweep,
    #[msg("Refund exceeds refundable balance")]
    RefundExceedsRefundableBalance,
    #[msg("Refund exceeds payer allowance")]
    RefundExceedsPayerAllowance,
    #[msg("Merchant refund already executed")]
    MerchantRefundAlreadyExecuted,
    #[msg("Refund window closed")]
    RefundWindowClosed,
    #[msg("Withdrawal recipient is not whitelisted")]
    WithdrawalRecipientNotWhitelisted,
    #[msg("One-of-two signer missing")]
    MissingWithdrawalSigner,
    #[msg("Invalid role type")]
    InvalidRoleType,
    #[msg("Invalid role address")]
    InvalidRoleAddress,
    #[msg("Invalid merchant address")]
    InvalidMerchantAddress,
    #[msg("Fee withdrawal exceeds collected fees")]
    FeeWithdrawalExceedsCollected,
    #[msg("Vault not empty")]
    VaultNotEmpty,
    #[msg("Nested ATA not empty")]
    NestedAtaNotEmpty,
    #[msg("Nested ATA empty")]
    NestedAtaEmpty,
    #[msg("Math overflow")]
    MathOverflow,
    #[msg("Expected associated token account")]
    ExpectedAta,
    #[msg("Order state not fully closable")]
    OrderNotClosable,
    #[msg("Order is paused")]
    OrderPaused,
    #[msg("Pause sequence conflicts with the current order state")]
    PauseSequenceConflict,
    #[msg("Pause sequence is exhausted")]
    PauseSequenceExhausted,
}
