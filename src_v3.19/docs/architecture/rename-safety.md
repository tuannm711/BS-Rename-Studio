# Rename safety — invariants

- No overwrite, no direct UI/CLI filesystem mutations.
- Preview snapshot digest ties file fingerprint, rules, mapping, metadata, sort/filter and manual overrides together.
- Validate entire batch; planner must model dependency cycles and case-only renames with scoped temporary paths.
- Revalidate immediately before each operation; journal intent and result durably. Crash may occur between syscall and journal commit: inspect actual FS state.
- Across volumes: copy-to-temp, verify, safely finalize; delete original only under accepted policy.
- Undo/recovery must inspect file content/identity and never blindly reverse a step.
- M0 defines only contracts. Actual execution/approval services not implemented.

ADR-009 is required to make ApprovedOperationPlan unforgeable by user-facing call paths before M5.
