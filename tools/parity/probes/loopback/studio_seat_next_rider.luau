-- parity: loopback physics=on
-- parity-page: physics group="Humanoids"
-- One seat and two Humanoids, both the server's: the first sits on it, leaves or is thrown off by Disabled, and the second comes by touch or by
-- Sit(). What the seat and both Humanoids say at once, after the next two steps and later, and how long after somebody left the seat it
-- takes nobody by touch. A case has its own seat and its own two Humanoids. The second one's head turns, as a body that sleeps touches
-- nothing, and it touches the seat with a part five studs before it, so the two bodies don't meet.
-- members: Seat.Disabled, Seat.Occupant, Seat:Sit, Humanoid.SeatPart, Humanoid.Sit
local Heartbeat = game:GetService("RunService").Heartbeat
local V = Vector3.new
local function Hold(Seconds)
	local Time = 0
	while Time < Seconds do
		Time += Heartbeat:Wait()
	end
end
local function New(Class, Values, Parent)
	local Made = Instance.new(Class)
	for Name, Value in Values do
		Made[Name] = Value
	end
	Made.Parent = Parent
	return Made
end
--- server
local RunService = game:GetService("RunService")
local Players = game:GetService("Players")
Players.CharacterAutoLoads = false
P.player()
New("Part", { Name = "Floor", Anchored = true, Size = V(2000, 1, 300), Position = V(0, -0.5, 0) }, workspace)
P.meet("ready")
Hold(1)
local function Dummy(Name, Where)
	local Made = Players:CreateHumanoidModelFromDescription(Instance.new("HumanoidDescription"), Enum.HumanoidRigType.R15)
	Made.Name, Made.Parent = Name, workspace
	Made:PivotTo(Where)
	Made.HumanoidRootPart:SetNetworkOwner(nil)
	return Made
end
local Heads, Turn = {}, 0
RunService.PreSimulation:Connect(function(Step)
	Turn += Step
	for _, Neck in Heads do
		Neck.Transform = CFrame.Angles(0, math.sin(Turn * 8) * 0.6, 0)
	end
end)
local Lane, Left, Out = -980, 0, {}
-- a seat with the first one on it (or beside it), the second one 40 studs off, and what Run says of them
local function Scene(Class, Seated, Run)
	Lane += 30
	Left += 1
	local X, Index = Lane, #Out + 1
	Out[Index] = {}
	task.spawn(function()
		local One, Two = Dummy("One", CFrame.new(X, 3.2, if Seated then 0 else -60)), Dummy("Two", CFrame.new(X, 3.2, 40))
		table.insert(Heads, Two:WaitForChild("Head"):WaitForChild("Neck"))
		local Body, Offset = Two.HumanoidRootPart, CFrame.new(0, 0, -5)
		local Part = New("Part", { Name = "Extra", Size = V(1, 1, 1), Massless = true, CanCollide = false, CFrame = Body.CFrame * Offset })
		New("Weld", { Part0 = Body, Part1 = Part, C0 = Offset }, Part)
		Part.Parent = Two
		Hold(1)
		local function Seat(At)
			return New(Class, { Name = "Chair", Anchored = true, CanCollide = false, Size = V(1, 1, 1), CFrame = At }, workspace)
		end
		local Chair = Seat(CFrame.new(X, One.HumanoidRootPart.Position.Y, 0))
		Hold(1)
		local function Come(To)
			Two:PivotTo((To or Chair).CFrame * CFrame.new(0, 0, 5))
		end
		Run(Chair, One, Two, Come, Out[Index], if Chair.Occupant == One.Humanoid then "the first sits" else "nobody sits", Seat)
		Left -= 1
	end)
end
local function Toggle(Chair)
	Chair.Disabled = true
	Chair.Disabled = false
end

