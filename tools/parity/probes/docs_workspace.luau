-- Workspace as Roblox's reference states it (expected/docs_workspace.txt names the page): the three ways to reach it, the
-- enum each enum property takes and the type of the others, FallHeightEnabled's default of true and that a script cannot
-- set it, Terrain as the read-only reference to the Terrain under Workspace, GetServerTimeNow's number that never
-- decreases, PGSIsEnabled's boolean, and CurrentCamera: a Camera, and setting it to another camera destroys the other
-- cameras directly under Workspace (cameras in a Folder stay)
-- members: Workspace.FallHeightEnabled
-- members: Workspace.Terrain, Workspace:GetServerTimeNow, Workspace.CurrentCamera
-- not counted (only type, existence, no-error or a read-back): Workspace.AllowThirdPartySales, Workspace.AuthorityMode, Workspace.ClientAnimatorThrottling, Workspace.InsertPoint, Workspace.Retargeting, Workspace:PGSIsEnabled

-- "workspace", "game:GetService("Workspace")" and "game.Workspace" are all valid
print("access-service " .. tostring(game:GetService("Workspace") == workspace))
print("access-field " .. tostring(game.Workspace == workspace))
print("classname " .. workspace.ClassName)
print("isa-worldroot " .. tostring(workspace:IsA("WorldRoot")))

-- each property's documented type (LuauTypeCheckMode and PredictiveStreamingMode carry the
-- PluginOrOpenCloud capability, which the page does not say a game script has: studio_terrain_camera_edges reads them)
print("allow-third-party-sales " .. typeof(workspace.AllowThirdPartySales))
print("authority-mode " .. tostring(workspace.AuthorityMode.EnumType == Enum.AuthorityMode))
print("client-animator-throttling " .. tostring(workspace.ClientAnimatorThrottling.EnumType == Enum.ClientAnimatorThrottlingMode))
print("insert-point " .. typeof(workspace.InsertPoint))
print("retargeting " .. tostring(workspace.Retargeting.EnumType == Enum.AnimatorRetargetingMode))

-- FallHeightEnabled: "Defaults to true." "This property can be read by scripts but can only be set by plugins, the command
-- bar, or the properties window in Studio."
print("fall-height-enabled " .. tostring(workspace.FallHeightEnabled))
pcall(function()
	workspace.FallHeightEnabled = false
end)
print("fall-height-enabled-after-script-set " .. tostring(workspace.FallHeightEnabled))

-- Terrain: "a reference to the Terrain object parented to the Workspace"; tagged ReadOnly
local Terrain = workspace.Terrain
print("terrain-class " .. Terrain.ClassName)
print("terrain-parent " .. tostring(Terrain.Parent == workspace))
print("terrain-write-ok " .. tostring((pcall(function()
	workspace.Terrain = nil
end))))
print("terrain-unchanged " .. tostring(workspace.Terrain == Terrain))

-- GetServerTimeNow returns a double, a Unix timestamp that "is monotonic; its value will never decrease"
local First = workspace:GetServerTimeNow()
local Second = workspace:GetServerTimeNow()
print("server-time-type " .. typeof(First))
print("server-time-monotonic " .. tostring(Second >= First))
P.sync()
print("server-time-monotonic-after-frame " .. tostring(workspace:GetServerTimeNow() >= Second))

-- PGSIsEnabled returns a boolean
print("pgs-is-enabled " .. typeof(workspace:PGSIsEnabled()))

-- CurrentCamera is the local player's Camera. "When you set this property, all other Camera objects in the Workspace are
-- destroyed, including the previous CurrentCamera"; Camera's page: cameras stored in a Folder under Workspace remain
local Previous = workspace.CurrentCamera
print("current-camera-class " .. Previous.ClassName)
local Stored = Instance.new("Camera")
local Folder = Instance.new("Folder")
Stored.Parent = Folder
Folder.Parent = workspace
local Next = Instance.new("Camera")
Next.Parent = workspace
workspace.CurrentCamera = Next
P.sync()
print("current-camera-set " .. tostring(workspace.CurrentCamera == Next))
print("previous-camera-destroyed " .. tostring(Previous.Parent == nil))
print("stored-camera-kept " .. tostring(Stored.Parent == Folder))
Folder:Destroy()
