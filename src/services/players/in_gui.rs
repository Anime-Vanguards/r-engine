//! What the crate `gui` has of `services::players`, which itself is in `services`



/// Whether the frame's network step and departure step have nothing to do: no kick, character load, connection end or departure
/// waits (scheduler.rs skip_idle)
#[doc(hidden)]
pub fn idle(state: &crate::State) -> bool {
    let departures = &state.collection.departures;
    departures.kicks.is_empty() && departures.loads.is_empty() && departures.pending.is_empty() && state.starting.idle()
}