-- what is there at once, after the next two steps, and later
local ACTS = {
	{ "Disabled on and off", function(Chair) Toggle(Chair) end },
	{ "Disabled on and off, the second comes", function(Chair, One, Two, Come) Toggle(Chair) Come() end },
	{ "the second comes, Disabled on and off", function(Chair, One, Two, Come) Come() Toggle(Chair) end },
	{ "Disabled on, the second comes", function(Chair, One, Two, Come) Chair.Disabled = true Come() end },
	{ "Disabled on and off, Sit(second)", function(Chair, One, Two) Toggle(Chair) Chair:Sit(Two.Humanoid) end },
	{ "Disabled on, Sit(second)", function(Chair, One, Two) Chair.Disabled = true Chair:Sit(Two.Humanoid) end },
	{ "Disabled on and off, Sit(first)", function(Chair, One) Toggle(Chair) Chair:Sit(One.Humanoid) end },
	{ "the first's Sit off, the second comes", function(Chair, One, Two, Come) One.Humanoid.Sit = false Come() end },
	{ "the first's Sit off, Sit(second)", function(Chair, One, Two) One.Humanoid.Sit = false Chair:Sit(Two.Humanoid) end },
}
for _, Case in ACTS do
	for _, Phase in { "PreSimulation", "Heartbeat" } do
		Scene("Seat", true, function(Chair, One, Two, Come, Lines, Before)
			table.insert(Lines, `{Case[1]}, in {Phase}: before, {Before}`)
			local function See(Title)
				local Welds, Of = 0, Chair.Occupant
				for _, Child in Chair:GetChildren() do
					Welds += if Child:IsA("Weld") then 1 else 0
				end
				local function Is(Model)
					return `{if Model.Humanoid.SeatPart == Chair then "SeatPart" else "none"} {Model.Humanoid.Sit}`
				end
				table.insert(Lines, `  {Title}: Occupant {if Of then Of.Parent.Name else "none"}, welds {Welds}, One {Is(One)}, Two {Is(Two)}`)
			end
			local Started, Steps = false, 0
			local After = RunService.PostSimulation:Connect(function()
				if Started and Steps < 3 then
					Steps += 1
					See(`step {Steps}`)
				end
			end)
			RunService[Phase]:Once(function()
				Started = true
				Case[2](Chair, One, Two, Come)
				See("at once")
			end)
			Hold(0.6)
			After:Disconnect()
			See("later")
		end)
	end
end

-- how long the seat takes nobody by touch
local function Next(Title, Class, Seated, Act)
	Scene(Class, Seated, function(Chair, One, Two, Come, Lines, Before, Seat)
		local At = Act(Chair, One, Two, Come, Seat) or Chair
		Hold(0.5)
		local Of = At.Occupant
		table.insert(Lines, `{Class}, {Before}, {Title}: {if Of then Of.Parent.Name .. " sits" else "nobody sits"}`)
	end)
end
for _, Class in { "Seat", "VehicleSeat" } do
	Next("the second comes", Class, false, function(Chair, One, Two, Come) Come() end)
	Next("Disabled on and off, the second comes", Class, false, function(Chair, One, Two, Come) Toggle(Chair) Come() end)
	for _, After in { 0.1, 1, 2.7, 3.3 } do
		Next(`Disabled on and off, {After} s later the second comes`, Class, true, function(Chair, One, Two, Come) Toggle(Chair) Hold(After) Come() end)
		Next(`the first's Sit off, {After} s later the second comes`, Class, true, function(Chair, One, Two, Come) One.Humanoid.Sit = false Hold(After) Come() end)
	end
	Next("the first's Sit off, 1 s later Sit(second)", Class, true, function(Chair, One, Two) One.Humanoid.Sit = false Hold(1) Chair:Sit(Two.Humanoid) end)
	Next("the first goes far away, 1 s later the second comes", Class, true, function(Chair, One, Two, Come)
		One.Humanoid.Sit = false
		Hold(0.1)
		One:PivotTo(CFrame.new(One:GetPivot().X, 3.2, -60))
		Hold(1)
		Come()
	end)
	Next("the first's Sit off, 1 s later the second comes to another seat", Class, true, function(Chair, One, Two, Come, Seat)
		One.Humanoid.Sit = false
		Hold(1)
		local Second = Seat(Chair.CFrame * CFrame.new(0, 0, 80))
		Hold(0.1)
		Come(Second)
		return Second
	end)
end
repeat Hold(0.1) until Left == 0
for _, Lines in Out do
	for _, Line in Lines do
		print(Line)
	end
end
P.meet("end")
--- client
P.player()
P.meet("ready")
P.meet("end")
