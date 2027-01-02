Vendored from official TDLib commit `ee3379b451a1abcbaec374481991b5edcb3e412f` (`td/generate/scheme/td_api.tl`).

- CMake version: 1.8.73
- Size: 1,313,612 bytes
- SHA-256: `f858a9cb9aa01240c7a317f93ce948c6c4bdfb6555c93ffb7c6fe75e708dc34b`
- Upstream: https://raw.githubusercontent.com/tdlib/td/ee3379b451a1abcbaec374481991b5edcb3e412f/td/generate/scheme/td_api.tl
- License: Boost Software License 1.0 (see TDLib `LICENSE_1_0.txt`)

Refresh with `bash scripts/vendor-td-schema.sh`. Do not mix this file with a different tdjson binary. A 1,000,001-byte copy is truncated and invalid (`vector<T>` parameters get stripped).
