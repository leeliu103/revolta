//! Recording the execution into its event graph (`revolta_graph`), one graph thread per wave.
//! Nothing here feeds back into execution.

use revolta_graph::{ProgramPoint, ThreadIdx};

use crate::ir::InstrId;

use super::interp::Interpreter;
use super::wave::WaveId;

fn thread(wave: WaveId) -> ThreadIdx {
    ThreadIdx(wave.0)
}

fn point(pc: InstrId) -> ProgramPoint {
    ProgramPoint(pc.0)
}

impl Interpreter<'_> {
    /// `wave` ends at `pc`: nothing follows in its program order.
    pub(super) fn record_exit(&mut self, wave: WaveId, pc: InstrId) {
        self.graph.exit(thread(wave), point(pc));
    }
}
