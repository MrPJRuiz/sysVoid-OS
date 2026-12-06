# Original registry core (hosted experiment)

The first registry component is intentionally independent of the running storage qualification. It is an allocation-free, bounded Rust implementation of a private per-user configuration hive, not Microsoft's registry format. It has no kernel or PE integration yet. No registry hive is persisted to disk.

One non-root UID owns each hive. The trusted caller supplies the task and UID; guest-supplied identities must never be accepted. HKCU (both conventional 32-bit and sign-extended pseudo-handle encodings) maps only to that user's hive. Software exists initially. Key and value names use a restricted ASCII case-insensitive subset represented by UTF-16 input; only a missing leaf may be created. Empty value names represent the default value. Supported rights are query, set and create-subkey; no ACLs, HKLM, enumeration or deletion yet.

The 16-key, 32-value, 16-handle implementation uses generation-tagged task-owned handles, four-byte REG_DWORD, bounded REG_BINARY and validated null-terminated REG_SZ (including UTF-16 surrogate validation). Each value is limited to 256 bytes. Size-only queries and ERROR_MORE_DATA-style responses leave undersized output buffers untouched. All fallible validation and capacity checks precede key/value mutation. Task cleanup invalidates handles, not stored values.

The hosted regression suite covers distinct user hives, shared settings for different tasks of the same user, restricted rights, stale/foreign handles, malformed strings, case-insensitive lookup, insufficient output buffers, invalid paths, capacity exhaustion and replacement at capacity.

Future integration: add a trusted account-bound kernel registry service, checked user buffers, original Advapi32 exports, persistent versioned snapshots or journaled records on ext4, and native PE tests. Registry API contracts and full Windows compatibility require separate qualification. Do not merge into main or claim that Windows installers work based on this experiment.
