Test fixtures for the updater's signature check (`src/update.rs`).

`test-key.asc` is a throwaway Ed25519 OpenPGP key made only for these tests (its user ID says
"TEST KEY (not for releases)"); its secret half was deleted. It is not, and must never be treated
as, the FashionablyQuick release key. `SHA256SUMS.asc` is its detached signature of `SHA256SUMS`,
which lists the SHA-256 of `asset.bin`.
