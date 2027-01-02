-- parity: loopback physics=on
-- parity-page: physics group="Assemblies"
-- Which part stays where it is when a joint places the parts of an assembly that a constraint holds to another one. "H" (3 x 1 x 3) is
-- held to "P", "R" (4 x 5 x 2, the better root) stands 10 studs beside it, and a joint wants R 7 studs above H. Each line: how far each
-- part moved since the line's last look, how far it turned, and its AssemblyRootPart. By the constraint's class, by what it leads to (an
-- anchored part, larger and smaller loose ones, a chain), by the way the joint comes or changes, by the way the constraint comes or goes
-- after the joint in the same frame, and for a character whose tool a rope holds (there only whether the part turned with the arm, as a
-- Humanoid turns the rest back by an amount that follows the frames). The server and the client each do it with parts of their own, then
-- the client looks at what the server did, also to a part that the client moves meanwhile.
-- members: BasePart.AssemblyRootPart
local RunService, Players = game:GetService("RunService"), game:GetService("Players")
local V = Vector3.new
local SMALL, HELD, MIDDLE, LARGE, HUGE = V(1, 1, 1), V(3, 1, 3), V(4, 3, 1), V(4, 5, 2), V(8, 8, 8)
local Side = if RunService:IsServer() then 0 else 1
local Spot = 0
local Folder
local function Block(Name, Size, X, Y, Anchored)
	local Made = Instance.new("Part")
	Made.Name, Made.Size, Made.Position, Made.Anchored = Name, Size, V(Spot * 60 + X, 300 + (Y or 0), Side * 100), Anchored == true
	Made.CanCollide, Made.CanTouch, Made.CanQuery = false, false, false
	Made.Parent = Folder
	return Made
end
-- (both attachments at one point halfway, but for the classes that go by a distance)
local function Hold(Kind, A, B, Off)
	local Made, A0, A1 = Instance.new(Kind), Instance.new("Attachment"), Instance.new("Attachment")
	A0.Parent, A1.Parent = A, B
	local Apart = (A.Position - B.Position).Magnitude
	if Kind == "RopeConstraint" then
		Made.Length = Apart + 1
	elseif Kind == "RodConstraint" then
		Made.Length = Apart
	elseif Kind == "SpringConstraint" then
		Made.FreeLength = Apart
	elseif Kind == "LineForce" then
		Made.Magnitude = 0
	else
		A0.WorldPosition, A1.WorldPosition = (A.Position + B.Position) / 2, (A.Position + B.Position) / 2
	end
	Made.Attachment0, Made.Attachment1, Made.Enabled, Made.Parent = A0, A1, not Off, A
	return Made
end
local function Join(A, B, Kind, C0, Into)
	local Made = Instance.new(Kind or "Weld")
	if Kind ~= "WeldConstraint" then
		Made.C0 = C0 or CFrame.new(0, 7, 0)
	end
	Made.Part0, Made.Part1, Made.Parent = A, B, Into or A
	return Made
end
local function Steps(Count)
	for _ = 1, Count do
		RunService.PostSimulation:Wait()
	end
end
local function Number(Value)
	return (string.format("%.3f", Value):gsub("^%-(0%.000)$", "%1"))
end
local function Case(Label, Run)
	Spot += 1
	Folder = Instance.new("Folder")
	Folder.Name, Folder.Parent = Label, workspace
	local Parts, At, Out = {}, {}, {}
	local function Start(...)
		Parts = { ... }
		Steps(4)
		for _, Each in Parts do
			At[Each] = Each.CFrame
		end
	end
	local function Look(Tag, Instead)
		if Instead then
			table.insert(Out, Tag .. ": " .. Instead)
			return
		end
		local Line = {}
		for _, Each in Parts do
			local Was, Now = At[Each], Each.CFrame
			local Moved, _, Angle = Now.Position - Was.Position, (Was.Rotation:Inverse() * Now.Rotation):ToAxisAngle()
			At[Each] = Now
			table.insert(Line, `{Each.Name} {if Moved.Magnitude < 0.0005 then "stays" else `{Number(Moved.X)} {Number(Moved.Y)} {Number(Moved.Z)}`}{if Angle < 0.0005 then "" else " turned " .. Number(Angle)} (root {Each.AssemblyRootPart.Name})`)
		end
		table.insert(Out, Tag .. ": " .. table.concat(Line, ", "))
	end
	Run(Start, Look)
	print(Label .. ": " .. table.concat(Out, " | "))
	Folder:Destroy()
