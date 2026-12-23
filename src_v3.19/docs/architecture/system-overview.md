# Architecture overview — M0

```text
Desktop / Cli ---> Application ---> Domain
                   ^       ^
                   |       |
   Rules, Metadata, Filesystem, Persistence, Mapping, Windows adapters
```

Composition root lives in Desktop/CLI. Application owns service contracts; Domain holds data-only immutable records. Adapters reference Application and Domain, not each other except metadata provider packages which also use Metadata registry assembly. Project references MUST remain acyclic. Execute uses approved plan and a single canonical evaluator used by preview; no implementation is present at M0.

Check source boundary rules using `python build/scripts/verify_dependencies.py`. This is a static check, not a substitute for Windows compilation.
