# Stafiel Solana Program: Non-Custodial USDT and USDC Checkout on Solana for Online Merchants

Stafiel is a non-custodial stablecoin checkout and crypto payment gateway for
online merchants and ecommerce stores. Accept USDT and USDC payments across
Ethereum, BNB Smart Chain, Base, Polygon, Tron and Solana with hosted checkout and
payment APIs, follow every payment in real time, and receive settlement in a
wallet you control.

This repository publishes the source, program ID and supported token mints of
the Solana program behind Stafiel payments. Stafiel's checkout, APIs and
merchant dashboard run as managed services at [stafiel.com](https://stafiel.com).

[Get started](https://app.stafiel.com) · [Website](https://stafiel.com) · [Documentation](https://stafiel.com/documentation) · [Product demo](https://stafiel.com/demo/)

## Why Merchants Choose Stafiel

- **Non-custodial by design**: settlement goes to a wallet the merchant controls.
- **Fees as low as 0.9%**: keep more of every stablecoin payment.
- **Revenue priced in dollars**: Stafiel settles in USDT and USDC, so your confirmed revenue stays priced in dollars.
- **A unique payment address for every order**: each payment matches one order, so reconciliation stays simple.
- **Hosted checkout, widget or API**: add stablecoin payments to your website or online store with a hosted payment link or an embedded checkout widget, or build your own flow with payment APIs and webhooks.
- **Clear payment status**: track each order from checkout to confirmation and settlement in the merchant dashboard.

## Supported Networks and Tokens

| Network | Token standard | Tokens |
| --- | --- | --- |
| Solana | SPL token | USDT, USDC |
| Ethereum | ERC20 | USDT, USDC |
| BNB Smart Chain (BSC) | BEP20 | USDT, USDC |
| Base | ERC20 | USDC |
| Polygon | ERC20 | USDT, USDC |
| Tron | TRC20 | USDT |

Payments on EVM networks and Tron run on [Stafiel Solidity Contracts](https://github.com/stafiel/stafiel-solidity-contracts).

## FAQ

### How can my online store accept crypto payments?

Sign up at [app.stafiel.com](https://app.stafiel.com), set up your merchant
profile and settlement wallet, and create a checkout session for your first
order. Share its hosted payment link, and your customer pays in USDT or USDC.
You can do it all in the merchant dashboard without writing code.

### How does Stafiel checkout work for my customers?

The hosted checkout shows the exact amount, token, network and payment address.
Customers scan the QR code or copy the address, then confirm the payment in
their own wallet.

### Does Stafiel hold my funds?

Stafiel is non-custodial. You keep the keys to your own wallet, and settlement
goes straight to it.

### Can I accept USDC and USDT on Solana?

Yes. You can accept SPL USDC and USDT on Solana with the same Stafiel checkout and
merchant dashboard you use for Ethereum, BNB Smart Chain, Base, Polygon and Tron.

## Deployments

| Cluster | Program ID |
| --- | --- |
| Mainnet Beta | [8qUU4WB83gbwM1JhzZFU4nwgN1Qz2khutLfFsu9EGU5P](https://explorer.solana.com/address/8qUU4WB83gbwM1JhzZFU4nwgN1Qz2khutLfFsu9EGU5P) |

The program is upgradeable, and an upgrade authority is configured.

<details>
<summary>Program accounts and snapshot details</summary>

Fee treasury authority PDA: `8KXdWcy7ctzCg48wySRKP1Ezp3tTiDc4nXVByTbBjSvT`.

ProgramData: [BxrBC35enUDDTw6WvjyFPAwSgsGqf7ndQT7ux6gLYWPK](https://explorer.solana.com/address/BxrBC35enUDDTw6WvjyFPAwSgsGqf7ndQT7ux6gLYWPK).

ProgramData payload SHA-256 (finalized RPC context slot `454800087`):
`005a1a6e1122fd6b86960f6822e498d92f6019315ea3afb25d8f8856cb5ce589`.
The hash covers all 484,088 bytes from offset 45 to the end of the decoded
loader-v3 account data, including trailing padding. It identifies the complete
on-chain payload snapshot represented by this record.

</details>

### Supported Token Mints

| Cluster | USDC | USDT |
| --- | --- | --- |
| Mainnet Beta | [EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v](https://explorer.solana.com/address/EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v) | [Es9vMFrzaCERmJfrF4H2FYD4KCoNkY11McCe8BenwNYB](https://explorer.solana.com/address/Es9vMFrzaCERmJfrF4H2FYD4KCoNkY11McCe8BenwNYB) |

## Verification

Compare a build of the current published Solana source with the corresponding
deployed on-chain program. See the [Verification Procedure](verification/README.md)
for the source inputs, build, read-only account query and byte comparison steps.

## Security

See [SECURITY.md](SECURITY.md) to report a vulnerability.

## Devnet

See [Devnet deployments](testnet/README.md) for the Devnet program
and test token mints.

Licensed under [Apache-2.0](LICENSE).
