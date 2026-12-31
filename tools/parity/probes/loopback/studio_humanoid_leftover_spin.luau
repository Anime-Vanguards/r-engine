-- parity: loopback physics=on project=stepping-fixed
-- parity-page: physics group="Humanoids"
-- The small spin a rig is left with as it hits the floor, which no script gives it, and what each tick leaves of it. Rigs built like
-- those of studio_leg_correction (one leg longer, its joints at the tops of the legs; a floor of Plastic) and studio_scaling_metadata
-- (both legs longer; no attachments; an OriginalSize and an OriginalPosition that aren't the part's and the attachment's own; a floor of
-- Concrete) drop to the floor and bounce as they get their scale values; two twins get none and stand. Two more get their BodyHeightScale
-- changed three times after that, at the frames those probes do it (the first change comes before the first bounce of the one, and after it
-- of the other). Those probes read right after such a write, before the next tick, so this one does too, at each of the six: how tall the
-- root is by then, whether the write has moved the legs, whether the rig turns and whether its legs are where they were at first. Apart
-- from that it prints whether the rig bounces after a change and what a tick leaves of its turn from there on in the air; and from the end
-- of a tick, at some of those probes' samples (studio_leg_correction counts its frames from the scale values too,
-- studio_scaling_metadata's are 7 more) and in the frames around the last change, whether it turns, how high its root is and whether its
-- legs are where they were. Both sides build and simulate their own eight.
-- What differs between sessions, with the frames things fall in, isn't printed: how big a bounce's spin is, which way a later one goes,
-- the root's height below 0.1 studs and a leg's place by up to 0.000024. The root goes up from 0.92 after the last change, by that much
-- faster or slower: at frame 42, 4 to 8 ticks after that change, Studio's is 0.951 to 1.001 high, at frame 43, 8 to 12 ticks after it,
-- 0.960 to 1.001 in twelve sessions and below 0.955 in another. r-engine's is 0.950 at both, so the limits there take in both, and frame 49,
-- 32 to 36 ticks after it, tells the two apart: 0.997 to 1.002 and 0.950.
-- A sample is the first end of a frame from its tick on, those after the last change counted from the tick at which that one came. One
-- that comes over four ticks late, or on the wrong side of a write, or is the sample before it once more, is "missing"; so is what
-- comes right after a write over four ticks late.
-- With Fixed stepping (a tick is always 1/240 s); a part that flies on at 240 studs/s counts the ticks.
-- members: BasePart.AssemblyAngularVelocity, Humanoid.AutomaticScalingEnabled
local RunService = game:GetService("RunService")
local OnServer = RunService:IsServer()
local V = Vector3.new
if OnServer then
	game:GetService("Players").CharacterAutoLoads = false
