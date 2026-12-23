-- Which signals a write of a Motor's or a Motor6D's numbers raises (src/world/joints.rs aim), what a clone keeps of them, and what a
-- turn raises
P.sync()
local function Num(X)
	return if X ~= X then "nan" else string.format("%.9g", X)
end
for _, Class in { "Motor", "Motor6D" } do
	for _, Home in { false, true } do
		local M = Instance.new(Class)
		M.Parent = if Home then workspace else nil
		local Fired = {}
		M.Changed:Connect(function(Property) table.insert(Fired, "C:" .. Property) end)
		for _, Name in { "DesiredAngle", "CurrentAngle", "MaxVelocity" } do
			M:GetPropertyChangedSignal(Name):Connect(function() table.insert(Fired, "P:" .. Name) end)
		end
		local function Write(Name, Value)
			M[Name] = Value
			task.wait()
			table.insert(Fired, `[{Name}={Num(Value)}: {Num(M.DesiredAngle)} {Num(M.CurrentAngle)} {Num(M.MaxVelocity)}]`)
		end
		Write("DesiredAngle", 0.0005)
		Write("DesiredAngle", 0.5)
		Write("DesiredAngle", 0.5)
		Write("DesiredAngle", 1)
		Write("CurrentAngle", 0.25)
		Write("CurrentAngle", 0.25)
		Write("CurrentAngle", 1)
		Write("MaxVelocity", 0.25)
		Write("MaxVelocity", 0.25)
		Write("DesiredAngle", 0 / 0)
		Write("DesiredAngle", math.huge)
		Write("DesiredAngle", -math.huge)
		Write("DesiredAngle", 1e30)
		Write("DesiredAngle", 1)
		M:SetDesiredAngle(1.5)
		task.wait()
		print(Class, if Home then "in the world" else "alone", table.concat(Fired, " "))
		local Copy = M:Clone()
		print(Class, "clone", Num(M.DesiredAngle), Num(M.CurrentAngle), Num(M.MaxVelocity), "|", Num(Copy.DesiredAngle), Num(Copy.CurrentAngle), Num(Copy.MaxVelocity))
		M:Destroy()
	end
end
workspace.Gravity = 0
for Index, Class in { "Motor", "Motor6D" } do
	local Fixed, Free = Instance.new("Part"), Instance.new("Part")
	Fixed.Anchored = true
	Fixed.CFrame = CFrame.new(50 * Index, 60, 0)
	Free.CFrame = Fixed.CFrame
	Fixed.Parent, Free.Parent = workspace, workspace
	local M = Instance.new(Class)
	M.Part0, M.Part1 = Fixed, Free
	M.Parent = Fixed
	local Fired = {}
	M.Changed:Connect(function(Property) table.insert(Fired, Property) end)
	M.MaxVelocity = 0.2
	task.wait()
	M.DesiredAngle = 1
	task.wait(1)
	print(Class, "turned", Num(M.CurrentAngle), table.concat(Fired, " "))
	Fired = {}
	M.CurrentAngle = 0.5
	print(Class, "set back", Num(M.CurrentAngle), P.f32s(Free.CFrame:GetComponents()))
	task.wait(1)
	print(Class, "turned again", Num(M.CurrentAngle), table.concat(Fired, " "))
end
