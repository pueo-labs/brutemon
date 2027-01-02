# Language and stack decision

Reviewed 2027-01-01. Rust and the pinned mGBA C bridge run the original-ROM workflow. The optional Slint desktop has Windows and Linux evidence. Toolkit acceptance, physical controller coverage and real macOS gameplay remain open. See the [development guide](development.md) for current evidence.

## Implementation direction

The Rust core serves the CLI, local agent server and desktop. Each emulator worker owns its native state through a narrow C boundary. A Lua bridge for [Gen1Recomp](gen1recomp.md) remains a proposal. Local model comparisons run separately from gameplay.

The product requirement is an installed, natively rendered application on Windows, macOS, and Linux, with no embedded browser or web frontend. Native UI and game-view verification are part of milestone 0.

The installed application runs without Python. Repository checks and gallery preparation use Python during development.

This direction prioritizes resource ownership, correctness, native integration, maintainability, and a deliberate dependency set. Language difficulty is not a quality measure. Rust is the stronger fit for the boundaries Brutémon needs to own, but does not inherently produce fewer dependencies than Go. See the [product design](../DESIGN.md) and [acceptance specification](specification.md).

## Dependency policy

Follow the [contribution policy](../CONTRIBUTING.md#no-new-dependencies). The graph is closed to new dependencies, including optional, build, test and target-specific additions. Review upgrades separately. Keep existing model runners outside the base install. The UI alternatives below are design history.

The [manifest](../Cargo.toml) declares serde, serde_json, sha2 and libloading for every build. Unix also uses libc. The desktop feature adds Slint, cpal and gilrs. Slint defaults are disabled. The selected features include winit, software rendering and accessibility. Check each target's resolved graph with `cargo tree -e features`. The [dependency baseline](development.md#dependency-baseline) records a dated Windows measurement. Package size and startup still require per-platform acceptance.

## Rust and Go against this project

| Concern | Rust | Go | Implication |
| --- | --- | --- | --- |
| Session resources | Compile-time ownership and explicit destruction | Explicit application resource management alongside garbage collection | Favor Rust for buffers, native handles, and controller/save ownership. |
| Native emulator integration | C ABI bindings with a small audited unsafe boundary | cgo with pointer-lifetime and toolchain rules | Both work; native integration makes Rust's strengths more relevant. |
| HTTP and concurrent supervision | Mature async and standard-thread approaches | Strong standard networking and goroutine support | Both are suitable; HTTP throughput does not decide the language. |
| Per-frame work | No tracing garbage collector in the Rust core | Concurrent GC with allocation, CPU, and latency tradeoffs | Rust gives more direct control; measure the complete application rather than assuming a speedup. |
| Cross-platform distribution | Native builds plus platform dependencies | Straightforward pure-Go builds; cgo adds native build requirements | Neither removes the emulator or graphics build work. |

Rust's ownership rules are compiler-checked. They help implement single-owner APIs and safe buffer lifetimes, but do not automatically prevent incorrect game logic, deadlocks, or damaged saves. Foreign code is outside those guarantees. [Ownership](https://doc.rust-lang.org/book/ch04-01-what-is-ownership.html), [native interfaces](https://doc.rust-lang.org/nomicon/ffi.html)

Go's collector does most work concurrently and is designed to limit pauses. It is not reasonable to conclude that Go cannot keep a game responsive. Its native interface nevertheless introduces pointer-pinning rules and C cross-compiler requirements. A mostly networked coordinator would make Go more attractive; a coordinator plus native game integration and binary save handling favors Rust here. This is a design judgment, not a benchmark result. [GC guide](https://go.dev/doc/gc-guide), [cgo](https://pkg.go.dev/cmd/cgo)

C++ is viable for a native desktop/game application and remains useful inside reused engines. For new Brutémon control and persistence code, prefer Rust's checked ownership over expanding the amount of memory management that requires manual review.

## Component boundaries

| Component | Implementation or proposal | Owns |
| --- | --- | --- |
| Shared core | Rust library | Game identities, rules, typed state, targets, controller ownership, and save validation |
| Session supervisor | Rust | Worker lifecycle, budgets, checkpoints, recovery, and local API clients |
| Emulator worker | Rust plus a narrow C interface to pinned mGBA | Native core lifetime, frames, audio, bounded input, and save extraction |
| Gen1Recomp adapter (planned) | Small Lua mod plus Rust client | Native observations and supported ordinary gameplay actions |
| Desktop interface | Rust with compiled Slint UI definitions, subject to rendering tests | Native live view, controls, objectives, event history, and settings |
| Optional local inference | Operator-run Ollama or NanoJev endpoint on loopback | Offline choice evaluation on recorded decisions |

These are logical ownership boundaries, not a requirement for a separate package or service per row. Keep the core independent of the UI framework and a specific decision provider. The same library should support a small command-line test runner and the desktop product. Avoid introducing a Go service alongside Rust without a concrete capability that warrants another runtime.

For mGBA, wrap only the C core operations the application needs. Hide native pointers behind opaque handles and document ownership, callback lifetimes, thread affinity, and error handling. Pin headers and library together; inspect generated bindings instead of treating them as proof of correctness. The mGBA core interface is evidence of an integration surface, not a ready-made verified Rust adapter. [Core header](https://github.com/mgba-emu/mgba/blob/master/include/mgba/core/core.h)

The proposed Gen1Recomp adapter would keep the Lua/LÖVE engine in its own process. Its game rules, RNG, inputs, save conversion and replay behavior need separate tests. See the [integration assessment](gen1recomp.md).

## Responsive execution

The [client](../src/client.rs) starts a child worker from the same executable. The [worker](../src/worker.rs) owns the emulator and writer lock. A separate supervisor thread handles desktop requests. Game input uses a bounded frame schedule and the worker rejects stale controller epochs. A watchdog limits the wait for a response.

Never hold the UI mutex during native execution, worker IPC or provider waits. Cancellation cannot recall an input already sent to the emulator. Recheck control before issuing the next command. A crashed process can lose unsaved play. See [shutdown and recovery](save-safety.md#never-losing-a-save).

Rust eliminates tracing GC from its own core, not from every participating component. The Lua engine, inference runner, operating system, and drivers still have their own scheduling and memory behavior. No hard-real-time guarantee follows from the language choice.

## Native interface and game display

The [desktop view](../src/desktop/view.rs) defines Slint components inline in Rust. Slint renders the native window without an embedded browser. The [platform matrix](compatibility.md) tracks the difference between a successful build and verified gameplay.

Use a native window/backend with a tested renderer. Slint offers GPU and software rendering choices; select and package those deliberately for the supported machines. UI rendering acceleration and model inference acceleration are separate capabilities. A software UI fallback does not imply that a 3D game mod can run without its own graphics requirements. [Backends and renderers](https://docs.slint.dev/latest/docs/slint/guide/backends-and-renderers/backends_and_renderers/)

The native alternatives are worth distinguishing:

| UI option | Relevant strength | Decision |
| --- | --- | --- |
| Slint with Rust | Compiled declarative UI and a direct Rust integration | Implemented experimental desktop. Verify input, accessibility and packaging on each target. |
| Qt 6 with Rust through CXX-Qt | Established desktop framework with documented platform configurations and graphics integration | Strong alternative if Slint fails required desktop behavior; adds Qt/QML and a Rust/C++ boundary. |
| Iced | Rust UI with a reactive state/message model and custom rendering support | Credible alternative; evaluate the exact release and required desktop capabilities. |
| egui/eframe | Direct graphics integration and useful tooling interfaces | Suitable for a diagnostic viewer; consumer UX and upgrade behavior still require evaluation. |

Qt Quick renders a native scene graph; using QML does not require a web application. CXX-Qt provides Rust/Qt integration. Iced and egui also support native desktop targets. The recommendation to start with Slint is an engineering judgment about fit and integration scope. [Qt platforms](https://doc.qt.io/qt-6/supported-platforms.html), [Qt scene graph](https://doc.qt.io/qt-6/qtquick-visualcanvas-scenegraph.html), [CXX-Qt](https://kdab.github.io/cxx-qt/book/), [Iced](https://github.com/iced-rs/iced), [egui](https://github.com/emilk/egui)

Select the applicable UI-toolkit license before distributing the application, and preserve required notices. Slint offers royalty-free desktop, GPL, and commercial routes with different conditions. A compiled native toolkit should not be assumed to have the same terms as an MIT-licensed crate. This is a dependency-selection task, not a reason to defer the runtime experiment. [Slint licensing](https://slint.dev/pricing)

[Worker replies](../src/protocol.rs) carry a bounded header and optional pixels, memory samples and audio. The supervisor publishes the latest frame to the UI. Measure frame age and copy cost before considering a different transport. An external game window would need its own presentation and focus checks.

Before committing to the UI toolkit, run the same Yellow input/save workflow through a minimal native live view on each target platform. Measure frame age, audio underruns, input-to-action latency, takeover during model calls, keyboard/gamepad focus, screen-reader access, text scaling, and behavior under GPU/memory pressure. On Linux include the targeted Wayland and X11 configurations. Start with fixed performance budgets, then publish measured results. Core correctness and performance tests must run without a UI as well.

## Local inference and hardware

[Local decision evaluation](development.md#local-decision-providers) uses an offline CPU baseline or an explicitly enabled loopback service. Ollama and NanoJev have separate request formats. A score on a recorded choice does not qualify a model to control a worker. Keep runner compatibility and hardware acceleration outside the game rules.

Direct memory/native-state readers already provide exact game data without a model. Any shipped OCR or visual-model route must satisfy the application's no-required-Python-runtime direction; Python-oriented research examples do not become application dependencies automatically. Evaluate model accuracy and resource use separately from language selection.

## Durability beyond this release

Use stable Rust with a pinned toolchain and dependency lockfile. Keep application data formats and worker protocols versioned, with migrations and explicit compatibility refusals. Rust's platform support does not prove that bundled native libraries work on every target. Build and run on actual Windows, Linux, and macOS systems. [Platform support](https://doc.rust-lang.org/rustc/platform-support.html)

Quality gates include fixture-based stat checks, malformed-save rejection, export/reload equivalence, crash/interruption recovery, takeover races, and measured resource budgets. Restrict unsafe code to reviewed integration modules and test those modules against the actual pinned core. Brutémon is distributed as source. Document and test the build on each platform. Optional unsigned archives must include the native bridge and required notices. Code signing, notarization, installers, and store packaging are not planned, and no paid service is used. Preserve rollback paths for save-format updates. Keep the toolchain, crates, actions, and native sources current through verified ordinary commits.

The lasting investment is a tested Rust core with replaceable game, UI, and model integrations. Revisit a dependency when maintenance or measured behavior changes, rather than claiming that today's GUI framework or model runner is permanently the best choice.