end
local function Cases()
	for _, Kind in { "HingeConstraint", "BallSocketConstraint", "RopeConstraint", "RodConstraint", "SpringConstraint", "PrismaticConstraint", "CylindricalConstraint", "PlaneConstraint", "TorsionSpringConstraint", "AnimationConstraint", "LinearVelocity", "AngularVelocity", "AlignPosition", "AlignOrientation", "LineForce", "VectorForce", "Torque" } do
		Case(Kind, function(Start, Look)
			local P, H, R = Block("P", SMALL, 0, -5, true), Block("H", HELD, 0), Block("R", LARGE, 10)
			local Made = Hold(Kind, P, H)
			if Kind == "LinearVelocity" or Kind == "AngularVelocity" then
				Made.RelativeTo = Enum.ActuatorRelativeTo.Attachment1
			end
			Start(H, R)
			Join(H, R)
			Look("welded")
		end)
	end
	for _, Other in { { "a larger", HUGE }, { "a middling", MIDDLE }, { "a smaller", SMALL } } do
		Case(`to {Other[1]} loose part`, function(Start, Look)
			local P, H, R = Block("P", Other[2], 0, -9), Block("H", HELD, 0), Block("R", LARGE, 10)
			Hold("BallSocketConstraint", P, H)
			Start(P, H, R)
			Join(H, R)
			Look("welded")
		end)
	end
	Case("a chain, its end", function(Start, Look)
		local P, O, H, R = Block("P", SMALL, 0, 0, true), Block("O", MIDDLE, 5), Block("H", HELD, 10), Block("R", LARGE, 20)
		Hold("BallSocketConstraint", P, O)
		Hold("BallSocketConstraint", O, H)
		Start(O, H, R)
		Join(H, R)
		Look("welded")
	end)
	Case("a chain, its middle", function(Start, Look)
		local P, O, H, R = Block("P", SMALL, 0, 0, true), Block("O", MIDDLE, 5), Block("H", HELD, 10), Block("R", LARGE, 20)
		Hold("BallSocketConstraint", P, O)
		Hold("BallSocketConstraint", O, H)
		Start(O, H, R)
		Join(O, R)
		Look("welded")
	end)
	Case("R held too, to a loose part", function(Start, Look)
		local P, Q, H, R = Block("P", SMALL, 0, -5, true), Block("Q", HUGE, 10, -9), Block("H", HELD, 0), Block("R", LARGE, 10)
		Hold("BallSocketConstraint", Q, R)
		Hold("BallSocketConstraint", P, H)
		Start(Q, H, R)
		Join(H, R)
		Look("welded")
	end)
	Case("between the two alone", function(Start, Look)
		local H, R = Block("H", HELD, 0), Block("R", LARGE, 10)
		Hold("RopeConstraint", H, R)
		Start(H, R)
		Join(H, R)
		Look("welded")
	end)
	for _, Held in { true, false } do
		local function Three(Name, Run)
			Case(`{if Held then "held" else "loose"}, {Name}`, function(Start, Look)
				local P, H, R = Block("P", SMALL, 0, -5, true), Block("H", HELD, 0), Block("R", LARGE, 10)
				local Made = Hold("BallSocketConstraint", P, H, not Held)
				Start(H, R)
				Run(H, R, Look, Made, Start)
			end)
		end
		Three("Motor6D", function(H, R, Look)
			local Joint = Join(H, R, "Motor6D")
			Look("joined")
			Joint.Transform = CFrame.new(0, 2, 0)
			Look("Transform")
			Steps(1)
			Look("stepped")
			Steps(5)
			Look("later")
		end)
		Three("WeldConstraint", function(H, R, Look)
			Join(H, R, "WeldConstraint")
			Look("joined")
		end)
		Three("H is Part1", function(H, R, Look)
			local Joint = Join(R, H)
			Look("welded")
			Joint.C0 = CFrame.new(0, 9, 0)
			Look("C0")
		end)
		Three("the joint written", function(H, R, Look)
			local Joint = Join(H, R)
			Joint.C0 = CFrame.new(0, 9, 0)
			Look("welded, C0")
			Steps(5)
			Look("later")
			Joint.C1 = CFrame.new(1, 0, 0)
			Look("C1")
			Joint.Enabled = false
			R.Position += V(5, 0, 0)
			Look("off, R moved")
			Joint.Enabled = true
			Look("on")
			Joint.Part1 = nil
			R.Position += V(5, 0, 0)
			Look("no Part1, R moved")
			Joint.Part1 = R
			Look("Part1")
			Steps(5)
			Look("later")
		end)
		Three("the constraint switched", function(H, R, Look, Made)
			Made.Enabled = not Held
			local Joint = Join(H, R)
			Look("switched, welded")
			Made.Enabled = Held
			Look("switched back")
			Joint.C0 = CFrame.new(0, 9, 0)
			Look("C0")
		end)
		Three("a third part", function(H, R, Look, _, Start)
			local S = Block("S", V(5, 5, 5), 20)
			Start(H, R, S)
			Join(H, R)
			Join(R, S)
			Look("both welded")
		end)
		Three("a third part first", function(H, R, Look, _, Start)
			local S = Block("S", V(5, 5, 5), 20)
			Start(H, R, S)
			Join(R, S)
			Join(H, R)
			Look("both welded")
		end)
		Three("a model comes in", function(H, R, Look, _, Start)
			local S, Model = Block("S", V(5, 5, 5), 20), Instance.new("Model")
			Start(H, R, S)
			S.Parent, R.Parent = Model, Model
			Join(H, R, "Weld", nil, Model)
			Join(R, S, "Weld", nil, Model)
			Model.Parent = Folder
			Look("in")
		end)
		Three("H comes in", function(H, R, Look)
			H.Parent = nil
			Join(H, R)
			H.Parent = Folder
			Look("in")
		end)
		Three("turned", function(H, R, Look)
			H.CFrame *= CFrame.Angles(0.3, 1.1, -0.7)
			local Was = H.CFrame
			local Joint = Join(H, R, "Weld", CFrame.new(0.3, 5, 1) * CFrame.Angles(0.2, 0.9, 0.1))
			local First = H.CFrame == Was
			Joint.C0 = CFrame.new(0.1, 5, 2) * CFrame.Angles(0.4, 0.9, 0.1)
			Look(`to the bit {First} {H.CFrame == Was}`)
		end)
		Three("a Motor with an angle", function(H, R, Look, Made)
			local Joint = Join(H, R, "Motor")
			Joint.CurrentAngle = 0.5
			Look("angle 0.5")
			R.CFrame += V(10, 0, 0)
			Look("R moved")
			H.CFrame += V(10, 0, 0)
			Look("H moved")
			Joint.C0 = CFrame.new(0, 9, 0)
			Look("C0")
			Made.Enabled = false
			Look("off")
			Joint.C0 = CFrame.new(0, 7, 0)
			Look("C0 again")
		end)
	end
	-- (in one frame after the weld, with nothing read between; the ropes are far from taut)
	local function After(Name, Chained, Before, Run)
		Case(`after the weld, {Name}`, function(Start, Look)
			local P, H, R = Block("P", SMALL, 0, -5, true), Block("H", HELD, 0), Block("R", LARGE, 10)
			local O = if Chained then Block("O", MIDDLE, -5) else nil
			if O then
				Hold("RopeConstraint", O, H).Length = 1000
			end
			local Made = Hold("RopeConstraint", P, O or H)
			Made.Length = 1000
			Before(Made, P)
			Start(H, R)
			local Joint = Join(H, R)
			Run(Made, P, O or H)
			Look("then")
			Steps(5)
			Look("later")
			Joint.C0 = CFrame.new(0, 9, 0)
			Look("C0")
		end)
	end
	local function Nothing() end
	for _, Chained in { false, true } do
		local Of = if Chained then " in a chain" else ""
		After(`Parent set{Of}`, Chained, function(Made)
			Made.Parent = nil
		end, function(Made, P)
			Made.Parent = P
		end)
		After(`Attachment1 set{Of}`, Chained, function(Made)
			Made.Attachment1 = nil
		end, function(Made, _, H)
			Made.Attachment1 = H:FindFirstChildOfClass("Attachment")
		end)
		After(`Enabled set{Of}`, Chained, function(Made)
			Made.Enabled = false
		end, function(Made)
			Made.Enabled = true
		end)
		After(`destroyed{Of}`, Chained, Nothing, function(Made)
			Made:Destroy()
		end)
		After(`Parent nil{Of}`, Chained, Nothing, function(Made)
			Made.Parent = nil
		end)
		After(`Attachment1 nil{Of}`, Chained, Nothing, function(Made)
			Made.Attachment1 = nil
		end)
		After(`disabled{Of}`, Chained, Nothing, function(Made)
			Made.Enabled = false
		end)
		After(`its attachment destroyed{Of}`, Chained, Nothing, function(Made)
			Made.Attachment1:Destroy()
		end)
		After(`P destroyed{Of}`, Chained, Nothing, function(_, P)
			P:Destroy()
		end)
	end
	After("P let go", false, Nothing, function(_, P)
		P.Anchored = false
	end)
	After("P anchored", false, function(_, P)
		P.Anchored = false
	end, function(_, P)
		P.Anchored = true
	end)
	-- (a rig of bricks with its arm turned by a Motor6D, a handle in its hand; a Humanoid keeps it upright)
	for _, Kind in { "a rig", "a character" } do
		for _, To in { "nothing", "an anchored part", "a larger loose part", "a smaller loose part" } do
			Case(`{Kind}, its handle on a rope to {To}`, function(Start, Look)
				local Model = Instance.new("Model")
				Model.Parent = Folder
				local function Limb(Name, Size, X, Y, On, Joint, C0, C1)
					local Made = Block(Name, Size, X, Y)
					Made.Parent = Model
					if On then
						local Motor = Instance.new("Motor6D")
						Motor.Name, Motor.C0, Motor.C1, Motor.Part0, Motor.Part1, Motor.Parent = Joint, C0, C1, On, Made, On
						return Made, Motor
					end
					return Made
				end
				local Root = Limb("HumanoidRootPart", V(2, 2, 1), 0, 0)
				local Torso = Limb("Torso", V(2, 2, 1), 0, 0, Root, "RootJoint", CFrame.identity, CFrame.identity)
				Limb("Head", V(2, 1, 1), 0, 1.5, Torso, "Neck", CFrame.new(0, 1, 0), CFrame.new(0, -0.5, 0))
				local Arm, Shoulder = Limb("Right Arm", V(1, 2, 1), 1.5, 0, Torso, "Right Shoulder", CFrame.new(1, 0.5, 0), CFrame.new(-0.5, 0.5, 0))
				local Handle = Limb("Handle", V(1, 1, 2), 1.5, -1.5)
				Join(Arm, Handle, "Weld", CFrame.new(0, -1.5, 0))
				Model.PrimaryPart = Root
				if Kind == "a character" then
					local Humanoid = Instance.new("Humanoid")
					Humanoid.RequiresNeck = false
					Humanoid.Parent = Model
				end
				if To ~= "nothing" then
					Hold("RopeConstraint", Block("P", if To == "a larger loose part" then HUGE else SMALL, 1.5, -12, To == "an anchored part"), Handle)
				end
				Start(Root, Handle)
				Shoulder.Transform = CFrame.Angles(1, 0, 0)
				Steps(1)
				if Kind == "a character" then
					local _, Turned = Root.CFrame:ToAxisAngle()
					Look("arm turned", `the root part turned {Turned > 0.2} (root {Root.AssemblyRootPart.Name})`)
					return
				end
				Look("arm turned")
				Steps(5)
				Look("later")
				Shoulder.Transform = CFrame.identity
				Steps(1)
				Look("arm back")
			end)
		end
	end
