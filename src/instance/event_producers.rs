//! Which reflected events have a producer. Key by the declaration, never the spelling alone
//! (AudioPlayer.Ended and AnimationPlayer.Ended), and check the receiver where only one subclass
//! implements the event. Update this alongside new producers, including those in Luau and host input.
//! A producer can be idle, require a particular side, profile or scene, or run only after a listener joins.

pub(super) fn supported(class: &str, event: &str, receiver: &str) -> bool {
    match class {
        // instance.rs, styles, services/collections and the value object aliases.
        "Object" => event == "Changed",
        "Instance" => matches!(event, "AncestryChanged" | "AttributeChanged" | "ChildAdded" | "childAdded" |
            "ChildRemoved" | "DescendantAdded" | "DescendantRemoving" | "Destroying" | "StyledPropertiesChanged"),
        "BinaryStringValue" | "BoolValue" | "BrickColorValue" | "CFrameValue" | "Color3Value" |
        "DoubleConstrainedValue" | "IntConstrainedValue" | "IntValue" | "NumberValue" | "ObjectValue" |
        "RayValue" | "StringValue" | "Vector3Value" => matches!(event, "Changed" | "changed"),
        "StyleBase" => event == "StyleRulesChanged",
        "CollectionService" => matches!(event, "TagAdded" | "TagRemoved"),
        "DataModel" => matches!(event, "ItemChanged" | "Loaded"),
        "ServiceProvider" => event == "ServiceAdded",
        "Workspace" => event == "PersistentLoaded",
        "Lighting" => event == "LightingChanged",
        "Studio" => event == "ThemeChanged",
        "LogService" | "Logger" => event == "MessageOut",
        "ScriptContext" => event == "Error",
        "RunService" => matches!(event, "Heartbeat" | "PostSimulation" | "PreAnimation" | "PreRender" |
            "PreSimulation" | "RenderStepped" | "Stepped"),
        "BindableEvent" => event == "Event",
        "RemoteEvent" | "UnreliableRemoteEvent" => matches!(event, "OnClientEvent" | "OnServerEvent"),
        "CustomEventReceiver" => event == "SourceValueChanged",
        "TweenBase" => event == "Completed",
        "ContentProvider" => event == "AssetFetchFailed",

        // Players, loopback and the profile, server and chat implementations in lua/.
        "Player" => matches!(event, "CharacterAdded" | "CharacterRemoving" | "CharacterAppearanceLoaded" |
            "Chatted" | "Idled" | "OnTeleport"),
        "Players" => matches!(event, "PlayerAdded" | "PlayerRemoving" | "PlayerMembershipChanged" | "UserSubscriptionStatusChanged"),
        "Team" => matches!(event, "PlayerAdded" | "PlayerRemoved"),
        "TeleportService" => matches!(event, "TeleportInitFailed" | "LocalPlayerArrivedFromTeleport"),
        "Chat" => event == "Chatted",
        "TextChatService" => matches!(event, "MessageReceived" | "SendingMessage" | "BubbleDisplayed"),
        "TextChannel" => event == "MessageReceived",
        "HumanoidDescription" => matches!(event, "EmotesChanged" | "EquippedEmotesChanged"),

        // lua/prompts.luau chooses Purchase.Event or constructs Name .. "Completed".
        "MarketplaceService" => matches!(event, "PromptBulkPurchaseFinished" | "PromptBundlePurchaseFinished" |
            "PromptGamePassPurchaseFinished" | "PromptPremiumPurchaseFinished" | "PromptProductPurchaseFinished" |
            "PromptPurchaseFinished" | "PromptRobloxSubscriptionPurchaseFinished" | "PromptSubscriptionPurchaseFinished"),
        "AvatarEditorService" => matches!(event, "PromptAllowInventoryReadAccessCompleted" | "PromptCreateOutfitCompleted" |
            "PromptDeleteOutfitCompleted" | "PromptRenameOutfitCompleted" | "PromptSaveAvatarCompleted" |
            "PromptSetFavoriteCompleted" | "PromptUpdateOutfitCompleted"),
        "ExperienceNotificationService" => event == "OptInPromptClosed",
        "SocialService" => event == "GameInvitePromptClosed",

        // world/humanoid (including the state and speed tables), physics, animation and playback.
        "BasePart" => matches!(event, "Touched" | "TouchEnded"),
        "Humanoid" => matches!(event, "ApplyDescriptionFinished" | "Climbing" | "Died" | "FallingDown" |
            "FreeFalling" | "GettingUp" | "HealthChanged" | "Jumping" | "MoveToFinished" | "PlatformStanding" |
            "Ragdoll" | "Running" | "Seated" | "StateChanged" | "StateEnabledChanged" | "Swimming" | "Touched"),
        "SensorBase" => receiver == "ControllerPartSensor" && event == "OnSensorOutputChanged",
        "Explosion" => event == "Hit",
        "RocketPropulsion" => event == "ReachedTarget",
        "Camera" => event == "InterpolationFinished",
        "Path" => matches!(event, "Blocked" | "Unblocked"),
        "Path2D" => event == "ControlPointChanged",
        "AnimationNodeDefinition" => event == "InputPinsChanged",
        "AnimationTrack" => matches!(event, "DidLoop" | "Ended" | "KeyframeReached" | "Stopped"),
        "Animator" => event == "AnimationPlayed",
        "Sound" => matches!(event, "DidLoop" | "Ended" | "Loaded" | "Paused" | "Played" | "Resumed" | "Stopped"),
        "VideoFrame" => matches!(event, "DidLoop" | "Ended" | "Loaded" | "Paused" | "Played"),
        "AudioPlayer" => matches!(event, "Ended" | "Looped" | "WiringChanged"),
        // services/audio.rs dispatches to either endpoint of a wire.
        _ if event == "WiringChanged" => true,

        // world/interact, services/input_actions, gui/layout and r-interface's input layer
        // (including its gesture table, device events and the legacy mouse).
        "ClickDetector" => matches!(event, "MouseClick" | "mouseClick" | "RightMouseClick" | "MouseHoverEnter" | "MouseHoverLeave"),
        "DragDetector" | "UIDragDetector" => matches!(event, "DragStart" | "DragContinue" | "DragEnd"),
        "ProximityPrompt" | "ProximityPromptService" => matches!(event, "PromptShown" | "PromptHidden" | "IndicatorShown" |
            "IndicatorHidden" | "PromptButtonHoldBegan" | "PromptButtonHoldEnded" | "Triggered" | "TriggerEnded" | "PromptTriggered" | "PromptTriggerEnded"),
        "Tool" => matches!(event, "Activated" | "Deactivated" | "Equipped" | "Unequipped"),
        "ContextActionService" => matches!(event, "LocalToolEquipped" | "LocalToolUnequipped"),
        "InputAction" => matches!(event, "Pressed" | "Released" | "StateChanged"),
        "VRService" => matches!(event, "TouchpadModeChanged" | "NavigationRequested"),
        "Selection" | "GuiBase2d" => event == "SelectionChanged",
        "GuiService" => matches!(event, "MenuOpened" | "MenuClosed"),
        "TextBox" => matches!(event, "Focused" | "FocusLost"),
        "UIPageLayout" => matches!(event, "PageEnter" | "PageLeave" | "Stopped"),
        "GuiObject" | "GuiButton" | "Mouse" => true,
        "UserInputService" => !matches!(event, "StatusBarTapped" | "UserCFrameChanged"),

        // Deliberately idle in the offline session (reflection.rs EVENT_SUPPLEMENT, services/physics.rs).
        "NetworkClient" | "UserGameSettings" | "PhysicsService" | "WorldRoot" => true,
        _ => false,
    }
}
