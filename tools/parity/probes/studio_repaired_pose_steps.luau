-- A free part whose CFrame a script writes with a position that is not a number and then writes back, for a recording: what the part
-- holds before the next physics step and after each of the next three, beside parts of the same rotation that were only written once,
-- free and anchored. Workspace.Gravity is 0, so nothing moves or turns them. Each line gives the twelve numbers in full.
-- parity: physics=on
local RunService = game:GetService("RunService")
workspace.Gravity = 0
P.sync()
local function Body(X, Anchored)
	local Part = Instance.new("Part")
	Part.Anchored = Anchored
	Part.CanCollide = false
	Part.CFrame = CFrame.new(X, 128, 12) * CFrame.Angles(0.3, -0.5, 0.2)
	Part.Parent = workspace
	return Part
end
local Repaired, Written, Anchored = Body(36, false), Body(60, false), Body(72, true)
local Original = Repaired.CFrame
Repaired.CFrame = CFrame.new(36, 0 / 0, 12)
Repaired.CFrame = Original
local First = { Repaired = Original, Written = Written.CFrame, Anchored = Anchored.CFrame }
local function Say(When)
	for _, Of in { { "Repaired", Repaired }, { "Written", Written }, { "Anchored", Anchored } } do
		local Name: any, Part: any = Of[1], Of[2]
		print(`{When} {Name}: {P.f32s(Part.CFrame:GetComponents())}; as written {Part.CFrame == First[Name]}, in the Workspace {Part.Parent == workspace}`)
	end
end
Say("before a step")
for Step = 1, 3 do
	RunService.PostSimulation:Wait()
	Say(`after step {Step}`)
end
for _, Part in { Repaired, Written, Anchored } do
	Part:Destroy()
end