end
Players.CharacterAutoLoads = false
workspace.Gravity = 0
--- server
Cases()
Folder = workspace
Spot = 0
local Seen = {}
for _, Kind in { "HingeConstraint", "AlignPosition" } do
	Spot += 1
	local P, H, R = Block("P" .. Kind, SMALL, 0, -5, true), Block("H" .. Kind, HELD, 0), Block("R" .. Kind, LARGE, 10)
	P.Position += V(0, 200, 0)
	H.Position += V(0, 200, 0)
	R.Position += V(0, 200, 0)
	local Made = Hold(Kind, P, H)
	if Kind == "AlignPosition" then
		Made.MaxForce, Made.ForceLimitMode = 0, Enum.ForceLimitMode.Magnitude
	end
	table.insert(Seen, { H, R })
end
P.meet("made")
P.meet("looked")
for _, Pair in Seen do
	Join(Pair[1], Pair[2])
end
P.meet("welded")
P.meet("seen")
-- (R is the client's and moves along Z all the while; H is on a slack rope)
local function Sideways(H, R, Count)
	local From, Off = H.Position, false
	for _ = 1, Count do
		RunService.Heartbeat:Wait()
		local Moved = H.Position - From
		Off = Off or math.abs(Moved.X) + math.abs(Moved.Y) > 1
	end
	local Ends = H.CFrame:PointToObjectSpace(R.Position)
	return `H leaves its place sideways {Off}, R ends {Number(Ends.X)} {Number(Ends.Y)} {Number(Ends.Z)} from it`
end
Spot += 1
local Pin, H, R = Block("PMoving", SMALL, 0, -5, true), Block("HMoving", HELD, 0), Block("RMoving", LARGE, 10)
Hold("RopeConstraint", Pin, H).Length = 1000
H:SetNetworkOwner(nil)
R:SetNetworkOwner(Players:GetPlayers()[1])
P.meet("moving")
P.meet("moves")
task.wait(0.5)
local Moves = R.Position.Z > 1
Join(H, R)
print(`the client's R, which moves {Moves}: {Sideways(H, R, 60)}`)
P.meet("done")
--- client
Cases()
P.meet("made")
local At = {}
for _, Name in { "HHingeConstraint", "RHingeConstraint", "HAlignPosition", "RAlignPosition" } do
	At[Name] = workspace:WaitForChild(Name).Position
end
P.meet("looked")
P.meet("welded")
task.wait(0.5)
for _, Kind in { "HingeConstraint", "AlignPosition" } do
	local H, R = workspace["H" .. Kind], workspace["R" .. Kind]
	local A, B = H.Position - At[H.Name], R.Position - At[R.Name]
	print(`the server's, {Kind}: H {Number(A.X)} {Number(A.Y)} {Number(A.Z)}, R {Number(B.X)} {Number(B.Y)} {Number(B.Z)}, root {string.sub(R.AssemblyRootPart.Name, 1, 1)}`)
end
P.meet("seen")
P.meet("moving")
local H, R = workspace:WaitForChild("HMoving"), workspace:WaitForChild("RMoving")
task.wait(0.5)
R.AssemblyLinearVelocity = V(0, 0, 10)
P.meet("moves")
while H.AssemblyRootPart ~= R.AssemblyRootPart and not R:FindFirstChildWhichIsA("Weld") and not H:FindFirstChildWhichIsA("Weld") do
	RunService.Heartbeat:Wait()
end
task.wait(1)
local Ends = H.CFrame:PointToObjectSpace(R.Position)
print(`its own R, moving: R ends {Number(Ends.X)} {Number(Ends.Y)} {Number(Ends.Z)} from H`)
P.meet("done")
