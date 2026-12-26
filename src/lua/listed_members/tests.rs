use super::*;

/// StudioService's members as data/reflection-security.json lists them: its methods and events (rbx-dom describes its properties
/// alone), a lower-case first letter, and what each action needs
#[test]
fn listed_members_are_the_reflection_data() {
    let get_user_id = find("StudioService", b"GetUserId").unwrap();
    assert_eq!((get_user_id.kind, get_user_id.declaring_name, get_user_id.name), (Kind::Method, "StudioService", "GetUserId"));
    assert_eq!(get_user_id.need, reflection_data::caps_of("Plugin"));
    assert_eq!(find("StudioService", b"getUserId").unwrap().name, "GetUserId");
    assert_eq!(find("StudioService", b"CopyToClipboard").unwrap().need, reflection_data::caps_of("RobloxScript"));
    let event = find("StudioService", b"OnSaveToRoblox").unwrap();
    assert_eq!((event.kind, event.need), (Kind::Event, reflection_data::caps_of("RobloxScript")));
    // (a superclass's member, by the class that declares it; a name nothing lists)
    assert_eq!(find("StudioService", b"GetFullName").unwrap().declaring_name, "Instance");
    assert!(find("StudioService", b"GetUserID").is_none());
    assert!(find("StudioService", b"Nope").is_none());
    assert!(find("StudioService", b"").is_none());
    assert!(find("HttpRbxApiService", b"GetDocumentationUrl").is_none() && find("HttpRbxApiService", b"GetAsyncFullUrl").is_some());
    // (a NotScriptable property permits no Read: no member to a script)
    assert!(find("Model", b"WorldPivotData").is_none());
}
