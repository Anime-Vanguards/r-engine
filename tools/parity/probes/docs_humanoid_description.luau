-- HumanoidDescription's properties as Roblox's reference states them (expected/docs_humanoid_description.txt names the
-- page): the stated defaults (MoodAnimation 0, StaticFacialAnimation and UseAvatarSettings false), BodyTypeScale and
-- ProportionScale clamped to 0..1, and each documented property holding a value of its type: asset ids (int64), the
-- comma-separated accessory lists (one id here: how a list of several is spaced isn't stated), the scales (float) and
-- the body colours (Color3)
-- members: HumanoidDescription.MoodAnimation, HumanoidDescription.StaticFacialAnimation
-- members: HumanoidDescription.UseAvatarSettings, HumanoidDescription.BodyTypeScale, HumanoidDescription.ProportionScale
-- not counted (only type, existence, no-error or a read-back): HumanoidDescription.DepthScale, HumanoidDescription.HeadScale, HumanoidDescription.HeightScale, HumanoidDescription.WidthScale, HumanoidDescription.ClimbAnimation, HumanoidDescription.FallAnimation, HumanoidDescription.IdleAnimation, HumanoidDescription.JumpAnimation, HumanoidDescription.RunAnimation, HumanoidDescription.SwimAnimation, HumanoidDescription.WalkAnimation, HumanoidDescription.Face, HumanoidDescription.GraphicTShirt, HumanoidDescription.Shirt, HumanoidDescription.Pants, HumanoidDescription.Head, HumanoidDescription.Torso, HumanoidDescription.LeftArm, HumanoidDescription.RightArm, HumanoidDescription.LeftLeg, HumanoidDescription.RightLeg, HumanoidDescription.BackAccessory, HumanoidDescription.FaceAccessory, HumanoidDescription.FrontAccessory, HumanoidDescription.HairAccessory, HumanoidDescription.HatAccessory, HumanoidDescription.NeckAccessory, HumanoidDescription.ShouldersAccessory, HumanoidDescription.WaistAccessory, HumanoidDescription.HeadColor, HumanoidDescription.TorsoColor, HumanoidDescription.LeftArmColor, HumanoidDescription.RightArmColor, HumanoidDescription.LeftLegColor, HumanoidDescription.RightLegColor
local Description = Instance.new("HumanoidDescription")

-- "Defaults to 0, in which case the character's face uses its neutral rest pose."
print("mood-default " .. P.num(Description.MoodAnimation))
-- "Defaults to false."
print("static-facial-default " .. tostring(Description.StaticFacialAnimation))
print("use-avatar-settings-default " .. tostring(Description.UseAvatarSettings))
Description.StaticFacialAnimation = true
Description.UseAvatarSettings = true
print("booleans-write " .. tostring(Description.StaticFacialAnimation) .. " " .. tostring(Description.UseAvatarSettings))
Description.MoodAnimation = 10725833199
print("mood-write " .. P.num(Description.MoodAnimation))

-- "Values outside the range of 0 to 1 are clamped."
for _, Name in { "BodyTypeScale", "ProportionScale" } do
	local Key = Name == "BodyTypeScale" and "body-type" or "proportion"
	Description[Name] = 0.25
	print(Key .. " " .. P.num(Description[Name]))
	Description[Name] = 1.5
	print(Key .. "-above " .. P.num(Description[Name]))
	Description[Name] = -0.5
	print(Key .. "-below " .. P.num(Description[Name]))
	Description[Name] = 1
	print(Key .. "-one " .. P.num(Description[Name]))
end

-- the other scales: the factor written
for Index, Name in { "DepthScale", "HeadScale", "HeightScale", "WidthScale" } do
	local Value = 0.75 + Index * 0.125
	Description[Name] = Value
	print(string.lower(Name) .. " " .. P.num(Description[Name]) .. " " .. typeof(Description[Name]))
end

-- the animation and asset ids: int64
local Ids = {
	"ClimbAnimation", "FallAnimation", "IdleAnimation", "JumpAnimation", "RunAnimation", "SwimAnimation",
	"WalkAnimation", "Face", "GraphicTShirt", "Shirt", "Pants", "Head", "Torso", "LeftArm", "RightArm", "LeftLeg",
	"RightLeg",
}
for Index, Name in Ids do
	local Value = 507766000 + Index
	Description[Name] = Value
	print(string.lower(Name) .. " " .. P.num(Description[Name]))
end

-- the rigid accessory lists: strings of asset ids
local Lists = {
	"BackAccessory", "FaceAccessory", "FrontAccessory", "HairAccessory", "HatAccessory", "NeckAccessory",
	"ShouldersAccessory", "WaistAccessory",
}
for Index, Name in Lists do
	Description[Name] = tostring(4819740795 + Index)
	print(string.lower(Name) .. " " .. Description[Name] .. " " .. typeof(Description[Name]))
end

-- the body colours: Color3
local Colors = { "HeadColor", "TorsoColor", "LeftArmColor", "RightArmColor", "LeftLegColor", "RightLegColor" }
for Index, Name in Colors do
	Description[Name] = Color3.new(1, Index / 8, 0)
	local Color = Description[Name]
	print(string.lower(Name) .. " " .. typeof(Color) .. " " .. P.nums(Color.R, Color.G, Color.B))
end
