-- parity: loopback physics=on clients=2 seconds=60
-- parity-page: networking group="Replication"
-- Two loose parts of the first player's, a mover and a sensor, given to that player in either order. The first player's client moves the
-- mover into the sensor. Then the server holds the mover still by a weld to an anchored part in a Camera it made, which no client gets, and
-- gives the sensor to the second player, in one frame or one after the other, either first, while the two parts stay in each other. Last
-- the second player's client moves the sensor away, while the mover is held or after it is loose again. Each line has Touched and
-- TouchEnded of the sensor on the server, by what was done last.
-- members: BasePart.Touched, BasePart.TouchEnded
local Heartbeat = game:GetService("RunService").Heartbeat
local V = Vector3.new
local function Hold(Seconds)
	local Time = 0
	while Time < Seconds do
		Time += Heartbeat:Wait()
	end
end
-- { the part given last, what the server does, whether the mover is loose again before the sensor goes }
local CASES = {}
for _, Last in { "mover", "sensor" } do
	for _, Does in { "held, given", "given, held", "both at once" } do
		for _, Free in { false, true } do
			table.insert(CASES, { Last, Does, Free })
		end
	end
end
--- server
local Players = game:GetService("Players")
Players.CharacterAutoLoads = false
local Both = P.players()
local One, Two = Both[1], Both[2]
workspace.Gravity = 0
P.meet("ready")
-- (the windows run smoothly by then)
Hold(8)
local Movers, Sensors, Heard, Boxes, Lines = {}, {}, {}, {}, table.create(#CASES, "")
for Index, Case in CASES do
	local At = V((Index - 1) % 6 * 12, 40, if Index > 6 then 12 else 0)
	local Mover, Sensor = Instance.new("Part"), Instance.new("Part")
	Sensor.Name, Sensor.Size, Sensor.Position, Sensor.CanCollide, Sensor.Parent = "Sensor" .. Index, V(4, 4, 4), At, false, workspace
	Mover.Name, Mover.Size, Mover.Position, Mover.CanCollide, Mover.Parent = "Mover" .. Index, V(2, 2, 2), At + V(0, 6, 0), false, workspace
	Movers[Index], Sensors[Index], Heard[Index] = Mover, Sensor, {}
	for _, Event in { "Touched", "TouchEnded" } do
		Sensor[Event]:Connect(function(Hit)
			if Hit == Mover then
				table.insert(Heard[Index], Event)
			end
		end)
	end
end
-- (what a client hears is at the server a moment later)
local function Note(Step)
	Hold(1)
	for Index in CASES do
		if Heard[Index][1] then
			Lines[Index] ..= `; {Step} {table.concat(Heard[Index], " ")}`
			table.clear(Heard[Index])
		end
	end
end
for _, Last in { false, true } do
	for Index, Case in CASES do
		local Part = if (Case[1] == "mover") == Last then Movers[Index] else Sensors[Index]
		Part:SetNetworkOwner(One)
	end
	Hold(1)
end
P.meet("made")
P.meet("in")
Note("in")
for At = 1, 2 do
	for Index, Case in CASES do
		local Step = if Case[2] == "both at once" then (if At == 1 then "held given" else "") else Case[2]:split(", ")[At]
		if Step:find("held") then
			local Box, Other, Weld = Instance.new("Camera"), Instance.new("Part"), Instance.new("Weld")
			Other.Size, Other.CanCollide, Other.CanTouch, Other.Anchored, Other.CFrame = V(1, 1, 1), false, false, true, Movers[Index].CFrame
			Weld.Part0, Weld.Part1, Weld.Parent, Other.Parent, Box.Parent = Other, Movers[Index], Box, Box, workspace
			Boxes[Index] = Box
		end
		if Step:find("given") then
			Sensors[Index]:SetNetworkOwner(Two)
		end
	end
	Note(if At == 1 then "first" else "second")
end
for Index, Case in CASES do
	if Case[3] then
		Boxes[Index]:Destroy()
		Movers[Index]:SetNetworkOwner(One)
	end
end
Note("let go")
P.meet("over")
P.meet("out")
Note("out")
for Index, Case in CASES do
	print(`{Case[1]} given last, {Case[2]}, {if Case[3] then "loose again" else "held"} as the sensor goes{Lines[Index]}`)
end
P.meet("end")
--- client
P.players()
P.meet("ready")
P.meet("made")
-- Moves every case's part of that name up or down by By (written every frame: a part does not always move at the first write)
local function Go(Name, By)
	local Parts, Ends = {}, {}
	for Index in CASES do
		Parts[Index] = workspace:WaitForChild(Name .. Index)
		Ends[Index] = Parts[Index].Position.Y + By
	end
	while next(Parts) do
		Heartbeat:Wait()
		for Index, Part in Parts do
			local There = (Part.Position.Y - Ends[Index]) * math.sign(By) >= 0
			Part.AssemblyLinearVelocity = V(0, if There then 0 else 20 * math.sign(By), 0)
			if There then
				Parts[Index] = nil
			end
		end
	end
end
if P.client == 1 then
	Go("Mover", -6)
end
P.meet("in")
P.meet("over")
if P.client == 2 then
	Go("Sensor", -9)
end
P.meet("out")
P.meet("end")
