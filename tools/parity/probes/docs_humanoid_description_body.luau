-- What ApplyDescriptionAsync does with a HumanoidDescription's colors and scales, as Roblox's reference states them
-- (expected/docs_humanoid_description_body.txt names the pages): each color property determines the BodyColors property of its
-- limb, and each scale maps to a NumberValue in the Humanoid, of the name the page gives
-- members: HumanoidDescription.HeadColor, HumanoidDescription.TorsoColor, HumanoidDescription.LeftArmColor
-- members: HumanoidDescription.RightArmColor, HumanoidDescription.LeftLegColor, HumanoidDescription.RightLegColor
-- members: HumanoidDescription.HeadScale, HumanoidDescription.HeightScale, HumanoidDescription.WidthScale
-- members: HumanoidDescription.DepthScale
-- one line per check: a member the engine lacks prints an error on its own line and the rest still run
local function Show(Label, Function)
	local Ok, Value = pcall(Function)
	print(Label .. " " .. (if Ok then tostring(Value) else "error " .. P.err(Value)))
end
local Players = game:GetService("Players")
local Colors = { HeadColor = Color3.fromRGB(255, 0, 0), TorsoColor = Color3.fromRGB(0, 255, 0), LeftArmColor = Color3.fromRGB(0, 0, 255), RightArmColor = Color3.fromRGB(255, 255, 0), LeftLegColor = Color3.fromRGB(0, 255, 255), RightLegColor = Color3.fromRGB(255, 0, 255) }
local Scales = { HeadScale = { 1.25, "HeadScale" }, HeightScale = { 1.05, "BodyHeightScale" }, WidthScale = { 0.75, "BodyWidthScale" }, DepthScale = { 0.85, "BodyDepthScale" } }
local Description = Instance.new("HumanoidDescription")
for Name, Color in Colors do
	Description[Name] = Color
end
for Name, Scale in Scales do
	Description[Name] = Scale[1]
end
local Model = Players:CreateHumanoidModelFromDescriptionAsync(Instance.new("HumanoidDescription"), Enum.HumanoidRigType.R15)
Model.Parent = workspace
local Humanoid = Model:FindFirstChildOfClass("Humanoid")
Humanoid:ApplyDescriptionAsync(Description)
for _, Name in { "HeadColor", "TorsoColor", "LeftArmColor", "RightArmColor", "LeftLegColor", "RightLegColor" } do
	Show(Name, function()
		local Color = Model:FindFirstChildOfClass("BodyColors")[Name .. "3"]
		return `{math.round(Color.R * 255)} {math.round(Color.G * 255)} {math.round(Color.B * 255)}`
	end)
end
for _, Name in { "HeadScale", "HeightScale", "WidthScale", "DepthScale" } do
	Show(Name, function()
		local Value = Humanoid:FindFirstChild(Scales[Name][2])
		return `{Value.ClassName} {Value.Name} {string.format("%.2f", Value.Value)}`
	end)
end
