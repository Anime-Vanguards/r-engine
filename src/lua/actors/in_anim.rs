//! The `lua::actors` operations compiled in `r-engine-engine`.

use super::*;
use crate::luau::prelude::*;
use std::rc::Rc;
use super::super::none;

/// Actor:BindToMessage / BindToMessageParallel / SendMessage.
pub fn install(engine: &Rc<Engine>, behaviors: &mut crate::members::services::Behaviors) {
    let reflection = engine.reflection.clone();
    let Some(actor) = reflection.class_id("Actor") else { return };
    for (member, parallel) in [("BindToMessage", false), ("BindToMessageParallel", true)] {
        let Some(name) = reflection.name_id(member) else { continue };
        behaviors.add_method(actor, name, crate::members::services::method(move |lua, engine, id, args| bind(lua, engine, id, args, member, parallel)));
    }
    if let Some(name) = reflection.name_id("SendMessage") {
        behaviors.add_method(actor, name, crate::members::services::method(send_message));
    }
}

/// SendMessage(topic, ...): the arguments copied as BindableEvent:Fire copies them, the topic a string parameter (nil "Argument 1
/// missing or nil"); an Actor outside the DataModel refuses.
fn send_message(lua: &Lua, engine: &Rc<Engine>, id: InstanceId, args: &Args) -> Ret {
    super::super::refs::admit(engine, super::super::refs::Hold::Work, "SendMessage")?;
    let height = args.0.len();
    let mut tally = super::super::bindable::Tally::default();
    let mut sent = Vec::with_capacity(args.0.len().saturating_sub(2));
    let mut has_function = false;
    for argument in args.0.iter().skip(2) {
        match super::super::bindable::sent_value_checked(lua, engine, argument, height, &mut tally, &mut has_function) {
            Ok(value) => sent.push(value),
            Err(refused) => return refused.raise(),
        }
    }
    let topic = match args.get(1) {
        LuaValue::Nil => return raise("Argument 1 missing or nil"),
        value => super::super::convert::string_param(lua, engine, value, 1, true)?,
    };
    if !crate::members::services::in_data_model(&engine.state.borrow(), id) {
        return raise("Actor:SendMessage may only be called on Actors attached to the DataModel.");
    }
    let price = message_price(&sent) + topic.len() as f64 * TOPIC_BYTE + topic.len().min(1000) as f64 * TOPIC_FIRST_BYTE;
    if price > 0.0 {
        engine.state.borrow().sched.charge(price);
        crate::members::boundary::add_cost(price);
    }
    // (sent from another VM, its functions arrive as ones that raise when called: [`across`])
    if has_function && (unsafe { super::super::vms::studio_thread_in(engine, lua.state()) } || caller_vm(lua) != Some(Vm::Actor(vm_key(id)))) {
        sent = sent.into_iter().map(|value| across(lua, value)).collect::<LuaResult<_>>()?;
    }
    post(lua, engine, id, &topic, sent);
    Ok(none())
}
