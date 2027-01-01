# rime-config

Experimental standalone Rust implementation of the Rime configuration language.
It does not load or link librime.

The crate preserves Rime's scalar text, list and mapping semantics, and aims
to reproduce its configuration compiler behavior through differential tests.
It is not an input method engine or a complete replacement for librime's C API.

See the upstream BSD-3-Clause license in LICENSE and provenance in NOTICE.
