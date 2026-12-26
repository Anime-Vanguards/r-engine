-- After weld_places_points.luau: what places a new assembly's parts among a playing client's render step bindings. A and B are joined at a
-- binding of one priority, and at a later one of the same step A is moved and the joint switched off with nothing reading B: B went along
-- ("placed"), or stands where it was before the joint ("not"). Roblox's own scripts bind at Input (100), Camera (200) and Character (300).
P.sync()
workspace.Gravity = 0
local RunService = game:GetService("RunService")
local Player = game:GetService("Players").LocalPlayer
local Scripts = Player:FindFirstChild("PlayerScripts")
print("PlayerModule:", Scripts ~= nil and Scripts:FindFirstChild("PlayerModule") ~= nil, "character:", Player.Character ~= nil, "camera:", workspace.CurrentCamera.CameraType.Name)
local At, Count = 0, 0
local function Pair()
	At += 40
	local M = Instance.new("Model")
	local A, B = Instance.new("Part"), Instance.new("Part")
	A.Size, B.Size = Vector3.one * 4, Vector3.one * 2
	A.CanCollide, B.CanCollide = false, false
	A.Position, B.Position = Vector3.new(At, 50, 0), Vector3.new(At, 50, 13)
	A.Parent, B.Parent, M.Parent = M, M, workspace
	local Joint = Instance.new("Weld")
	Joint.Part0, Joint.Part1, Joint.C0, Joint.Parent = A, B, CFrame.new(0, 0, 3), A
	return { A = A, B = B, J = Joint }
end
local function Between(First, Last)
	Count += 1
	local One, Two = `One{Count}`, `Two{Count}`
	local Set, Done
	RunService:BindToRenderStep(Two, Last, function()
		if Set and not Done then
			Set.A.CFrame += Vector3.new(0, 0, 100)
			Set.J.Enabled = false
			Done = Set
		end
	end)
	RunService:BindToRenderStep(One, First, function()
		if not Set then
			Set = Pair()
		end
	end)
	local Limit = os.clock() + 5
	while not Done and os.clock() < Limit do
		task.wait()
	end
	RunService:UnbindFromRenderStep(One)
	RunService:UnbindFromRenderStep(Two)
	return if not Done then "never" elseif math.round(Done.B.Position.Z) == 103 then "placed" else "not"
end
for _, Range in { { 0, 1 }, { 1, 99 }, { 99, 101 }, { 101, 199 }, { 199, 201 }, { 201, 299 }, { 299, 301 }, { 301, 1999 }, { 1999, 2001 }, { 2001, 100000 } } do
	print(`{Range[1]} to {Range[2]}:`, Between(Range[1], Range[2]))
end
-- the same with a camera that no script moves
workspace.CurrentCamera.CameraType = Enum.CameraType.Scriptable
for _ = 1, 5 do
	task.wait()
end
for _, Range in { { 1, 99 }, { 99, 101 }, { 101, 199 }, { 199, 201 }, { 201, 299 }, { 299, 301 }, { 301, 1999 } } do
	print(`a Scriptable camera, {Range[1]} to {Range[2]}:`, Between(Range[1], Range[2]))
end
-- whether RenderStepped and PreRender take a connection made in a thread that a binding defers in the same step
for _, Name in { "RenderStepped", "PreRender" } do
	local Step, Made, Ran = 0, nil, nil
	RunService:BindToRenderStep("Steps", -5, function()
		Step += 1
		if Step == 3 then
			task.defer(function()
				Made = Step
				RunService[Name]:Once(function() Ran = Step end)
			end)
		end
	end)
	local Limit = os.clock() + 5
	while not Ran and os.clock() < Limit do
		task.wait()
	end
	RunService:UnbindFromRenderStep("Steps")
	print(`{Name}, connected in a thread that a binding defers: runs {if Ran == Made then "in this step" else "in a later one"}`)
end
