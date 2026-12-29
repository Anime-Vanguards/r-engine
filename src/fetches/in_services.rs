//! What the crate `services` has of `fetches`, which itself is in `engine`

use super::*;

/// Between two frames of a live run: the files whose downloads ended since the last call arrive. Never waits.
pub fn take(engine: &Engine) -> Vec<Arrival> {
    let arrived: Vec<Arrival> = {
        let Some(fetches) = engine.extension::<Fetches>() else { return Vec::new() };
        let mut slot = fetches.live.borrow_mut();
        let Some(live) = slot.as_mut().filter(|live| !live.waiting.is_empty()) else { return Vec::new() };
        let mut arrived = Vec::new();
        let files = &mut live.files;
        live.waiting.retain(|name| {
            let Some(Known::Fetching(Some(fetch))) = files.get(name) else { return false };
            let Some(result) = fetch.result() else { return true };
            arrived.push(Arrival { file: name.clone(), error: result.err() });
            false
        });
        for arrival in &arrived {
            live.files.insert(arrival.file.clone(), arrival.known());
        }
        arrived
    };
    if !arrived.is_empty() {
        crate::animation::fetched(engine, &arrived);
    }
    arrived
}

/// Before a replayed frame: the files that arrived before it in the run arrive, waited for. Err for one this run did not ask for,
/// or cannot get though the run did: the frames from here on are not the run's.
pub fn give(engine: &Engine, arrivals: &[Arrival]) -> Result<(), String> {
    if arrivals.is_empty() {
        return Ok(());
    }
    let mut problem = None;
    {
        let Some(fetches) = engine.extension::<Fetches>() else { return Err("this run fetches nothing beside its frames".into()) };
        for arrival in arrivals {
            let found = fetches.live.borrow_mut().as_mut().and_then(|live| match live.files.get(&arrival.file) {
                Some(Known::Fetching(fetch)) => Some(fetch.clone()),
                _ => None,
            });
            let Some(fetch) = found else {
                problem.get_or_insert_with(|| format!("{} arrived in the run and was not asked for here", arrival.file));
                continue;
            };
            let mut known = arrival.known();
            if arrival.error.is_none()
                && let Some(Err(error)) = fetch.map(|fetch| fetch.wait())
            {
                problem.get_or_insert_with(|| format!("{} arrived in the run and could not be had here: {error}", arrival.file));
                known = Known::Failed(error);
            }
            if let Some(live) = fetches.live.borrow_mut().as_mut() {
                live.waiting.retain(|name| *name != arrival.file);
                live.files.insert(arrival.file.clone(), known);
            }
        }
    }
    crate::animation::fetched(engine, arrivals);
    problem.map_or(Ok(()), Err)
}
