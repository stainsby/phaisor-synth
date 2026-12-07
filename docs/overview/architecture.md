# Architecture

The implementation technology, and the constraint each choice meets. A change to any of it is
proposed in an issue before work on it starts. The components built on it are specified in
`docs/specifications/`.

| Choice | Constraints it meets |
|---|---|
| **Linux** as the only platform, with ALSA for audio and MIDI | Linux only; nothing is spent on portability. |
| **Rust** for the engine and the application | Real-time-safe audio: no garbage collector, and allocation is under the program's control, so the audio thread does bounded, deterministic work. Native performance, with SIMD and access to on-chip accelerators and GPUs. Memory safety without a runtime. |
| **Tauri** for the interface | An interface built with web technologies, drawn by the system web view (WebKitGTK on Linux) rather than a bundled browser runtime. The application around the interface is Rust, so memory safety holds there too. |

The external libraries adopted on top of this are listed in the specification of each component
that uses them, and their versions are pinned in the workspace's `Cargo.toml`.
