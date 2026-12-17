-- parity: loopback
-- Players:CreateHumanoidModelFromDescriptionAsync as the reference states it: a Model with a Humanoid of the rig type asked for,
-- with what the HumanoidDescription specifies (its body colors).
-- members: Players:CreateHumanoidModelFromDescriptionAsync
--- server
local Players = game:GetService("Players")
local Description = Instance.new("HumanoidDescription")
Description.HeadColor = Color3.fromRGB(10, 200, 30)
Description.LeftArmColor = Color3.fromRGB(200, 10, 30)
-- docs: https://create.roblox.com/docs/reference/engine/classes/Players#CreateHumanoidModelFromDescriptionAsync: "Returns a character `Class.Model` equipped with everything specified in the passed in `Class.HumanoidDescription`, and is R6 or R15 as specified by `rigType`."
for _, Rig in { Enum.HumanoidRigType.R6, Enum.HumanoidRigType.R15 } do
	local Model = Players:CreateHumanoidModelFromDescriptionAsync(Description, Rig)
	local Humanoid = Model:FindFirstChildOfClass("Humanoid")
	local Head = Model:FindFirstChild("Head") :: any
	local Arm = Model:FindFirstChild(if Rig == Enum.HumanoidRigType.R6 then "Left Arm" else "LeftUpperArm") :: any
	print(Rig.Name .. ": " .. Model.ClassName .. ", Humanoid of " .. tostring(Humanoid and Humanoid.RigType.Name) .. ", head " .. tostring(Head and Head.Color:ToHex()) .. ", left arm " .. tostring(Arm and Arm.Color:ToHex()))
end
P.meet("done")
--- client
P.meet("done")
