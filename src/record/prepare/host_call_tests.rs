/// With a host the public preparation refuses at its entry, before it parses, mounts or runs anything: a harness that does not
/// even exist is refused for the host, not for its file
#[test]
fn a_run_with_a_host_is_never_prepared_ahead() {
    let args: Vec<String> = ["--harness", "Z:/nowhere/NoSuchHarness.luau", "--seconds", "1"].iter().map(|s| s.to_string()).collect();
    let refused = super::prepare_with(&args, &crate::launch::Host::default(), false, true).err().expect("refused");
    assert_eq!(refused, "a run that talks to its host (Context.HostCall) is never prepared ahead: its calls would be made twice");
    let without = super::prepare_with(&args, &crate::launch::Host::default(), false, false).err().expect("no such harness");
    assert!(!without.contains("Context.HostCall"), "{without}");
}
