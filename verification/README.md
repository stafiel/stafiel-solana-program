# Verification Procedure

Compare the current published source with the program in [Deployments](../README.md#deployments).

## Before you start

Download or clone this repository, then enter `stafiel-solana-program`:

```sh
cd stafiel-solana-program
```

## 1. Check the build environment

Use the included manifests and `Cargo.lock`, with the versions in
[build-environment.json](build-environment.json).
The included build configuration targets the listed program.

Create a temporary output directory and read the SBF tools version:

```sh
set -e
VERIFY_DIR=$(mktemp -d)
SBF_TOOLS_VERSION=$(jq -er '.build.sbfPlatformTools.version' verification/build-environment.json)
```

Check the installed host tool versions:

```sh
test "$(anchor --version | cut -d ' ' -f 2)" = \
  "$(jq -r '.host.anchor' verification/build-environment.json)"
test "$(solana --version | cut -d ' ' -f 2)" = \
  "$(jq -r '.host.solana' verification/build-environment.json)"
test "$(rustc --version | cut -d ' ' -f 2)" = \
  "$(jq -r '.host.rust' verification/build-environment.json)"
test "$(cargo --version | cut -d ' ' -f 2)" = \
  "$(jq -r '.host.cargo' verification/build-environment.json)"
```

## 2. Build

Build and save the executable:

```sh
mkdir -p target/deploy
anchor build --no-idl -- --tools-version "$SBF_TOOLS_VERSION" -- --locked
cp target/deploy/stafiel.so "$VERIFY_DIR/local-program.so"
```

## 3. Read and extract ProgramData

You can replace the public endpoint below with your preferred Solana JSON-RPC URL
for the same cluster:

```sh
SOLANA_RPC_URL="https://api.mainnet-beta.solana.com"
PROGRAM_ID='8qUU4WB83gbwM1JhzZFU4nwgN1Qz2khutLfFsu9EGU5P'
PROGRAM_DATA_ADDRESS='BxrBC35enUDDTw6WvjyFPAwSgsGqf7ndQT7ux6gLYWPK'
```

Fetch the Program and ProgramData accounts at finalized commitment:

```sh
jq -n --arg p "$PROGRAM_ID" --arg d "$PROGRAM_DATA_ADDRESS" \
  '{jsonrpc:"2.0",id:1,method:"getMultipleAccounts",params:[[$p,$d],{encoding:"base64",commitment:"finalized"}]}' \
  > "$VERIFY_DIR/accounts-request.json"
curl --fail --silent --show-error "$SOLANA_RPC_URL" \
  -H 'Content-Type: application/json' \
  --data-binary @"$VERIFY_DIR/accounts-request.json" -o "$VERIFY_DIR/accounts.json"
```

Check the response and loader ownership:

```sh
jq -e '
  .error == null and (.result.context.slot | type == "number") and
  (.result.value | length == 2) and
  (.result.value[0].executable == true) and
  (.result.value[1].executable == false) and
  all(.result.value[];
    .owner == "BPFLoaderUpgradeab1e11111111111111111111111" and
    .data[1] == "base64")
' "$VERIFY_DIR/accounts.json"
```

Decode the two accounts:

```sh
python3 - "$VERIFY_DIR/accounts.json" "$VERIFY_DIR" <<'PY'
import base64, json, sys
from pathlib import Path
with open(sys.argv[1]) as response:
    accounts = json.load(response)['result']['value']
program = base64.b64decode(accounts[0]['data'][0], validate=True)
programdata = base64.b64decode(accounts[1]['data'][0], validate=True)
output = Path(sys.argv[2])
(output / 'program-account.bin').write_bytes(program)
(output / 'programdata-account.bin').write_bytes(programdata)
PY
```

Check the loader state and ProgramData pointer:

```sh
python3 - "$VERIFY_DIR/program-account.bin" "$VERIFY_DIR/programdata-account.bin" "$PROGRAM_DATA_ADDRESS" <<'PY'
import struct, sys
alphabet = '123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz'
def b58decode(value):
    number = 0
    for char in value:
        number = number * 58 + alphabet.index(char)
    raw = number.to_bytes((number.bit_length() + 7) // 8, 'big')
    return b'\0' * (len(value) - len(value.lstrip('1'))) + raw
p = open(sys.argv[1], 'rb').read()
d = open(sys.argv[2], 'rb').read()
if len(p) != 36 or struct.unpack_from('<I', p)[0] != 2:
    raise SystemExit('invalid loader-v3 Program state')
if len(d) <= 45 or struct.unpack_from('<I', d)[0] != 3 or d[12] not in (0, 1):
    raise SystemExit('invalid loader-v3 ProgramData state')
expected = b58decode(sys.argv[3])
if len(expected) != 32 or p[4:36] != expected:
    raise SystemExit('ProgramData association mismatch')
print('ProgramData association: match')
PY
```

Extract the payload:

```sh
dd if="$VERIFY_DIR/programdata-account.bin" of="$VERIFY_DIR/onchain-payload.bin" \
  bs=1 skip=45 2>/dev/null
```

## 4. Compare

Check the local executable length against the payload:

```sh
LOCAL_BYTES=$(wc -c < "$VERIFY_DIR/local-program.so" | tr -d '[:space:]')
CHAIN_BYTES=$(wc -c < "$VERIFY_DIR/onchain-payload.bin" | tr -d '[:space:]')
if [ "$LOCAL_BYTES" -le 0 ]; then
  echo 'Invalid local executable length' >&2
  exit 1
fi
if [ "$CHAIN_BYTES" -lt "$LOCAL_BYTES" ]; then
  echo 'Mismatch: on-chain payload is shorter than the local executable' >&2
  exit 1
fi
```

Extract the executable bytes and check for zero-only padding:

```sh
dd if="$VERIFY_DIR/onchain-payload.bin" of="$VERIFY_DIR/onchain-program.bin" \
  bs=1 count="$LOCAL_BYTES" 2>/dev/null
python3 - "$VERIFY_DIR/onchain-payload.bin" "$LOCAL_BYTES" <<'PY'
import sys
payload = open(sys.argv[1], 'rb').read()
n = int(sys.argv[2])
if n <= 0 or len(payload) < n:
    raise SystemExit('invalid executable length for payload comparison')
remainder = payload[n:]
if any(byte != 0 for byte in remainder):
    raise SystemExit('nonzero allocation remainder')
print(f'Trailing allocation bytes: {len(remainder)} (all zero)')
PY
```

Compare the executable bytes:

```sh
COMPARE_STATUS=0
cmp "$VERIFY_DIR/local-program.so" "$VERIFY_DIR/onchain-program.bin" || COMPARE_STATUS=$?
printf 'Comparison exit code: %s\n' "$COMPARE_STATUS"
if [ "$COMPARE_STATUS" -ne 0 ]; then
  exit "$COMPARE_STATUS"
fi
```

Read the comparison exit code: `0` = equal bytes, `1` = differing bytes, `2` = error.

- **Exact match:** the local executable and on-chain payload have equal lengths and identical bytes.
- **Allocation-padding match:** identical executable bytes and zero-only remaining payload.
- **Mismatch:** shorter payload, differing executable bytes or nonzero remaining payload.

Build, input and RPC errors leave the comparison incomplete.

Optional: hash the full payload, including padding, to compare with the snapshot hash in [Deployments](../README.md#deployments):

```sh
shasum -a 256 "$VERIFY_DIR/onchain-payload.bin"
```
