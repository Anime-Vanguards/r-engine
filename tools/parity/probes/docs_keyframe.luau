-- Keyframe and KeyframeMarker as Roblox's reference states them (expected/docs_keyframe.txt names the pages): Time
-- holds the keyframe's position in seconds, AddPose and AddMarker parent (any instance, without an error), GetPoses
-- lists the added poses, GetMarkers only KeyframeMarkers, RemovePose and RemoveMarker parent to nil without destroying
-- (and give no error for another instance), and a marker's Value holds a string
-- members: Keyframe:AddMarker, Keyframe:AddPose, Keyframe:GetMarkers, Keyframe:GetPoses
-- members: Keyframe:RemoveMarker, Keyframe:RemovePose
-- not counted (only type, existence, no-error or a read-back): Keyframe.Time, KeyframeMarker.Value
local function Outcome(Function, ...)
	return if pcall(Function, ...) then "ok" else "error"
end

local Keyframe = Instance.new("Keyframe")
Keyframe.Time = 1.25
print("time " .. P.num(Keyframe.Time))
Keyframe.Time = 0
print("time-zero " .. P.num(Keyframe.Time))
print("poses-new " .. P.num(#Keyframe:GetPoses()))
print("markers-new " .. P.num(#Keyframe:GetMarkers()))

-- poses: "functionally identical to setting the pose's Instance.Parent to the keyframe"
local Root = Instance.new("Pose")
Root.Name = "HumanoidRootPart"
local Torso = Instance.new("Pose")
Torso.Name = "LowerTorso"
Keyframe:AddPose(Root)
Keyframe:AddPose(Torso)
print("add-pose-parent " .. tostring(Root.Parent == Keyframe) .. " " .. tostring(Torso.Parent == Keyframe))
print("poses-two " .. P.num(#Keyframe:GetPoses()))
-- "sets its Instance.Parent to nil without destroying it ... it can be re-parented later"
Keyframe:RemovePose(Torso)
print("remove-pose " .. tostring(Torso.Parent) .. " " .. P.num(#Keyframe:GetPoses()))
Keyframe:AddPose(Torso)
print("re-add-pose " .. tostring(Torso.Parent == Keyframe) .. " " .. P.num(#Keyframe:GetPoses()))

-- markers, beside the poses: GetMarkers "will only return instances of type KeyframeMarker"
local Hit = Instance.new("KeyframeMarker")
Hit.Name = "Hit"
local HitAgain = Instance.new("KeyframeMarker")
HitAgain.Name = "Hit"
Keyframe:AddMarker(Hit)
Keyframe:AddMarker(HitAgain)
print("add-marker-parent " .. tostring(Hit.Parent == Keyframe))
print("markers-two " .. P.num(#Keyframe:GetMarkers()))
local OnlyMarkers = true
for _, Marker in Keyframe:GetMarkers() do
	OnlyMarkers = OnlyMarkers and Marker:IsA("KeyframeMarker")
end
print("markers-only " .. tostring(OnlyMarkers))
-- "The KeyframeMarker's Instance.Parent is set to nil but it is not destroyed"
Keyframe:RemoveMarker(HitAgain)
print("remove-marker " .. tostring(HitAgain.Parent) .. " " .. P.num(#Keyframe:GetMarkers()))
HitAgain.Parent = Keyframe
print("reparent-marker " .. P.num(#Keyframe:GetMarkers()))

-- the methods "will not error when an instance other than" a pose or marker is given, and AddPose/AddMarker parent it
local Folder = Instance.new("Folder")
print("add-pose-other " .. Outcome(Keyframe.AddPose, Keyframe, Folder) .. " " .. tostring(Folder.Parent == Keyframe))
print("remove-pose-other " .. Outcome(Keyframe.RemovePose, Keyframe, Folder) .. " " .. tostring(Folder.Parent))
local Value = Instance.new("StringValue")
print("add-marker-other " .. Outcome(Keyframe.AddMarker, Keyframe, Value) .. " " .. tostring(Value.Parent == Keyframe))
print("markers-skip-other " .. P.num(#Keyframe:GetMarkers()))
print("remove-marker-other " .. Outcome(Keyframe.RemoveMarker, Keyframe, Value) .. " " .. tostring(Value.Parent))

-- KeyframeMarker.Value: a string passed to the marker-reached signal
Hit.Value = "spark"
print("marker-value " .. Hit.Value)
print("marker-value-type " .. typeof(Hit.Value))
