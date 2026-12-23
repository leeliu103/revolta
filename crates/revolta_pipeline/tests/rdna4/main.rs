//! RDNA 4 kernels end to end, one module per suite, over the kernels in this directory's
//! outcome folder (`success/`).

#[macro_use]
#[path = "../common/mod.rs"]
mod common;

mod accepted_tests;
mod equivalence_tests;
mod graph_tests;
mod rejected_tests;