end
local Rigs = {}
-- Attached: "tops" (of the legs), "centers" or none; LeftLonger, RightLonger: by how much a lower leg is
-- More: Concrete (the floor), WrongOriginals, Heights ({ frame, BodyHeightScale }, counted from the scale values; true where the bounce is
-- so low that a session's frames can miss it) and Samples ({ frame, low, high }: when to look at it, and whether its root is between those
-- there)
local function Rig(Name, Attached, LeftLonger, RightLonger, Scaled, More)
	local Middle = V(#Rigs * 24, 35, if OnServer then 0 else 60)
	local Floor = Instance.new("Part")
	Floor.Anchored, Floor.Size, Floor.Position = true, V(22, 1, 22), Middle - V(0, 3.5, 0)
	if More.Concrete then
		Floor.Material, Floor.Size, Floor.Position = Enum.Material.Concrete, V(20, 2, 20), Middle - V(0, 4, 0)
	end
	Floor.Parent = workspace
	local Model = Instance.new("Model")
	local function Limb(Label, Size, Offset, Parent, Joint)
		local Part = Instance.new("Part")
		Part.Name, Part.Size, Part.Position, Part.Parent = Label, Size, Middle + Offset, Model
		Part.CanCollide = Label == "LowerTorso" or Label == "UpperTorso" or Label == "Head"
		if Parent then
			local Leg = Joint:find("Hip") or Joint:find("Knee") or Joint:find("Ankle")
			local Motor = Instance.new("Motor6D")
			Motor.Name, Motor.Part0, Motor.Part1 = Joint, Parent, Part
			Motor.C1 = CFrame.new(0, if Attached == "tops" and Leg then Size.Y / 2 else 0, 0)
			Motor.C0 = Parent.CFrame:ToObjectSpace(Part.CFrame * Motor.C1)
			Motor.Parent = Parent
			if Attached then
				for Holder, Place in { [Parent] = Motor.C0, [Part] = Motor.C1 } do
					local Attachment = Instance.new("Attachment")
					Attachment.Name, Attachment.CFrame, Attachment.Parent = `{Joint}RigAttachment`, Place, Holder
				end
			end
		end
		return Part
	end
	local Root = Limb("HumanoidRootPart", V(2, 2, 1), Vector3.zero)
	Root.RootPriority = 127
	local Lower = Limb("LowerTorso", V(2, 0.6, 1), V(0, -0.7, 0), Root, "Root")
	local Upper = Limb("UpperTorso", V(2, 1.4, 1), V(0, 0.3, 0), Lower, "Waist")
	Limb("Head", V(2, 1, 1), V(0, 1.5, 0), Upper, "Neck")
	for _, Side in { "Left", "Right" } do
		local X, Extra = if Side == "Left" then -1 else 1, if Side == "Left" then LeftLonger else RightLonger
		local Arm = Limb(`{Side}UpperArm`, V(1, 0.9, 1), V(X * 1.5, 0.55, 0), Upper, `{Side}Shoulder`)
		local Fore = Limb(`{Side}LowerArm`, V(1, 0.8, 1), V(X * 1.5, -0.3, 0), Arm, `{Side}Elbow`)
		Limb(`{Side}Hand`, V(1, 0.3, 1), V(X * 1.5, -0.85, 0), Fore, `{Side}Wrist`)
		local Thigh = Limb(`{Side}UpperLeg`, V(1, 0.85, 1), V(X * 0.5, -1.425, 0), Lower, `{Side}Hip`)
		local Shin = Limb(`{Side}LowerLeg`, V(1, 0.85 + Extra, 1), V(X * 0.5, -2.275 - Extra / 2, 0), Thigh, `{Side}Knee`)
		Limb(`{Side}Foot`, V(1, 0.3, 1), V(X * 0.5, -2.85 - Extra, 0), Shin, `{Side}Ankle`)
	end
	for _, Of in if More.WrongOriginals then Model:GetDescendants() else {} do
		if Of:IsA("BasePart") or Of:IsA("Attachment") then
			local Original = Instance.new("Vector3Value")
			Original.Name = if Of:IsA("Attachment") then "OriginalPosition" else "OriginalSize"
			Original.Value = if Of:IsA("Attachment") then Of.Position + V(0, if Of.Parent == Root then 0.2 else 0, 0) else Of.Size * (if Of.Name == "LeftLowerLeg" then 1.25 else 1)
			Original.Parent = Of
		end
	end
	local Humanoid = Instance.new("Humanoid")
	Humanoid.RigType, Humanoid.HipHeight = Enum.HumanoidRigType.R15, 2
	Model.PrimaryPart, Humanoid.Parent, Model.Parent = Root, Model, workspace
	if OnServer then
		Root:SetNetworkOwner(nil)
	end
	local Legs = {}
	for _, Part in Model:GetChildren() do
		if Part.Name:find("Leg") or Part.Name:find("Foot") or Part == Lower then
			Legs[Part] = Root.CFrame:PointToObjectSpace(Part.Position)
		end
	end
	table.insert(Rigs, { Name = Name, Root = Root, Humanoid = Humanoid, Scaled = Scaled, Spins = {}, Written = {}, Heights = More.Heights, Samples = More.Samples, Legs = Legs, Floor = Middle.Y - 3 })
end
Rig("one leg longer", "tops", 0, 0.4, true, {})
Rig("both legs longer", "tops", 0.8, 0.8, true, { Concrete = true })
Rig("no attachments", nil, 0, 0, true, { Concrete = true })
Rig("wrong original values", "centers", 0, 0, true, { Concrete = true, WrongOriginals = true })
Rig("one leg longer, no scale values", "tops", 0, 0.4, false, {})
Rig("no attachments, no scale values", nil, 0, 0, false, { Concrete = true })
Rig("one leg longer, other heights", "tops", 0, 0.4, true, { Heights = { { 6, 0.75 }, { 12, 1.5 }, { 18, 1 } }, Samples = { { 12, 1.2, 1.45 }, { 18, 1.1, 1.3 }, { 20, 1.05, 1.25 } } })
Rig("wrong original values, other heights", "centers", 0, 0, true, {
	Concrete = true, WrongOriginals = true, Heights = { { 11, 1.5, true }, { 27, 0.75 }, { 41, 1 } }, Samples = { { 40, 0.9, 0.95 }, { 41, 0.9, 0.95 }, { 42, 0.94, 1.01 }, { 43, 0.94, 1.01 }, { 49, 0.97, 1.01 } },
})
-- (wait for 60 short frames: the first ones of a session are long)
local Even = 0
while Even < 60 do
	Even = if RunService.PostSimulation:Wait() < 0.03 then Even + 1 else 0
end
local Clock = Instance.new("Part")
Clock.CanCollide, Clock.Position, Clock.Parent = false, V(0, 3000, if OnServer then 0 else 60), workspace
RunService.PreSimulation:Wait()
Clock.CFrame, Clock.AssemblyLinearVelocity = CFrame.new(0, 3000, Clock.Position.Z), V(240, 0, 0)
for _, Rig in Rigs do
	Rig.Before = Rig.Root.AssemblyAngularVelocity.Y
	for _, Name in if Rig.Scaled then { "BodyHeightScale", "BodyWidthScale", "BodyDepthScale", "HeadScale" } else {} do
		local Scale = Instance.new("NumberValue")
		Scale.Name, Scale.Value, Scale.Parent = Name, 1, Rig.Humanoid
	end
end
-- (how far a leg is at most from where Places has it, seen from the root)
local function Off(Rig, Places)
	local Most = 0
	for Part, Place in Places do
		Most = math.max(Most, (Rig.Root.CFrame:PointToObjectSpace(Part.Position) - Place).Magnitude)
	end
	return Most
end
-- (a frame of those probes is four ticks; what they do in one comes before the first tick that starts in it)
RunService.PreSimulation:Connect(function()
	for _, Rig in Rigs do
		local Next = Rig.Heights and Rig.Heights[(Rig.Changed or 0) + 1]
		if Next and math.round(Clock.Position.X) >= Next[1] * 4 then
			Rig.Changed = (Rig.Changed or 0) + 1
			local Before = {}
			for Part in Rig.Legs do
				Before[Part] = Rig.Root.CFrame:PointToObjectSpace(Part.Position)
			end
			Rig.Humanoid.BodyHeightScale.Value = Next[2]
			table.insert(Rig.Written, { Rig.Root.Size.Y, Off(Rig, Before), Rig.Root.AssemblyAngularVelocity.Y, Off(Rig, Rig.Legs), math.round(Clock.Position.X) })
		end
	end
end)
local Ticks = 0
repeat
	RunService.PostSimulation:Wait()
	if math.round(Clock.Position.X) == Ticks then
		continue
	end
	Ticks = math.round(Clock.Position.X)
	for _, Rig in Rigs do
		table.insert(Rig.Spins, { Ticks, Rig.Root.AssemblyAngularVelocity.Y, Rig.Humanoid:GetState().Name, Rig.Root.AssemblyLinearVelocity.Y, Rig.Root.Position.Y - Rig.Floor, Off(Rig, Rig.Legs), Rig.Changed or 0 })
	end
until Ticks >= 260
-- The two whose height changes: right after each write, the bounce after it, and the samples
local function Later(Rig)
	for Change, Height in Rig.Heights do
		local Tall, Moved, Spin, Away, Tick = table.unpack(Rig.Written[Change])
		local Text = string.format("%s, right after the write of height %g at frame %d", Rig.Name, Height[2], Height[1])
		if Tick > Height[1] * 4 + 4 then
			print(Text .. ": missing")
			continue
		end
		print(string.format("%s: its root is %g tall", Text, Tall))
		print(string.format("%s: the write has moved its legs by less than 0.000001: %s", Text, tostring(Moved < 0.000001)))
		print(string.format("%s: its legs have moved less than 0.00003 in all: %s", Text, tostring(Away < 0.00003)))
		print(string.format("%s: it turns by more than 3e-8 rad/s: %s", Text, tostring(math.abs(Spin) > 3e-8)))
	end
	local Fall = workspace.Gravity / 240
	-- (in the air a frame's end from the one before: only gravity has changed how fast it falls)
	local function InAir(At)
		local Now, Before = Rig.Spins[At], Rig.Spins[At - 1]
		return Before and math.abs(Now[4] - Before[4] + Fall * (Now[1] - Before[1])) < 0.01
	end
	for Change, Height in Rig.Heights do
		if Height[3] then
			continue
		end
		-- (it has fallen since, then goes up, within 40 ticks of the write: a small rocking on the floor after that is no bounce; the first
		-- end of a frame since it left the floor, and the last one in the air after that with more than 1e-7 rad/s left)
		local Fell, Bounced, First, Last
		for At, Now in Rig.Spins do
			if not Bounced and Now[1] > Rig.Written[Change][5] + 40 then
				break
			end
			Fell = Fell or Now[7] == Change and Now[4] < -1
			Bounced = Bounced or Fell and Now[7] == Change and Now[4] > 1
			local Up = Bounced and InAir(At) and (First or Rig.Spins[At - 1][4] > 1)
			if Up then
				First = First or Rig.Spins[At - 1]
			end
			if First and not Up or Up and math.abs(Now[2]) < 1e-7 or Bounced and Now[7] ~= Change and not First then
				break
			end
			Last = if Up then Now else nil
		end
		print(string.format("%s, height %g from frame %d on: %s", Rig.Name, Height[2], Height[1], if not Bounced then "it doesn't bounce"
			elseif Last then string.format("bounces, and in the air a tick leaves %.3f of its turn", math.max(Last[2] / First[2], 0) ^ (1 / (Last[1] - First[1])))
			elseif not First then "bounces, too short in the air to see" else "bounces, too little turn to see"))
	end
	local Changes, Taken = #Rig.Heights, nil
	for _, Sample in Rig.Samples do
		local Frame, Low, Most = table.unpack(Sample)
		local Since = Frame - Rig.Heights[Changes][1]
		local Tick = if Since > 0 then Rig.Written[Changes][5] + Since * 4 else Frame * 4
		local At, Written = 1, 0
		while Rig.Spins[At][1] < Tick do
			At += 1
		end
		for _, Height in Rig.Heights do
			Written += if Height[1] < Frame then 1 else 0
		end
		-- (still before a write of that frame)
		local Seen, Before = Rig.Spins[At], Taken
		Taken = Seen
		if Seen[1] > Tick + 4 or Seen[7] ~= Written or Seen == Before then
			print(string.format("%s, frame %d: missing", Rig.Name, Frame))
			continue
		end
		-- (in the air, how high it was at the tick itself)
		local Ticks = if InAir(At) then Seen[1] - Tick else 0
		local High = Seen[5] - (Ticks * Seen[4] + Fall * Ticks * (Ticks - 1) / 2) / 240
		print(string.format("%s, frame %d: it turns by more than 3e-8 rad/s: %s", Rig.Name, Frame, tostring(math.abs(Seen[2]) > 3e-8)))
		print(string.format("%s, frame %d: its root is %s", Rig.Name, Frame, string.format("%g to %g high: %s", Low, Most, tostring(High > Low and High < Most))))
		print(string.format("%s, frame %d: its legs have moved less than 0.00003: %s", Rig.Name, Frame, tostring(Seen[6] < 0.00003)))
	end
	local Turns = false
	for _, Spin in Rig.Spins do
		Turns = Turns or Spin[1] >= 200 and math.abs(Spin[2]) > 1e-6
	end
	print(string.format("%s: still turns a little as it rests on the floor: %s", Rig.Name, tostring(Turns)))
end
for _, Rig in Rigs do
	if Rig.Heights then
		Later(Rig)
		continue
	end
	-- (from the first frame that shows it, for as long as it only gets less; float32 keeps 1e-9 rad/s of it well)
	local First, Last, Hit
	local Tick, Fall = 0, 0
	for _, Spin in Rig.Spins do
		-- it hits the floor in the first frame that leaves it less of its fall than gravity would
		if not Hit and Fall < -5 and Spin[4] - Fall + workspace.Gravity / 240 * (Spin[1] - Tick) > 1 then
			Hit = Spin
		end
		Tick, Fall = Spin[1], Spin[4]
	end
	for _, Spin in Rig.Spins do
		local Before = Last or First
		if not Before then
			First = if math.abs(Spin[2]) > 1e-9 then Spin else nil
		elseif math.abs(Spin[2]) < 1e-9 or Spin[2] / Before[2] <= 0 or Spin[2] / Before[2] >= 1 then
			break
		else
			Last = Spin
		end
	end
	print(string.format("%s: turned before: %s, falls and hits the floor: %s, turns: %s (%s)", Rig.Name, tostring(Rig.Before ~= 0), tostring(Hit ~= nil),
		if not First then "false" elseif First == Hit then "from that frame on" else "from another frame on", (First or Rig.Spins[#Rig.Spins])[3]))
	if First then
		print(string.format("%s: a tick leaves %s of that turn", Rig.Name,
			if Last then string.format("%.3f", (Last[2] / First[2]) ^ (1 / (Last[1] - First[1]))) else "too little to see"))
		print(string.format("%s: that turn goes to the %s", Rig.Name, if First[2] > 0 then "left" else "right"))
	end
end
--- server
P.meet("over")
--- client
P.meet("over")
