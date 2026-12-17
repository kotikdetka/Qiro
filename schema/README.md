Vendored from official TDLib commit `d18edaa2992e9caf2968d44b5fb8bec52ebd1e66` (`td/generate/scheme/td_api.tl`).

- CMake version: 1.8.71
- Size: 1,277,558 bytes
- SHA-256: `8b85d802172c82bcfce5c15630de0cd757aacd03f1b1f2f7aaca28f79589b4bc`
- Upstream: https://raw.githubusercontent.com/tdlib/td/d18edaa2992e9caf2968d44b5fb8bec52ebd1e66/td/generate/scheme/td_api.tl
- License: Boost Software License 1.0 (see TDLib `LICENSE_1_0.txt`)

Refresh with `bash scripts/vendor-td-schema.sh`. Do not mix this file with a different tdjson binary. A 1,000,001-byte copy is truncated and invalid (`vector<T>` parameters get stripped).
