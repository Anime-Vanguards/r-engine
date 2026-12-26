-- After weld_places_changed.luau: at which points of a playing client's frame a new assembly has been taken up. A and B are joined at one
-- point, and at a later one A is moved and the joint switched off with nothing reading B: B went along ("B 103"), or stands where it was
-- before the joint ("B 13"). The later points here are the render step's own and the work that a handler defers.
P.sync()
workspace.Gravity = 0
-- (Roblox's camera script reads every part at its binding, by its queries: weld_places_bindings.luau)
workspace.CurrentCamera.CameraType = Enum.CameraType.Scriptable
local RunService = game:GetService("RunService")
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
local function On(Point, Do)
	if Point == "a wait" then
		task.delay(0, Do)
	elseif Point == "a binding" then
		Count += 1
		local Name = `Point{Count}`
		RunService:BindToRenderStep(Name, Enum.RenderPriority.First.Value, function()
			RunService:UnbindFromRenderStep(Name)
			Do()
		end)
	else
		RunService[Point]:Once(Do)
	end
end
local function Case(Label, Start)
	local Done
	Start(function(Set)
		Set.A.CFrame += Vector3.new(0, 0, 100)
		Set.J.Enabled = false
		Done = Set
	end)
	local Limit = os.clock() + 5
	while not Done and os.clock() < Limit do
		task.wait()
	end
	print(`{Label}:`, if Done then string.format("A %.0f B %.0f", Done.A.Position.Z, Done.B.Position.Z) else "never")
end
for _, First in { "PostSimulation", "a wait", "Heartbeat", "PreSimulation", "PreAnimation" } do
	for _, Last in { "a binding", "RenderStepped" } do
		Case(`joined at {First}, moved and off at the next {Last}`, function(End)
			On(First, function()
				local Set = Pair()
				On(Last, function() End(Set) end)
			end)
		end)
	end
end
for _, Point in { "a binding", "RenderStepped", "PreRender", "PreAnimation", "Stepped", "PreSimulation", "PostSimulation", "a wait", "Heartbeat" } do
	Case(`joined at {Point}, moved and off in a thread it defers`, function(End)
		On(Point, function()
			local Set = Pair()
			task.defer(End, Set)
		end)
	end)
end
Case("joined at a binding, moved and off at RenderStepped", function(End)
	On("a binding", function()
		local Set = Pair()
		On("RenderStepped", function() End(Set) end)
	end)
end)
Case("joined at a binding, moved and off at PreRender", function(End)
	On("a binding", function()
		local Set = Pair()
		On("PreRender", function() End(Set) end)
	end)
end)
-- two points of one step, their handlers connected beforehand (one connected in Stepped's or RenderStepped's handler waits a frame)
for _, Points in { { "RenderStepped", "PreRender" }, { "Stepped", "PreSimulation" } } do
	Case(`joined at {Points[1]}, moved and off at {Points[2]} of the same step`, function(End)
		local Set
		local First, Last
		First = RunService[Points[1]]:Connect(function()
			First:Disconnect()
			Set = Pair()
		end)
		Last = RunService[Points[2]]:Connect(function()
			if Set then
				Last:Disconnect()
				End(Set)
			end
		end)
	end)
end
Case("joined at a binding, moved and off at a later binding of the same step", function(End)
	local Set
	RunService:BindToRenderStep("PointLater", Enum.RenderPriority.Last.Value, function()
		if Set then
			RunService:UnbindFromRenderStep("PointLater")
			End(Set)
		end
	end)
	On("a binding", function() Set = Pair() end)
end)
for _, Last in { "RenderStepped", "PreRender" } do
	Case(`joined in a thread that a binding defers, moved and off at {Last}`, function(End)
		On("a binding", function()
			task.defer(function()
				local Set = Pair()
				On(Last, function() End(Set) end)
			end)
		end)
	end)
end
Case("joined at a binding, moved and off in a thread that a deferred thread defers", function(End)
	On("a binding", function()
		local Set = Pair()
		task.defer(task.defer, End, Set)
	end)
end)
for _, Last in { "Stepped", "PreSimulation" } do
	Case(`joined in a thread that PreAnimation defers, moved and off at {Last}`, function(End)
		On("PreAnimation", function()
			task.defer(function()
				local Set = Pair()
				On(Last, function() End(Set) end)
			end)
		end)
	end)
end
