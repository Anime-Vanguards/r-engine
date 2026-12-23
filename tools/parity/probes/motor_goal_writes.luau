-- parity: physics=on
-- A legacy Motor's numbers: how near a write is to the value it has when it changes nothing, for DesiredAngle, CurrentAngle and
-- MaxVelocity of a Motor and a Motor6D (found by halving, from eleven values, up and down), which writes say Changed, what a clone
-- takes, and where eight motors come to rest. Nothing here depends on how many frames a turn takes.
-- members: Motor.DesiredAngle, Motor.CurrentAngle, Motor.MaxVelocity
local function Num(X)
	return if X ~= X then "nan" else string.format("%.9g", X)
end

local Bases = { 0, 0.1, 0.5, 1, 2, 3.5, 10, 100, -0.5, -1, -4 }
for _, Class in { "Motor", "Motor6D" } do
	for _, Name in { "DesiredAngle", "CurrentAngle", "MaxVelocity" } do
		for _, Base in Bases do
			local Line = {}
			for _, Sign in { 1, -1 } do
				local function Taken(By)
					local M = Instance.new(Class)
					M[Name] = Base + 1000
					M[Name] = Base
					local Before = M[Name]
					M[Name] = Base + Sign * By
					return M[Name] ~= Before
				end
				local Low, High = 0, 64
				for _ = 1, 48 do
					local Middle = (Low + High) / 2
					if Taken(Middle) then
						High = Middle
					else
						Low = Middle
					end
				end
				table.insert(Line, Num(Low) .. " " .. Num(High))
			end
			print(Class, Name, Base, table.concat(Line, " | "))
		end
	end
end

for _, Home in { false, true } do
	local M = Instance.new("Motor")
	M.Parent = if Home then workspace else nil
	local Fired = {}
	M.Changed:Connect(function(Property) table.insert(Fired, Property) end)
	for _, Value in { 0.01, 0.02, 0.03, 0.04, 0.05, 1, 1.01, 1.03, 1.05, 1.07, 1.09, 0.95, 0 / 0, 0, math.huge, -math.huge, 1 } do
		M.DesiredAngle = Value
		task.wait()
		table.insert(Fired, `[{Num(M.DesiredAngle)}]`)
	end
	M:SetDesiredAngle(1.01)
	table.insert(Fired, Num(M.DesiredAngle))
	M:SetDesiredAngle(1.5)
	table.insert(Fired, Num(M.DesiredAngle))
	print(if Home then "writes in the world" else "writes", table.concat(Fired, " "))
	M:Destroy()
end

local M = Instance.new("Motor6D")
M.DesiredAngle, M.CurrentAngle, M.MaxVelocity = 1, 0.5, 0.1
M.DesiredAngle = 1.01
local Copy = M:Clone()
print("clone", Num(M.DesiredAngle), Num(Copy.DesiredAngle), Num(Copy.CurrentAngle), Num(Copy.MaxVelocity))
Copy.DesiredAngle = 1.02
print("clone written", Num(Copy.DesiredAngle))

-- where a turn ends: the angle, and the part's cosine and sine
local function Part(Name, Anchored, At)
	local P = Instance.new("Part")
	P.Name, P.Anchored, P.CanCollide, P.Size, P.CFrame = Name, Anchored, false, Vector3.new(2, 2, 2), At
	P.Parent = workspace
	return P
end
local Turns = {
	{ 0.7, 0.05, 0.8 }, { 0, 0.07, 1.003 }, { 0.7, -0.05, 0.8 }, { 0.8, 0.05, 0.7 }, { 0.3, 0.33, 7 }, { -0.45, 0.013, 0.3 },
	{ 0.1, 0.3, 0.9 }, { 0.1, 0.3, -0.95 },
}
local Motors, Arms = {}, {}
for I, Turn in Turns do
	local At = CFrame.new(100 * I, 60, 40)
	local Fixed, Free = Part("Fixed", true, At), Part("Free", false, At * CFrame.new(0, 0, 3))
	local Joint = Instance.new("Motor")
	Joint.Part0, Joint.Part1, Joint.C0 = Fixed, Free, CFrame.new(0, 0, 3)
	Joint.Parent = Fixed
	Joint.CurrentAngle, Joint.MaxVelocity, Joint.DesiredAngle = unpack(Turn)
	Motors[I], Arms[I] = Joint, Free
end
local function Rest(Case)
	local Before, Still = "", 0
	for _ = 1, 600 do
		task.wait()
		local Now = {}
		for I, Joint in Motors do
			Now[I] = Num(Joint.CurrentAngle)
		end
		local Text = table.concat(Now, " ")
		Still = if Text == Before then Still + 1 else 0
		Before = Text
		if Still >= 20 then
			break
		end
	end
	for I, Joint in Motors do
		local _, _, _, C, S = Arms[I].CFrame:GetComponents()
		print(Case, I, Num(Joint.CurrentAngle), Num(Joint.DesiredAngle), Num(C), Num(-S))
	end
end
Rest("rest")
-- (a write near the goal leaves it at rest; a CurrentAngle turned away from it comes back)
for I, Joint in Motors do
	Joint.DesiredAngle += 0.01
	Joint.CurrentAngle += 0.2
end
Rest("back")
for I, Joint in Motors do
	Joint.DesiredAngle = I / 7
end
Rest("on")
