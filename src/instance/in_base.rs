//! What the crate `base` has of `instance`, which itself is in `engine`



/// Classes whose instances are copied by nothing, as if not Archivable: Clone of one is nil, a clone of what holds one leaves it out,
/// Instance.fromExisting raises "Unable to create an Instance of type" and ResetPropertyToDefault on the first two raises "cannot be used on" it (measured,
/// Roblox 0.747, a client and a server: tools/parity/probes/pathfinding.luau, a server's text_filter.luau; a Translator's and an
/// AnimationTrack's fromExisting and ResetPropertyToDefault raise the same there, which is not followed)
/// Studio 0.751, both sides: TouchTransmitter reads Archivable true but Clone returns nil and a copy of the part omits it.
pub const UNCOPIED: &[&str] = &["Path", "TextFilterResult", "TouchTransmitter"];

/// What a clone leaves out of its original's properties, by the class that has them: the clone reads each as a new instance does, and so
/// do Instance.fromExisting's copy and those of a registered animation clip. No place file holds one (ReflectionService's Serialized is
/// false for each), but that alone doesn't tell them: a clone copies the channels of a FaceControls, which none holds either. Measured by
/// writing the properties of every class Instance.new makes (Studio 0.751, a client and a server:
/// tools/parity/probes/studio_clone_leaves_out.luau; WalkToPart and MoveDirection in 0.747, a ViewportFrame's in
/// tools/parity/probes/loopback/camera_not_replicated.luau). A CustomEventReceiver's Source is the one a place file does hold: a clone's
/// reads nil, whether its event is cloned with it or not (tools/parity/probes/kept_values.luau).
pub const UNSAVED: &[(&str, &[&str])] = &[
    ("AirController", &["LinearImpulse"]),
    ("AnimationPlayer", &["TimePosition"]),
    ("BasePart", &["Elasticity", "Friction", "LocalTransparencyModifier"]),
    ("Beam", &["LocalTransparencyModifier"]),
    ("BillboardGui", &["DistanceStep"]),
    ("Bone", &["Transform"]),
    ("BubbleChatMessageProperties", &["BackgroundColor3", "BackgroundTransparency", "FontFace", "TailVisible", "TextColor3", "TextSize"]),
    ("CustomEventReceiver", &["Source"]),
    ("Decal", &["LocalTransparencyModifier", "Shiny", "Specular"]),
    ("Dialog", &["InUse"]),
    ("Explosion", &["LocalTransparencyModifier"]),
    ("Fire", &["LocalTransparencyModifier"]),
    ("Humanoid", &["CameraOffset", "Jump", "MoveDirection", "PlatformStand", "Sit", "TargetPoint", "WalkToPart", "WalkToPoint"]),
    ("LocalizationTable", &["Root"]),
    ("Motor", &["CurrentAngle"]),
    ("Motor6D", &["Transform"]),
    ("ParticleEmitter", &["LocalTransparencyModifier"]),
    ("PhysicsActivitySensor", &["Position", "Size"]),
    ("Smoke", &["LocalTransparencyModifier"]),
    ("Sparkles", &["LocalTransparencyModifier"]),
    ("Team", &["AutoColorCharacters", "Score"]),
    ("TextBox", &["CursorPosition", "SelectionStart"]),
    ("TextChatMessageProperties", &["PrefixText", "Text", "Translation"]),
    ("Trail", &["LocalTransparencyModifier"]),
    ("ViewportFrame", &["CurrentCamera"]),
];
