//! What the crate `engine` has of `profiler::attribution`, which itself is in `base`

use super::*;
use rustc_hash::FxHashMap;

/// Names the engine's classes and members for the report (without an engine, by their ids)
struct Names<'a> {
    engine: Option<&'a crate::Engine>,
}

impl Names<'_> {
    fn class(&self, class: ClassId) -> String {
        match self.engine {
            Some(engine) => engine.reflection.class(class).name.to_string(),
            None => format!("class #{class}"),
        }
    }

    fn member(&self, name: NameId) -> String {
        if name == crate::cost::CHILD_LOOKUP {
            return "(a child found by name)".to_string();
        }
        match self.engine {
            Some(engine) => engine.reflection.name(name).to_string(),
            None => format!("member #{name}"),
        }
    }

    /// What kind of object `key` is, and its name
    fn describe(&self, key: TotalKey) -> (&'static str, String) {
        match key {
            TotalKey::Instance(class) => ("instance", self.class(class)),
            TotalKey::Member(member_use, name) => {
                let verb = match member_use {
                    MemberUse::Read => "read of",
                    MemberUse::Write => "write of",
                    MemberUse::Call => "call of",
                };
                ("member", format!("{verb} {}", self.member(name)))
            }
            TotalKey::Path(path) => ("engine path", format!("{path:?}")),
            TotalKey::Cloned(class) => ("first clone", self.class(class)),
            TotalKey::Destroyed(class) => ("first destroy", self.class(class)),
        }
    }
}

/// The cold charges by object, the dearest first
fn cold_objects(totals: FxHashMap<TotalKey, Total>, names: &Names) -> Vec<ColdObject> {
    let mut objects: Vec<ColdObject> = Vec::new();
    for (key, total) in totals {
        let (kind, name) = names.describe(key);
        let mut payers: Vec<Payer> = Vec::new();
        for ((function, pc), cost) in total.payers {
            payers.push(Payer { function, pc, cost });
        }
        crate::sort::by(&mut payers, |a, b| b.cost.total_cmp(&a.cost).then(a.function.cmp(&b.function)).then(a.pc.cmp(&b.pc)));
        objects.push(ColdObject { kind, name, cost: total.cost, charges: total.charges, shared: total.shared, payers });
    }
    crate::sort::by(&mut objects, |a, b| b.cost.total_cmp(&a.cost).then(a.kind.cmp(b.kind)).then(a.name.cmp(&b.name)));
    objects
}

/// Ends the attributions and names them (`engine`'s reflection names classes and members)
pub(crate) fn finish(engine: Option<&crate::Engine>) -> Option<Results> {
    ON.with(|on| on.set(false));
    let mut state = STATE.with(|state| state.borrow_mut().take())?;
    settle(&mut state);

    let cold = cold_objects(state.totals, &Names { engine });

    let mut exclusive: Vec<ExclusiveCharge> = Vec::new();
    for ((function, pc, node), cost) in state.exclusive {
        exclusive.push(ExclusiveCharge { function, pc, node, cost });
    }
    crate::sort::by_key(&mut exclusive, |charge| (charge.function, charge.pc, charge.node));

    let mut resumes: Vec<ResumeSite> = Vec::new();
    for ((function, pc), line) in state.resumes {
        resumes.push(ResumeSite { function, pc, count: line.count, cost: line.seconds });
    }
    crate::sort::by(&mut resumes, |a, b| b.cost.total_cmp(&a.cost).then(a.function.cmp(&b.function)).then(a.pc.cmp(&b.pc)));

    let mut clock_reads: Vec<ClockLine> = Vec::new();
    for ((function, pc), line) in state.clock_reads {
        clock_reads.push(ClockLine { function, pc, reads: line.reads, frames: line.frames, runs: line.runs, intervals: line.intervals, between: line.between });
    }
    crate::sort::by(&mut clock_reads, |a, b| b.reads.cmp(&a.reads).then(a.function.cmp(&b.function)).then(a.pc.cmp(&b.pc)));

    Some(Results { cold, exclusive, handlers: handler_sites(state.handlers), resumes, unmeasured_fires: state.unmeasured_fires, clock_reads })
}
