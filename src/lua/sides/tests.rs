use super::*;
use crate::lua::sides::{Outcome::Answers, When::Always};
use crate::{Options, RunContext, lua::arguments::METHOD_ARGUMENTS};

fn engine(options: Options) -> std::rc::Rc<Engine> {
    Engine::new(options).unwrap()
}

fn client() -> Options {
    Options { mode: "play".into(), ..Options::default() }
}

fn server() -> Options {
    Options { mode: "play".into(), run_context: RunContext::Server, local_player: false, ..Options::default() }
}

/// The table is sorted by its lookup's key, and each of its methods is one src/lua/method_arguments.rs lists, with the arguments its
/// rules look at
#[test]
fn refusals_are_sorted_and_name_methods_a_script_may_call() {
    for pair in REFUSALS.windows(2) {
        assert!((pair[0].0, pair[0].1) < (pair[1].0, pair[1].1), "{}.{} is out of order", pair[1].0, pair[1].1);
    }
    for &(class, method, rules) in REFUSALS {
        let at = METHOD_ARGUMENTS.binary_search_by(|&(a, b, ..)| (a, b).cmp(&(class, method))).unwrap_or_else(|_| panic!("{class}.{method} is no method a script may call"));
        let count = METHOD_ARGUMENTS[at].2.split_whitespace().filter(|&word| word != "yields").count();
        for (_, when, _) in rules {
            let last = match *when {
                Always => 0,
                When::NoneOfThem(list) => *list.iter().max().unwrap(),
                When::Given(index) | When::Missing(index) | When::NoDescription(index) | When::NotLocalPlayer(index) | When::NotLocalUser(index) => index,
                When::NotPositive(index) | When::Longer(index, _) | When::Empty(index) | When::More(index, _) | When::Filled(index) => index,
                When::Item(index, name) | When::NotItem(index, name) => {
                    assert!(METHOD_ARGUMENTS[at].2.split_whitespace().nth(index - 1) == Some("Enum.ChatCallbackType"), "{class}.{method}: {name}");
                    index
                }
            };
            assert!(last <= count, "{class}.{method} has {count} parameters");
        }
    }
}

/// A method whose calls are answered with a line has no behaviour on that side: only an unemulated method's call is answered
#[test]
fn answered_methods_have_no_behaviour_of_their_own() {
    for options in [client(), server()] {
        let engine = engine(options);
        crate::lua::start(&Lua::new().expect("VM"), &engine).unwrap();
        for &(class, method, _) in REFUSALS {
            let refused = refused(&engine, class, method);
            if refused.is_some_and(|refused| refused.0.iter().any(|(_, outcome)| matches!(outcome, Answers(..)))) {
                let (class, method) = (engine.class_id(class).unwrap(), engine.reflection.name_id(method).unwrap());
                assert!(engine.behaviors.borrow().find_method(&engine.reflection, class, method).is_none());
            }
        }
    }
}

/// Only a playing side refuses: an edit run, whatever its context, is both
#[test]
fn an_edit_run_has_no_side() {
    assert!(side(&engine(client())) == Some(Side::Client) && side(&engine(server())) == Some(Side::Server));
    for run_context in [RunContext::Client, RunContext::Edit] {
        let engine = engine(Options { run_context, ..Options::default() });
        assert!(side(&engine).is_none() && refused(&engine, "DataModel", "BindToClose").is_none());
    }
}
