# Original Win32 launch environment

The opt-in PEB/TEB native probe now includes GetCommandLineW, GetEnvironmentVariableW and SetEnvironmentVariableW, following the public Microsoft Learn processenv.h documentation. A trusted launch descriptor supplies a NUL-terminated UTF-16 command line on its own read-only, non-executable user page. The scheduler returns the fixed mapped address only for explicitly configured tasks. The bounded environment is held in kernel-owned per-task state, not a guest-controlled PEB pointer. Each task receives independent initial fixture values SYSTEMROOT, TEMP and SYSVOID_SESSION. These are illustrative test paths, not actual account-derived variables or a promise that paths exist.

The environment supports eight variables, ASCII case-insensitive names of up to 64 characters (letters, digits, underscore), validated UTF-16 values up to 128 code units, empty values, size queries, required-length returns on short buffers, replacement and deletion. Short buffers are untouched; invalid guest pointers fail before mutation. Errors use the private Win32 last-error slot. A successful empty value explicitly clears last error. No variable inheritance, expansion, ANSI APIs, PEB process-parameters ABI, current directory, process creation or arbitrary application launch yet. Unconfigured tasks receive ERROR_NOT_SUPPORTED. No actual host environment access.

The original env.exe fixture verifies distinct command lines, private environment seed values, case folding, short buffer behavior, missing variables, replacement, invalid source handling and deletion. The kernel checks page protection, per-task final environment state, GS restoration and frame reclamation. Hosted tests verify limits, UTF-16 validation, isolation and checked user-buffer behavior. The existing PE regression gate now requires the launch-environment marker. Native qualification pending.

Public contracts:
- https://learn.microsoft.com/en-us/windows/win32/api/processenv/nf-processenv-getcommandlinew
- https://learn.microsoft.com/en-us/windows/win32/api/processenv/nf-processenv-getenvironmentvariablew
- https://learn.microsoft.com/en-us/windows/win32/api/processenv/nf-processenv-setenvironmentvariablew
