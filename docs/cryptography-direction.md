# Cryptography and post-quantum direction

Research checkpoint: December 5, 2026. This is a design direction; no encryption
or post-quantum implementation is added by this document.

## Meaning and scope

The intended software feature is **post-quantum cryptography (PQC)**: algorithms
intended to withstand attacks by future quantum computers while running on
ordinary CPUs. Quantum key distribution is a different technology requiring
specialized physical infrastructure; it is not a prerequisite for this OS.
A newer algorithm is not automatically appropriate for every security role.

NIST's finalized standards include:

| Standard | Function | Candidate sysVoid use |
| --- | --- | --- |
| [FIPS 203, ML-KEM](https://csrc.nist.gov/pubs/fips/203/final) | Establish a shared secret key | Evaluated future network key establishment, through a supported protocol |
| [FIPS 204, ML-DSA](https://csrc.nist.gov/pubs/fips/204/final) | Digital signatures | Evaluated update/manifest signing and verification |
| [FIPS 205, SLH-DSA](https://csrc.nist.gov/pubs/fips/205/final) | Hash-based digital signatures | Alternative signature candidate if its size/performance fits the use case |

ML-KEM does not directly encrypt disk sectors. ML-DSA and SLH-DSA are signatures,
not data-encryption algorithms. Review current standards and errata when
selecting an implementation: the FIPS 203 and 204 publication pages currently
list planning notes concerning corrections. Do not implement cryptographic
primitives from scratch as part of the original-kernel goal.

## Separate security roles

- **Passwords:** retain the existing Argon2id verification design, entropy
  requirements, throttling and secret zeroization. PQC does not replace password
  hashing or make weak passwords strong.
- **Stored data:** the current development ext4 volume is not encrypted. Select
  and qualify a mature data-encryption construction, integrity policy, key
  hierarchy, recovery and crash-safe format before offering encryption. Evaluate
  established 256-bit symmetric cryptography for the appropriate storage role;
  do not invent a 'quantum filesystem' or claim confidentiality today.
- **Updates:** specify manifest canonicalization, signature verification, trusted
  keys, key rotation/revocation, rollback protection, atomic install and recovery.
  Evaluate ML-DSA signatures and any required classical/PQ combination in that
  complete design, with explicit downgrade/failure behavior.
- **Networking:** evaluate maintained protocol/library implementations with PQ
  or hybrid key establishment once a qualified network stack exists. PQ crypto
  must not introduce background network traffic or mandatory cloud identity.
- **Boot:** UEFI Secure Boot and TPM/measured boot have their own trust chains.
  Adding a PQ update signature does not make the firmware, TPM or entire boot
  chain post-quantum. Validate those boundaries and claims separately.

## Implementation acceptance

Choose actively maintained, appropriately licensed implementations suitable for
the OS runtime, rather than treating a package name as evidence of security.
Require applicable known-answer tests and reviewed test vectors, malformed-input
and negative verification tests, side-channel/constant-time assessment, entropy
and key-lifecycle review, and measurements of CPU time, memory and artifact
sizes on reference hardware. FIPS algorithm use alone does not mean the OS or
its cryptographic module is FIPS validated.

Expose specific, verified protections to users, with tested recovery/export
behavior. Advertise no 'unbreakable', 'quantum-proof' or full-device encryption
claim before the corresponding implementation and review exist.
