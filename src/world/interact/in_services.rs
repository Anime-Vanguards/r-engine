//! What the crate `services` has of `world::interact`, which itself is in `sound`

use super::*;

/// A keyboard's or a gamepad's key went down or up: a press nothing took (`taken`, as [`button`]'s) presses the shown prompts it is the
/// key of, a release lets go of those it holds
pub fn key(engine: &Engine, code: EnumItemId, down: bool, taken: bool) {
    let Some(names) = names_of(engine) else { return };
    {
        let keys = &mut engine.state.borrow_mut().interact.keys_down;
        keys.retain(|&key| key != code);
        if down {
            keys.push(code);
        }
    }
    if down && taken {
        return;
    }
    if down && Some(code) == names.backspace {
        crate::services::tools::drop_tools(engine);
    }
    if down {
        let pressed: Vec<InstanceId> = {
            let state = engine.state.borrow();
            let interact = &state.interact;
            let is_held = |prompt: InstanceId| interact.holds.iter().any(|hold| hold.prompt == prompt);
            let shown = interact.shown.iter().copied().filter(|&prompt| state.dom.get(prompt).is_some() && !is_held(prompt));
            shown.filter(|&prompt| [names.keyboard_key, names.gamepad_key].iter().any(|&name| item(&state, prompt, name) == Some(code))).collect()
        };
        for prompt in pressed {
            // (one the frame showed may have been turned off since)
            if usable(engine, &names, prompt) {
                hold_begin(engine, &names, prompt, Some(code), false);
            }
        }
        return;
    }
    let let_go: Vec<InstanceId> = engine.state.borrow().interact.holds.iter().filter(|hold| hold.key == Some(code)).map(|hold| hold.prompt).collect();
    for prompt in let_go {
        hold_end(engine, &names, prompt);
    }
}
