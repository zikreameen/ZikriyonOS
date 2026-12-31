# no_std Rust warning remediation priorities

This list is deliberately conservative: warning fixes must preserve the static PID 1
ABI, direct Linux syscall behavior, and boot reliability.

## P0 — `static_mut_refs`

- Inventory each warning and identify the shared state and access lifetime.
- Replace references derived from `static mut` with a narrowly scoped owner
  (`UnsafeCell` plus an explicit single-thread/interrupt-safety contract, or atomics
  for scalar state).
- Keep raw-pointer access inside small audited unsafe functions.
- Do not blanket-allow the lint and do not create shared references to mutable statics.

## P1 — inline assembly

- Keep the `_start` entry sequence in `global_asm!` because it defines the ELF entry
  contract and stack alignment.
- For ordinary instructions, prefer `core::arch::asm!` with explicit inputs, outputs,
  clobbers, and options.
- Document register/stack invariants and test the static ELF entrypoint after changes.
- Never replace syscall assembly with libc wrappers.

## P1 — compiler memory builtins

Audit any unresolved or warning-producing references to
`memcpy`, `memmove`, `memset`, `memcmp`, and `bcmp` separately:

- First inspect the linker map and symbol origin to determine whether each symbol is
  actually required by the selected target/compiler.
- Avoid defining a Rust implementation that calls the same intrinsic, which can
  recurse back into itself.
- If a freestanding implementation is required, use target-reviewed raw-pointer loops,
  correct overlap semantics for `memmove`, and bytewise comparison semantics for
  `memcmp`/`bcmp`; keep implementations isolated from ordinary Rust slice helpers.
- Verify symbol names, calling convention, optimization behavior, and link map under
  the exact release target before enabling the change.

## CI acceptance

Capture compiler warnings as a build artifact, fail on newly introduced warnings only
after the baseline is reviewed, and keep these gates green: `no_std`, `no_main`,
static ELF, no INTERP/NEEDED entries, nonzero entrypoint, size cap, ISO checksum
verification, and BIOS/UEFI/GUI smoke tests.

No warning category should be silenced globally. Fixes are not considered complete
until the release build and boot smoke tests pass.
