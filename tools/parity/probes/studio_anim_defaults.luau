-- The defaults the reference leaves unstated for the animation and avatar classes, as Studio records them: a new
-- HumanoidDescription's scales, ids, accessory lists and colours, BodyColors' colours, Keyframe/KeyframeMarker/Pose/
-- NumberPose values and easing, a KeyframeSequence's Loop and Priority, a Bone's Transform, an Accoutrement's
-- AttachmentPoint, the clothing templates and ShirtGraphic.Color3, a CharacterMesh's ids and BodyPart, and an
-- Animation's AnimationId
-- members: HumanoidDescription.BodyTypeScale, HumanoidDescription.ProportionScale, HumanoidDescription.DepthScale
-- members: HumanoidDescription.HeadScale, HumanoidDescription.HeightScale, HumanoidDescription.WidthScale
-- members: HumanoidDescription.Head, HumanoidDescription.Face, HumanoidDescription.IdleAnimation
-- members: HumanoidDescription.HatAccessory, HumanoidDescription.HeadColor, HumanoidDescription.TorsoColor
-- members: BodyColors.HeadColor, BodyColors.HeadColor3, BodyColors.TorsoColor, BodyColors.LeftArmColor
-- members: Keyframe.Time, KeyframeMarker.Value, Pose.CFrame, PoseBase.EasingStyle, PoseBase.EasingDirection
-- members: NumberPose.Value, AnimationClip.Loop, AnimationClip.Priority, Bone.Transform, Accoutrement.AttachmentPoint
-- members: Shirt.ShirtTemplate, Pants.PantsTemplate, ShirtGraphic.Graphic, ShirtGraphic.Color3
-- members: CharacterMesh.BodyPart, CharacterMesh.MeshId, CharacterMesh.BaseTextureId, CharacterMesh.OverlayTextureId
-- members: Animation.AnimationId, Accessory.AccessoryType
local function V3(Value)
	return string.format("%.5f %.5f %.5f", Value.X, Value.Y, Value.Z)
end
local function Rgb(Color)
	return string.format("%.5f %.5f %.5f", Color.R, Color.G, Color.B)
end

local Description = Instance.new("HumanoidDescription")
for _, Name in { "BodyTypeScale", "ProportionScale", "DepthScale", "HeadScale", "HeightScale", "WidthScale" } do
	print("hd-" .. string.lower(Name) .. " " .. string.format("%.5f", Description[Name]))
end
for _, Name in { "Head", "Face", "IdleAnimation" } do
	print("hd-" .. string.lower(Name) .. " " .. P.num(Description[Name]))
end
print("hd-hataccessory [" .. Description.HatAccessory .. "]")
print("hd-headcolor " .. Rgb(Description.HeadColor))
print("hd-torsocolor " .. Rgb(Description.TorsoColor))

local Colors = Instance.new("BodyColors")
print("bc-head " .. Colors.HeadColor.Name .. " " .. Rgb(Colors.HeadColor3))
print("bc-torso " .. Colors.TorsoColor.Name)
print("bc-leftarm " .. Colors.LeftArmColor.Name)

print("keyframe-time " .. P.num(Instance.new("Keyframe").Time))
print("marker-value [" .. Instance.new("KeyframeMarker").Value .. "]")
local Pose = Instance.new("Pose")
print("pose-cframe " .. V3(Pose.CFrame.Position) .. " " .. tostring(Pose.CFrame == CFrame.identity))
print("pose-easing " .. Pose.EasingStyle.Name .. " " .. Pose.EasingDirection.Name)
local NumberPose = Instance.new("NumberPose")
print("number-pose " .. P.num(NumberPose.Value) .. " " .. NumberPose.EasingStyle.Name .. " " .. NumberPose.EasingDirection.Name)
local Sequence = Instance.new("KeyframeSequence")
print("sequence " .. tostring(Sequence.Loop) .. " " .. Sequence.Priority.Name)
local Curves = Instance.new("CurveAnimation")
print("curve-animation " .. tostring(Curves.Loop) .. " " .. Curves.Priority.Name)
print("bone-transform " .. tostring(Instance.new("Bone").Transform == CFrame.identity))
local Accessory = Instance.new("Accessory")
print("attachment-point " .. V3(Accessory.AttachmentPoint.Position))
print("shirt-template [" .. Instance.new("Shirt").ShirtTemplate .. "]")
print("pants-template [" .. Instance.new("Pants").PantsTemplate .. "]")
local Graphic = Instance.new("ShirtGraphic")
print("graphic [" .. Graphic.Graphic .. "] " .. Rgb(Graphic.Color3))
local Mesh = Instance.new("CharacterMesh")
print("character-mesh " .. Mesh.BodyPart.Name .. " " .. P.nums(Mesh.MeshId, Mesh.BaseTextureId, Mesh.OverlayTextureId))
print("animation-id [" .. Instance.new("Animation").AnimationId .. "]")
