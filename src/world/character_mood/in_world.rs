//! The `world::character_mood` operations compiled in `r-engine-engine`.

use super::*;
use crate::scene::dom::flags::DESTROYED;
use crate::scene::in_engine::State;

/// How long after the load the track plays, in seconds (measured)
#[doc(hidden)]
pub const DELAY: f64 = 0.1;

/// The asset of a default R15 character's mood (lua/rigs.luau). A client reads its track's Length as 0 and Looped false, as a track
/// without its clip reads here: what is lost without the file is the face it poses.
const DEFAULT: u64 = 14366558676;

/// Whether asset `id` is the default mood's, which a run that cannot load it plays without a warning (animation/source.rs)
#[doc(hidden)]
pub fn is_default(id: u64) -> bool {
    id == DEFAULT
}

/// The client's own player's Character changed (services/players.rs set_character), or a loopback client's copies came in
/// (world/sound.rs joined): the next frame's start looks.
#[inline]
#[doc(hidden)]
pub fn changed(state: &mut State) {
    state.mood.get_or_insert_with(Box::default).dirty = true;
}

#[doc(hidden)]
pub fn child_versions(dom: &crate::scene::dom::Dom, bound: &Bound) -> [u32; 5] {
    [Some(bound.character), bound.head, bound.animate, bound.mood, bound.humanoid]
        .map(|id| id.and_then(|id| dom.get(id)).map_or(u32::MAX, |instance| instance.child_version))
}

/// What a look found to do, in order
#[doc(hidden)]
pub enum Act {
    /// The track stopped and destroyed
    End,
    /// The same, and the Animation's track loaded and due to play
    Load,
    /// Loaded on an Animator that came anew: the track of the one before is let go as it is
    Anew,
}

/// The Animations among the children of `mood`
#[doc(hidden)]
pub fn animations_of(dom: &crate::scene::dom::Dom, names: &Names, mood: InstanceId) -> Vec<InstanceId> {
    dom.at(mood).children.iter().copied().filter(|&child| dom.at(child).class == names.animation).collect()
}

/// Makes `animation` the one played, kept alive while it is.
#[doc(hidden)]
pub fn play_next(dom: &mut crate::scene::dom::Dom, bound: &mut Bound, animation: Option<InstanceId>) {
    if let Some(id) = animation {
        dom.pin(id);
        bound.version = dom.at(id).version;
    }
    if let Some(id) = std::mem::replace(&mut bound.animation, animation) {
        dom.unpin(id);
    }
}

#[doc(hidden)]
pub fn alive(state: &State, track: InstanceId) -> bool {
    state.dom.get(track).is_some_and(|instance| !instance.has(DESTROYED))
}
