-- What TweenService:SmoothDamp gives for CFrames, as recorded on a server: one step from rest over several axes and angles,
-- with and without a move, over several steps and smooth times, from a turned start, with a velocity, with a speed limit, and
-- steps fed back into each other. Each line holds what went in and all twelve numbers of the frame and the velocity that came out.
-- members: TweenService:SmoothDamp
local TweenService = game:GetService("TweenService")
-- (to four decimals, a half away from zero, with no negative zero)
local function Rounded(Value)
	local Size = math.floor(math.abs(Value) * 10000 + 0.5) / 10000
	return string.format("%.9g", if Value < 0 and Size > 0 then -Size else Size)
end
local function Numbers(Value)
	if typeof(Value) ~= "CFrame" then
		return typeof(Value) .. ":" .. tostring(Value)
	end
	local Parts = { Value:GetComponents() }
	for Index, Part in Parts do
		Parts[Index] = Rounded(Part)
	end
	return table.concat(Parts, " ")
end
local function Step(Label, From, To, Velocity, SmoothTime, MaxSpeed, Delta)
	local Ok, Frame, Next = pcall(function()
		return TweenService:SmoothDamp(From, To, Velocity, SmoothTime, MaxSpeed, Delta)
	end)
	if not Ok then
		print(Label .. " error " .. tostring(Frame))
		return From, Velocity
	end
	print(Label .. " frame " .. Numbers(Frame))
	print(Label .. " velocity " .. Numbers(Next))
	return Frame, Next
end
local Axes = {
	{ "x", Vector3.xAxis },
	{ "y", Vector3.yAxis },
	{ "z", Vector3.zAxis },
	{ "diagonal", Vector3.new(1, 1, 1).Unit },
	{ "skew", Vector3.new(1, 2, 3).Unit },
}
local Still = CFrame.identity

-- the same step of a plain number: how far along a value is
for _, Delta in { 0.01, 0.05, 0.1, 0.25, 0.5, 1, 2 } do
	for _, SmoothTime in { 0.1, 0.5, 2 } do
		local Value, Velocity = TweenService:SmoothDamp(0, 1, 0, SmoothTime, nil, Delta)
		print(string.format("number dt=%g st=%g %s %s", Delta, SmoothTime, Rounded(Value), Rounded(Velocity)))
	end
end

-- a turn alone, by axis and angle
for _, Axis in Axes do
	for _, Degrees in { 5, 45, 90, 135, 179 } do
		local Target = CFrame.fromAxisAngle(Axis[2], math.rad(Degrees))
		local Label = "turn " .. Axis[1] .. " " .. Degrees
		print(Label .. " target " .. Numbers(Target))
		Step(Label, Still, Target, Still, 0.5, nil, 0.1)
	end
end
Step("turn y -90", Still, CFrame.fromAxisAngle(Vector3.yAxis, math.rad(-90)), Still, 0.5, nil, 0.1)
Step("turn y 180", Still, CFrame.fromAxisAngle(Vector3.yAxis, math.pi), Still, 0.5, nil, 0.1)

-- a move alone, and a turn with a move
Step("move", Still, CFrame.new(8, -3, 2), Still, 0.5, nil, 0.1)
for _, Position in { Vector3.new(8, 0, 0), Vector3.new(0, 3, -2), Vector3.new(100, 50, 25) } do
	for _, Axis in { Axes[2], Axes[5] } do
		local Label = string.format("both %s %g,%g,%g", Axis[1], Position.X, Position.Y, Position.Z)
		Step(Label, Still, CFrame.new(Position) * CFrame.fromAxisAngle(Axis[2], math.rad(90)), Still, 0.5, nil, 0.1)
	end
end

-- across the curve
for _, Axis in { Axes[2], Axes[5] } do
	local Target = CFrame.fromAxisAngle(Axis[2], math.rad(90))
	for _, Delta in { 0.01, 0.05, 0.25, 0.5, 1, 2 } do
		Step(string.format("time %s dt=%g", Axis[1], Delta), Still, Target, Still, 0.5, nil, Delta)
	end
	for _, SmoothTime in { 0.1, 2 } do
		Step(string.format("time %s st=%g", Axis[1], SmoothTime), Still, Target, Still, SmoothTime, nil, 0.1)
	end
end

-- from a turned and moved start
local Start = CFrame.new(1, 2, 3) * CFrame.fromAxisAngle(Vector3.xAxis, math.rad(30))
local Goal = CFrame.new(-4, 6, 1) * CFrame.fromAxisAngle(Vector3.zAxis, math.rad(70))
print("start " .. Numbers(Start))
print("goal " .. Numbers(Goal))
Step("from-start", Start, Goal, Still, 0.5, nil, 0.1)
Step("turned-start", Start.Rotation, Goal.Rotation, Still, 0.5, nil, 0.1)

-- a velocity with nothing left to cover, then with a turn to cover
local Spin = CFrame.fromAxisAngle(Vector3.yAxis, 0.5)
Step("velocity turn", Still, Still, Spin, 0.5, nil, 0.1)
Step("velocity skew", Still, Still, CFrame.fromAxisAngle(Axes[5][2], 1.2), 0.5, nil, 0.1)
Step("velocity move", Still, Still, CFrame.new(2, 0, -1), 0.5, nil, 0.1)
Step("velocity across", Still, CFrame.fromAxisAngle(Vector3.xAxis, math.rad(60)), Spin, 0.5, nil, 0.1)

-- a speed limit
for _, MaxSpeed in { 0.5, 1, 5 } do
	Step("limit turn " .. MaxSpeed, Still, CFrame.fromAxisAngle(Vector3.yAxis, math.rad(90)), Still, 0.5, MaxSpeed, 0.1)
	Step("limit both " .. MaxSpeed, Still, CFrame.new(8, 0, 0) * CFrame.fromAxisAngle(Vector3.yAxis, math.rad(90)), Still, 0.5, MaxSpeed, 0.1)
end

-- steps fed back into each other
for _, Axis in { Axes[2], Axes[5] } do
	local Target = CFrame.new(8, 0, 0) * CFrame.fromAxisAngle(Axis[2], math.rad(90))
	local Frame, Velocity = Still, Still
	for Index = 1, 8 do
		Frame, Velocity = Step("chain " .. Axis[1] .. " " .. Index, Frame, Target, Velocity, 0.5, nil, 0.1)
	end
end
print("done")
