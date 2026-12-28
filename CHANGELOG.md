# Changelog

## [1.0.2](https://github.com/calmcacil/rust-motd/compare/v1.0.1...v1.0.2) (2026-12-28)


### Build

* **deps:** bump actions/cache ([#23](https://github.com/calmcacil/rust-motd/issues/23)) ([62b636a](https://github.com/calmcacil/rust-motd/commit/62b636a1a2ddbba5c1e891b3dcd25cae0420c26d))
* **deps:** bump jiff ([#24](https://github.com/calmcacil/rust-motd/issues/24)) ([6ca4f0a](https://github.com/calmcacil/rust-motd/commit/6ca4f0a674d361a6915e5dc9d8a6207143913d45))
* **deps:** bump the weekly-dependencies group with 4 updates ([#26](https://github.com/calmcacil/rust-motd/issues/26)) ([2860b9d](https://github.com/calmcacil/rust-motd/commit/2860b9d60bd77cee31f7696f26044a2738a4d94e))

## [1.0.1](https://github.com/calmcacil/rust-motd/compare/v1.0.0...v1.0.1) (2026-12-12)


### Build

* **deps:** update nix, jiff, sha2 and pinned GitHub Actions ([#14](https://github.com/calmcacil/rust-motd/issues/14)) ([e14db2b](https://github.com/calmcacil/rust-motd/commit/e14db2bdcd4df15371e93f18ac8fcad3544ed725))

## 1.0.0 (2026-12-12)


### Features

* **config:** load, validate and safely edit Go-compatible settings ([5aad16d](https://github.com/calmcacil/rust-motd/commit/5aad16db8b0559c068510510a0bf9de27ae1d30a))
* dispatch motd commands and assemble terminal and JSON reports ([fc09c00](https://github.com/calmcacil/rust-motd/commit/fc09c007e4a86c497809c710b7c43739eade8272))
* **distribution:** package Linux releases and verify installer downloads ([0a5d9c6](https://github.com/calmcacil/rust-motd/commit/0a5d9c64af7bfe7b942ca5c3398b934cdc5b0ffd))
* **distribution:** stage, sign and verify Linux agent releases ([5064b25](https://github.com/calmcacil/rust-motd/commit/5064b25be67e68e10e1b3876753802bc8a30d0b9))
* **drives:** publish atomic health snapshots and ship daily units ([253a359](https://github.com/calmcacil/rust-motd/commit/253a3598b5b74a158c84a56ea5c5510a60d85290))
* **drives:** read and validate trusted Linux health snapshots ([a9669d5](https://github.com/calmcacil/rust-motd/commit/a9669d561b158b43bb9cc4997e6c11efc7212d8a))
* **drives:** verify inventory and classify bounded SMART probes ([3da8b5f](https://github.com/calmcacil/rust-motd/commit/3da8b5f2cde199124c511e821f01b62806429bcb))
* establish Linux build and typed motd contracts ([a00e8be](https://github.com/calmcacil/rust-motd/commit/a00e8be084ae41f32a0eaa421b3054e8d47954ad))
* integrate configuration, wizard and signed update components ([1b7e50b](https://github.com/calmcacil/rust-motd/commit/1b7e50bf79708c50f2ecf79b0cece615e316d3d9))
* integrate Linux collectors, local protocols, media and output ([90d9acf](https://github.com/calmcacil/rust-motd/commit/90d9acf0ee08c845dbe8974d895f2c5e7dfd17d5))
* link report sources with strict timestamps and current XML parsing ([4334a1a](https://github.com/calmcacil/rust-motd/commit/4334a1aa841e28f1f552d18a217a8be71e8d1471))
* **linux:** collect host facts with bounded trusted helpers ([2c89e17](https://github.com/calmcacil/rust-motd/commit/2c89e17d18acc9f48b7a17d856c3572dc70ce2c1))
* **media:** collect ordered results from five bounded service adapters ([6d8037b](https://github.com/calmcacil/rust-motd/commit/6d8037b90bdbd719b77b3597ab33a8ce7b725c28))
* **output:** render Linux terminal reports and JSON diagnostics ([14488e9](https://github.com/calmcacil/rust-motd/commit/14488e9252ae44c6e0d100c691324574aa2b1e4b))
* query user units over D-Bus and serve optional monthly vnStat totals ([b80f0d6](https://github.com/calmcacil/rust-motd/commit/b80f0d6a685427e9d931ae407ac5821a157bbb61))
* **release:** stage gated Linux publication and signed APT refresh ([420cc56](https://github.com/calmcacil/rust-motd/commit/420cc560fb1aaed166313ec501e188d3cd5ec047))
* render native FIGlet headers and read logins and agent traffic directly ([5ba13e7](https://github.com/calmcacil/rust-motd/commit/5ba13e79b60d5188ef7f78a25b99a56d4aedc49a))
* **status:** collect Quadlet workload state within a shared deadline ([706c3f1](https://github.com/calmcacil/rust-motd/commit/706c3f1ec95d82d063cafb0d0a8ec2e25c22a013))
* **status:** manage workload service installation and removal ([ad88aed](https://github.com/calmcacil/rust-motd/commit/ad88aedd13915a6a14335f28b04582665d44b9ff))
* **status:** serve bounded HTTP requests on an owned Unix socket ([70e4a94](https://github.com/calmcacil/rust-motd/commit/70e4a943c2fa08a571bbb6016b35d4bccd34d8b6))
* **status:** validate and summarize local container agent reports ([5c1e677](https://github.com/calmcacil/rust-motd/commit/5c1e677ed47f41bee214efd4b6042b9a0637e833))
* **update:** verify signed Rust releases before atomic replacement ([c3acd02](https://github.com/calmcacil/rust-motd/commit/c3acd02948424da6cc912e3c876680ba0eb28661))
* wire agent commands, configuration and collector shutdown ([3ee2080](https://github.com/calmcacil/rust-motd/commit/3ee2080be257bb0999afe66e3ed1adf2a8bbe77b))


### Fixes

* **ci:** bootstrap native musl builds before release signing is provisioned ([aa3fbc0](https://github.com/calmcacil/rust-motd/commit/aa3fbc0b32c4928c32aaa80ebeb53e9e15d2b4a0))
* match wizard and checker errors, MIME parameters and timestamp precision ([e009e44](https://github.com/calmcacil/rust-motd/commit/e009e44b9dda5fee4739c4b694058060d7ea4b81))
* pin socket and installer entries with path-only descriptors ([97a02a5](https://github.com/calmcacil/rust-motd/commit/97a02a5982b57aa2160956e3a28c91d9630a1bc7))
* preserve field names and match Go config diagnostics ([c08f9c3](https://github.com/calmcacil/rust-motd/commit/c08f9c37918d764eea29da99334129c10ed43a0a))
* reject incomplete package sets before indexing and clarify attribution ([c3aec34](https://github.com/calmcacil/rust-motd/commit/c3aec3447984a8dc795a66a91a85be373ba2f36e))
* **status:** align config checks and record upstream empty inventory conflict ([32f4051](https://github.com/calmcacil/rust-motd/commit/32f4051d33c89cc5a06cd94fa844b28dc4a6e70b))


### Performance

* **linux:** wake on helper output and process exit within the existing deadline ([2b2a336](https://github.com/calmcacil/rust-motd/commit/2b2a336c5fc1a787c5a1627449ffcab2a100c185))
* **status:** batch systemd and Podman lookups across independent workloads ([8f3bf2d](https://github.com/calmcacil/rust-motd/commit/8f3bf2d2ea0992e0557c303b2c8c5aa365aa39f5))


### Refactoring

* share the v1 workload, traffic and drive wire contracts ([0fc7d5f](https://github.com/calmcacil/rust-motd/commit/0fc7d5f94a2488b0781a01b66f7dd0dc7e1c9ae9))


### Build

* bring the CLI and two producers into one Cargo workspace ([12f96f9](https://github.com/calmcacil/rust-motd/commit/12f96f9c5bc17a792b7a7d752119e096e1796170))
* complete local release tasks and document installation and migration ([866da0b](https://github.com/calmcacil/rust-motd/commit/866da0b6f5583eefeae41c54eeafbf9ad98f6c61))
* cross-compile static Linux targets and lock audited dependencies ([1b4b89f](https://github.com/calmcacil/rust-motd/commit/1b4b89f227fc2a46ca36bcc68905ae7053f15740))
* integrate inert CI, signed release and APT staging tools ([4af0abb](https://github.com/calmcacil/rust-motd/commit/4af0abbc565b634d161e6a0e5b61bc23f621e1d3))
* integrate verified installation and Debian packaging ([677d22a](https://github.com/calmcacil/rust-motd/commit/677d22a49c752ce96be464d374548b8742e9b41b))
* package optional producers and authenticate the unified release and APT inventory ([e50daba](https://github.com/calmcacil/rust-motd/commit/e50dabaf1ef51c1a99671fc777335458f5c4e56a))
* pin Linux workspace and status protocol contracts ([015871d](https://github.com/calmcacil/rust-motd/commit/015871d689cd59a5854096452ffed1a1c85b24d9))
