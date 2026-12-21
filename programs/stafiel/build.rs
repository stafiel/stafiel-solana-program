use serde::Deserialize;
use std::{env, fs, path::PathBuf};

#[derive(Deserialize)]
struct NetworkMints {
    usdc_mint: String,
    usdt_mint: String,
}

fn parse_pubkey(name: &str, value: &str) -> String {
    if value == "<REQUIRED_PUBKEY>" || value.is_empty() {
        return format!("pub const {name}: Option<[u8; 32]> = None;\n", name = name);
    }

    let bytes = bs58::decode(value)
        .into_vec()
        .unwrap_or_else(|_| panic!("invalid base58 pubkey for {name}"));
    assert_eq!(bytes.len(), 32, "invalid pubkey length for {name}");

    let mut array = [0u8; 32];
    array.copy_from_slice(&bytes);

    format!(
        "pub const {name}: Option<[u8; 32]> = Some({bytes:?});\n",
        name = name,
        bytes = array
    )
}

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let network_tag = "mainnet";
    let lock_path = manifest_dir
        .join("../../supported-mints/supported.json")
        .canonicalize()
        .expect("network mint lock file missing");

    println!("cargo:rerun-if-changed={}", lock_path.display());

    let content = fs::read_to_string(&lock_path).expect("read network mint lock file failed");
    let lock: NetworkMints = serde_json::from_str(&content).expect("invalid network mint lock json");

    let generated = format!(
        "pub const ACTIVE_NETWORK_TAG: &str = {:?};\n{}{}",
        network_tag,
        parse_pubkey("ALLOWED_USDC_MINT_BYTES", &lock.usdc_mint),
        parse_pubkey("ALLOWED_USDT_MINT_BYTES", &lock.usdt_mint)
    );

    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    fs::write(out_dir.join("network_mints.rs"), generated).expect("write generated network mints");
    fs::write(
        out_dir.join("program_id.rs"),
        format!(
            "anchor_lang::declare_id!(\"{}\");\n",
            "8qUU4WB83gbwM1JhzZFU4nwgN1Qz2khutLfFsu9EGU5P"
        ),
    )
    .expect("write generated program id");
}
