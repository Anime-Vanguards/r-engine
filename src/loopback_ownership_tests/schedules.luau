-- Random schedules of what a script can do about who owns a body, for loopback_ownership_tests.rs, which puts its settings before this:
--   SEEDS: the schedules of this session, one after the other, each made from its seed alone
--   NOISE: whether what each schedule does to parts of its own beside it ("n1", "n2", ...) happens too
--   READS: whether the owners are read in every callback, or in every third frame's Heartbeat alone
--   SKIP: the names of the events to leave out ("e1", "e2", ..., "n1", ...), and "reads" for the owners read in every callback
--   CLIENTS: one, or two with user ids 41 and 93: the first has the character, and half of the schedules give to the second
-- It prints each schedule ("plan"), where the bodies are on each side and whose they are ("trace"), what differs from the recorded rules
-- ("rule", Model below), a body the server has back where it was before a script moved it ("back"), one that stands still though the player it
-- belongs to pushes it ("still"), and bodies that lie in two places at the end ("apart").
local Players, RunService = game:GetService("Players"), game:GetService("RunService")
local V = Vector3.new
-- (in the order they come in a frame; the remote's handler runs wherever the messages arrive)
local SLOTS = { "PreAnimation", "PreSimulation", "PostSimulation", "Heartbeat", "remote", "deferred", "touched" }
-- (and in the schedules from this seed on a simulation binding: there the players push their parts all along, and one body is held by something
-- that may put it elsewhere and comes into its client's sight or goes out of it. Those below stay what they were)
local SIGHT = 2000001
-- (which may not destroy anything or put it elsewhere in the tree)
-- (and from this one on they do little else than to hold a part, put it elsewhere and let go of it within a frame)
local QUICK = 3000001
local BOUND, BINDS = #SLOTS + 1, { "weld", "camera weld", "snap", "camera snap", "carry" }
local BUSY, REST = 14, 44
local HOLDS = { "anchor", "weld", "camera weld" }
local BUDDIES = { Near = "Buddy", Far = "FarBuddy" }
local PLACES = { Near = V(12, 0.5, 0), Far = V(3000, 0.5, 0), Buddy = V(12, 0.5, 8), FarBuddy = V(3000, 0.5, 8), Other = V(-9, 0.5, 0), OtherFar = V(-3000, 0.5, 0), Npc = V(12, 3, -10) }

local function Pick(Dice, List)
	return List[Dice:NextInteger(1, #List)]
end

-- A third of the schedules only hold, let go, give and leave to automatic ownership: what the recordings have a whole rule for.
local function Schedule(Seed)
	local Dice = Random.new(Seed)
	local Quick = Seed >= QUICK
	local Plan = { Rules = Seed % 3 == 0 and not Quick, Whose = "own", Bodies = {}, Start = {}, Events = {} }
	-- (half of the others have an NPC, which the client may write to its LocalPlayer.Character, and in some of those the server takes the
	-- player's character from them first)
	local Model = "Own"
	if Seed % 3 == 2 and not Quick then
		Plan.Whose = ({ "own", "own", "Npc", "none" })[Seed // 3 % 4 + 1]
		if Plan.Whose ~= "own" then Model = "Npc" end
	end
	-- (and in some the server takes the character with nothing in its place: no body has an owner but by what the schedule does, which does
	-- more with them)
	local Nobody = Seed % 8 == (if Quick then 5 else 6) and Plan.Whose == "own"
	local All = if Plan.Rules or Nobody or Quick then { "Near", "Far" } else { "Near", "Far", if Plan.Whose == "none" then "Npc" else "Own", Model }
	Plan.Bodies[1] = Pick(Dice, All)
	if Dice:NextNumber() < 0.3 and not Nobody then
		local Second = Pick(Dice, All)
		if Second ~= Plan.Bodies[1] then table.insert(Plan.Bodies, Second) end
	end
	-- (parts to weld them to that are as loose as they are: bigger ones, whose assembly it then is, or smaller ones)
	for Body, Buddy in BUDDIES do
		if not Plan.Rules and table.find(Plan.Bodies, Body) and Dice:NextNumber() < (if Nobody then 0.25 else 0.5) then table.insert(Plan.Bodies, Buddy) end
	end
	if Nobody then Plan.Whose = "nobody" end
	Plan.Bigger = Dice:NextNumber() < 0.5
	for _, Body in Plan.Bodies do
		Plan.Start[Body] = Pick(Dice, { "automatic", "player", "player", "server" })
	end
	local Frame = 1
	-- (many things in one frame, or in neighbouring ones)
	local function Place()
		local Roll = Dice:NextNumber()
		Frame += if Roll < (if Nobody then 0.35 else 0.6) then 0 elseif Roll < 0.85 then 1 else Dice:NextInteger(2, 3)
		return math.min(Frame, BUSY - 4), if Dice:NextNumber() < 0.75 then Dice:NextInteger(1, 4) else Dice:NextInteger(5, #SLOTS)
	end
	local Held = {}
	for Index = 1, if Quick then Dice:NextInteger(0, 2) elseif Nobody then Dice:NextInteger(5, 12) else Dice:NextInteger(3, 9) do
		local At, Slot = Place()
		local Body = Pick(Dice, Plan.Bodies)
		local Roll, Do = Dice:NextNumber(), nil
		if Roll < 0.45 then
			-- (what holds it moves it too, and stays)
			Do = if Held[Body] then Pick(Dice, if Plan.Rules then { "release", "release", "disable" } else { "release", "release", "disable", "carry" }) else Pick(Dice, if Nobody then { "anchor", unpack(HOLDS) } else HOLDS)
			if Do ~= "carry" then Held[Body] = not Held[Body] end
		elseif Roll < 0.6 and (table.find(Plan.Bodies, "Buddy") or table.find(Plan.Bodies, "FarBuddy")) then
			Do = Pick(Dice, { "link", "unlink", "rope" })
		elseif Roll < 0.7 or Plan.Rules then
			Do = Pick(Dice, { "player", "player", "server", "auto" })
		elseif Nobody then
			Do = Pick(Dice, { "CFrame", "CFrame", "Position", "PivotTo", "velocity", "out", "in" })
		elseif Roll < 0.9 then
			Do = Pick(Dice, { "CFrame", "CFrame", "Position", "PivotTo", "velocity", "root velocity", "spin", "Size" })
		elseif Body == "Own" or Body == "Npc" then
			Do = "PivotTo"
		else
			Do = Pick(Dice, { "out", "in", "WorldModel" })
		end
		table.insert(Plan.Events, { Name = `e{Index}`, Frame = At, Slot = Slot, Body = Body, Do = Do })
	end
	if Seed >= SIGHT and not Quick then
		local Body, At = Pick(Dice, Plan.Bodies), Dice:NextInteger(1, 4)
		local Doing = { Pick(Dice, if Plan.Rules then { "weld", "camera weld" } else { "weld", "camera weld", "snap", "snap", "camera snap" }) }
		for _ = 1, Dice:NextInteger(1, 3) do
			table.insert(Doing, Pick(Dice, if Plan.Rules then { "sight", "sight", "swap" } else { "sight", "sight", "swap", "carry" }))
		end
		if Dice:NextNumber() < 0.7 then table.insert(Doing, "release") end
		for Index, Do in Doing do
			table.insert(Plan.Events, { Name = `e{20 + Index}`, Frame = math.min(At, BUSY - 4), Slot = Dice:NextInteger(1, if table.find(BINDS, Do) then BOUND else #SLOTS), Body = Body, Do = Do })
			At += Pick(Dice, { 0, 1, 1, 2, 4 })
		end
	end
	if Quick then
		local Doing = { { "weld", "weld", "snap", "snap", "camera snap", "anchor" }, { "carry", "carry", "sight" }, { "release", "release", "disable" } }
		for Hold = 1, Dice:NextInteger(1, 4) do
			local Body, At, Slot = Pick(Dice, Plan.Bodies), Dice:NextInteger(1, BUSY - 4), Dice:NextInteger(1, 4)
			for Index, List in Doing do
				table.insert(Plan.Events, { Name = `e{20 + Hold * 10 + Index}`, Frame = At, Slot = Slot, Body = Body, Do = Pick(Dice, List) })
				Slot = math.min(Slot + Pick(Dice, { 0, 0, 1, 2 }), 4)
			end
		end
	end
	-- (from dice of its own, so that the schedule is the same with it and without)
	Dice = Random.new(Seed + 1000000)
	for Index = 1, Dice:NextInteger(1, 5) do
		local Event = Pick(Dice, Plan.Events)
		local At, Slot = Event.Frame, Event.Slot
		if Dice:NextNumber() < 0.6 then
			At, Slot = Dice:NextInteger(math.max(1, At - 1), At + 1), Dice:NextInteger(1, #SLOTS)
		end
		-- (anywhere among the others of its callback)
		local Among = { #Plan.Events + 1 }
		for Position, Each in Plan.Events do
			if Each.Frame == At and Each.Slot == Slot then table.insert(Among, Position) end
		end
		table.insert(Plan.Events, Pick(Dice, Among), {
			Name = `n{Index}`,
			Frame = At,
			Slot = Slot,
			Body = Pick(Dice, { "Other", "Other", "OtherFar" }),
			Do = Pick(Dice, { "player", "server", "server", "auto", "anchor", "weld", "release", "CFrame", "velocity", "read" }),
		})
	end
	if Plan.Whose == "Npc" or Plan.Whose == "none" then
		for Index = 6, 6 + Dice:NextInteger(0, 1) do
			local Name = Pick(Dice, { "Npc", "Npc", "nil" })
			table.insert(Plan.Events, { Name = `n{Index}`, Frame = Dice:NextInteger(1, 4), Slot = Dice:NextInteger(1, 4), Body = "Character", Do = Name })
		end
	end
	return Plan
end

local function Spot(Position)
	-- (without the sign of a zero)
	local function Round(Value) return math.round(Value * 1000) / 1000 + 0 end
	return string.format("%.3f,%.3f,%.3f", Round(Position.X), Round(Position.Y), Round(Position.Z))
end

-- The recorded rules for a part that is only held, let go, given and left to automatic ownership: who has it when
-- (tools/parity/probes/loopback: released_owner, given_held_owner, held_between_owner, held_briefly_owner, held_then_written).
local function Model(Owner, Manual, Home)
	local Self = { Owner = Owner, Manual = Manual, Held = false, Wait = nil :: number?, Unknown = 0 }
	-- (when one near the player that was the server's goes to them isn't recorded by the frame)
	local function Becomes()
		if Self.Owner ~= Home and Home == "player" then Self.Unknown = math.huge end
	end
	function Self.Do(What, Simulated)
		if What == "release" or What == "disable" then
			if Self.Held then
				Self.Held = false
				Becomes()
				-- (automatic ownership decides as this frame ends, or as the next one does about a part let go of after the simulation)
				Self.Wait = if Simulated then 2 else 1
			end
		elseif What == "sight" or What == "swap" and not Self.Held then
			return
		elseif table.find(HOLDS, What) or What == "swap" then
			Self.Held, Self.Manual, Self.Wait = true, false, nil
			if Self.Unknown > 0 then Self.Unknown = math.huge end
		elseif not Self.Held then
			if What == "auto" then
				if Self.Manual then
					Self.Manual, Self.Wait = false, 1
					Becomes()
				end
			else
				Self.Owner, Self.Manual, Self.Wait, Self.Unknown = What, true, nil, 0
			end
		end
	end
	function Self.FrameEnds()
		Self.Unknown = math.max(0, Self.Unknown - 1)
		if Self.Wait then
			Self.Wait -= 1
			if Self.Wait == 0 then
				if Self.Unknown > 0 then Self.Unknown = 10 end
				Self.Owner, Self.Wait = Home, nil
			end
		end
	end
	return Self
end

local function Server()
	Players.CharacterAutoLoads = false
	local Tick, Finish = Instance.new("RemoteEvent"), Instance.new("RemoteFunction")
	Tick.Name, Tick.Parent, Finish.Name, Finish.Parent = "Tick", workspace, "Finish", workspace
	while #Players:GetPlayers() < CLIENTS do task.wait() end
	local List = Players:GetPlayers()
	table.sort(List, function(A, B) return A.UserId < B.UserId end)
	local Player = List[1]
	local function Floor(X, Size)
		local Made = Instance.new("Part")
		Made.Anchored, Made.Size, Made.Position, Made.Parent = true, V(Size, 1, Size), V(X, -0.5, 0), workspace
	end
	Floor(0, 2048)
	Floor(3000, 512)
	Floor(-3000, 512)
	-- (what is destroyed stays in here: the server forgets what it frees, and a client that a Destroy is still on its way to then keeps its
	-- copy. When memory is collected decides that, so with a latency it would come and go)
	local Destroyed = {}
	local function Destroy(Thing)
		table.insert(Destroyed, Thing)
		table.move(Thing:GetDescendants(), 1, #Thing:GetDescendants(), #Destroyed + 1, Destroyed)
		Thing:Destroy()
	end
	local Root
	local Home = CFrame.new(0, 3, 0)
	local function Spawn()
		Player:LoadCharacterWithHumanoidDescriptionAsync(Instance.new("HumanoidDescription"))
		task.wait(0.4)
		Root = Player.Character.HumanoidRootPart
		Root.CFrame = Home
		task.wait(0.5)
	end
	Spawn()
	local Handlers = {}
	local Frame, Turn, Simulated, Ended = 0, 0, false, true
	local OnFrameEnd
	local function FrameEnds()
		if not Ended then
			Ended, Simulated = true, false
			if OnFrameEnd then OnFrameEnd() end
			Turn += 1
		end
	end
	local function Run(Slot)
		if Handlers.Run then Handlers.Run(Slot) end
	end
	RunService.PreAnimation:Connect(function()
		FrameEnds()
		Frame += 1
		Run(1)
	end)
	RunService.PreSimulation:Connect(function()
		Run(2)
		task.defer(Run, 6)
	end)
	RunService.PostSimulation:Connect(function() Run(3) end)
	RunService.Heartbeat:Connect(function()
		Simulated, Ended = true, false
		Run(4)
	end)
	Tick.OnServerEvent:Connect(function(From)
		if From == Player then
			FrameEnds()
			Run(5)
		end
	end)
	for Number, Seed in SEEDS do
		local Plan = Schedule(Seed)
		local Given = List[if Seed % 2 == 0 then 1 else #List]
		local Bodies, Box, Hidden, World = {}, Instance.new("Folder"), Instance.new("Camera"), Instance.new("WorldModel")
		Box.Name, Box.Parent, Hidden.Parent, World.Parent = "Bodies", workspace, workspace, workspace
		local Touched, Bound
		for _, Event in Plan.Events do
			if Event.Slot == 7 then Touched = true end
			if Event.Slot == BOUND and not Bound then Bound = RunService:BindToSimulation(function() Run(BOUND) end) end
		end
		local Clapper, Bell
		if Touched then
			-- (a part that is put against a loose one and away again, frame by frame)
			Clapper, Bell = Instance.new("Part"), Instance.new("Part")
			Clapper.Position, Clapper.Parent = V(-3000, 0.5, 40), workspace
			Bell.Anchored, Bell.CanCollide, Bell.Position, Bell.Parent = true, false, V(-3000, 20, 40), workspace
			Clapper.Touched:Connect(function(With)
				if With == Bell then Run(7) end
			end)
		end
		local Npc
		if Plan.Whose == "Npc" or Plan.Whose == "none" then
			Npc = Players:CreateHumanoidModelFromDescriptionAsync(Instance.new("HumanoidDescription"), Enum.HumanoidRigType.R15)
			Npc.Name = "Npc"
			Npc:PivotTo(CFrame.new(PLACES.Npc))
			Npc.Parent = Box
		end
		if Plan.Whose == "none" or Plan.Whose == "nobody" then
			local Theirs = Player.Character
			table.move(Theirs:GetDescendants(), 1, #Theirs:GetDescendants(), #Destroyed + 1, Destroyed)
			Player.Character = nil
			if Theirs.Parent then Destroy(Theirs) end
		end
		for _, Body in { "Near", "Far", "Buddy", "FarBuddy", "Other", "OtherFar", "Own", "Npc" } do
			local Other = string.sub(Body, 1, 5) == "Other"
			if not Other and not table.find(Plan.Bodies, Body) then continue end
			local Part = if Body == "Own" then Root elseif Body == "Npc" then Npc.HumanoidRootPart else Instance.new("Part")
			if Body ~= "Own" and Body ~= "Npc" then
				if Plan.Bigger and string.sub(Body, -5) == "Buddy" then Part.Size += V(4, 0, 0) end
				Part.Name, Part.Position, Part.Parent = Body, PLACES[Body], Box
			end
			local Post = Instance.new("Part")
			Post.Name, Post.Anchored, Post.CanCollide, Post.CanTouch, Post.Transparency = Body .. "Post", true, false, false, 1
			Post.Position, Post.Parent = Part.Position + V(0, 6, 0), Box
			if Body == "Own" or Body == "Npc" then Box:SetAttribute(Body, true) end
			local Secret = Post:Clone()
			Secret.Parent = Hidden
			Bodies[Body] = { Part = Part, Post = Post, Secret = Secret }
			local Start = Plan.Start[Body]
			if Start == "player" or Start == "server" then Part:SetNetworkOwner(if Start == "player" then Player else nil) end
		end
		local function Whose(Part)
			local Owner = Part:GetNetworkOwner()
			return if Owner == Player then "player" elseif Owner then "second" else "server"
		end
		workspace:SetAttribute("Schedule", nil)
		workspace:SetAttribute("Shove", Seed >= SIGHT or nil)
		for _ = 1, 20 do RunService.Heartbeat:Wait() end
		local function Astray(Name)
			Bodies[Name].Astray = true
			workspace:SetAttribute("Astray" .. Name, true)
		end
		-- (a client that has another character than the server gave it shows one the server moves some thousandths of a stud higher or lower)
		local function Servers(Name)
			if Name == "Npc" or Name == "Own" and Plan.Whose ~= "own" then Astray(Name) end
		end
		for Name, Start in Plan.Start do
			if Start == "server" then Servers(Name) end
		end
		-- What a script did to a body that puts its place out of the comparison
		local function Unsettled(Name, What)
			local Velocity = What == "velocity" or What == "root velocity" or What == "spin"
			if What == "server" or Velocity then Servers(Name) end
			-- (a player who loses the body in that frame keeps a copy that went on for a step)
			if Velocity and Given ~= Player then Bodies[Name].Apart = true end
		end
		-- (a weld that is switched on again, or whose other part is put elsewhere, would put a part that was moved since back where it was)
		local function Fit(Body)
			local At = Body.Weld.Part0.CFrame:ToObjectSpace(Body.Part.CFrame)
			if (At.Position - Body.Weld.C0.Position).Magnitude > 1 then Body.Weld.C0 = At end
		end
		local function Do(Name, What)
			if Name == "Character" then
				-- (the client writes it as this arrives)
				Tick:FireClient(Player, What)
				return
			end
			local Body = Bodies[Name]
			local Part = Body.Part
			-- (the player's own character doesn't take what is written in the frame it is let go or, held, anchored itself: let_go_teleport.luau,
			-- let_go_anchored.luau, which goes for one whose client no longer sees the hold too. Nor is it sure to in the frame it goes to someone, or a Position while it is held, which its client isn't
			-- told of)
			if Name == "Own" then
				if table.find({ "CFrame", "Position", "PivotTo", "carry", "snap", "camera snap" }, What) then Body.Written = Turn end
				if table.find({ "release", "disable", "anchor", "player", "server", "auto", "sight", "swap" }, What) then Body.Passed = Turn end
				if Body.Written and Body.Written == Body.Passed or What == "Position" and Body.Weld then Body.Refused = true end
			end
			-- (a client that doesn't get what holds a body isn't told where the server puts it meanwhile, and the copies stay apart until the
			-- client moves its own: tools/parity/probes/loopback/anchored_keeps_owner.luau)
			local Moves = table.find({ "CFrame", "Position", "PivotTo", "carry", "snap", "camera snap" }, What)
			if Moves then Body.Moved = Turn end
			local Post = if Body.Weld then Body.Weld.Part0 elseif What == "camera snap" then Body.Secret else Body.Post
			if Moves and (Body.Weld or What == "snap" or What == "camera snap") and Post.Parent == Hidden then
				-- (and so does the one it is linked to)
				for One, Other in BUDDIES do
					if One == Name or Other == Name then
						for _, Each in { One, Other } do
							if Bodies[Each] then
								Astray(Each)
								Bodies[Each].Blind = true
							end
						end
					end
				end
				Astray(Name)
				Body.Blind = true
			end
			if What == "anchor" then
				Part.Anchored = true
			elseif What == "weld" or What == "camera weld" or What == "snap" or What == "camera snap" then
				if not Body.Weld then
					local Post = if What == "weld" or What == "snap" then Body.Post else Body.Secret
					local Weld = Instance.new("Weld")
					-- (one that puts the body elsewhere as it takes hold)
					local At = Part.CFrame + (if What == "weld" or What == "camera weld" then Vector3.zero else V(0, 0, 6))
					Weld.C0, Weld.Part0, Weld.Part1, Weld.Parent = Post.CFrame:ToObjectSpace(At), Post, Part, Post
					Body.Weld = Weld
				end
				if not Body.Weld.Enabled then Fit(Body) end
				if not Body.Weld.Enabled then Body.Weld.Enabled = true end
			elseif What == "sight" then
				if Body.Weld then
					Fit(Body)
					local Post = Body.Weld.Part0
					Post.Parent = if Post.Parent == Hidden then Box else Hidden
				end
			elseif What == "swap" then
				local Weld = Body.Weld
				if Weld then
					Fit(Body)
					local Post, Next = Weld.Part0, Weld:Clone()
					local Other = if Post == Body.Post then Body.Secret else Body.Post
					Other.CFrame = Post.CFrame
					Next.Part0, Next.Parent = Other, Other
					Body.Weld = Next
					Destroy(Weld)
				end
			elseif What == "release" then
				Part.Anchored = false
				if Body.Weld then
					Destroy(Body.Weld)
					Body.Weld = nil
				end
			elseif What == "disable" then
				Part.Anchored = false
				if Body.Weld then Body.Weld.Enabled = false end
			elseif What == "player" or What == "server" then
				Part:SetNetworkOwner(if What == "server" then nil else Given)
			elseif What == "auto" then
				Part:SetNetworkOwnershipAuto()
			elseif What == "CFrame" then
				Part.CFrame += V(0, 0, 6)
			elseif What == "Position" then
				Part.Position += V(0, 0, 6)
			elseif What == "PivotTo" then
				local Model = if Name == "Own" or Name == "Npc" then Part.Parent else Part
				Model:PivotTo(Model:GetPivot() + V(0, 0, 6))
			elseif What == "velocity" then
				Part.AssemblyLinearVelocity = V(0, 0, 9)
			elseif What == "root velocity" then
				Part.Velocity = V(0, 0, 9)
			elseif What == "spin" then
				Part.AssemblyAngularVelocity = V(0, 2, 0)
			elseif What == "Size" then
				Part.Size += V(0.25, 0, 0)
			elseif What == "out" then
				Part.Parent = nil
			elseif What == "in" then
				if Body.Weld then Fit(Body) end
				Part.Parent = Box
			elseif What == "WorldModel" then
				Part.Parent = World
			elseif What == "link" then
				local Buddy = Bodies[BUDDIES[Name] or ""]
				if Buddy and not Body.Link then
					local Link = Instance.new("WeldConstraint")
					Link.Part0, Link.Part1, Link.Parent = Part, Buddy.Part, Box
					Body.Link = Link
				end
			elseif What == "unlink" then
				if Body.Link then
					Destroy(Body.Link)
					Body.Link = nil
				end
			elseif What == "carry" then
				if Part.Anchored then
					Part.CFrame += V(0, 0, 6)
					-- (a WeldConstraint between two anchored parts puts it back once it is let go of)
					local Buddy = Bodies[BUDDIES[Name] or ""]
					if Body.Link and Buddy.Part.Anchored then Body.Apart = true end
				end
				if Body.Weld and Body.Weld.Enabled then Body.Weld.Part0.CFrame += V(0, 0, 6) end
			elseif What == "rope" then
				-- (a mechanism with the one beside it, and none again; long enough to pull at nothing)
				local Buddy = Bodies[BUDDIES[Name] or ""]
				if Body.Rope then
					Body.Rope.Enabled = not Body.Rope.Enabled
				elseif Buddy then
					local Rope, From, To = Instance.new("RopeConstraint"), Instance.new("Attachment"), Instance.new("Attachment")
					From.Parent, To.Parent, Rope.Length = Part, Buddy.Part, 500
					Rope.Attachment0, Rope.Attachment1, Rope.Parent = From, To, Box
					Body.Rope = Rope
				end
			elseif What == "read" then
				for _, Each in Plan.Bodies do
					pcall(Whose, Bodies[Each].Part)
				end
			end
		end
		local Text = {}
		for _, Event in Plan.Events do
			Event.On = not SKIP[Event.Name] and (NOISE or string.sub(Event.Name, 1, 1) == "e")
			if Event.On then table.insert(Text, `{Event.Name} {Event.Frame} {SLOTS[Event.Slot] or "simulation"} {Event.Body} {Event.Do}`) end
		end
		local Starts, Models = {}, {}
		-- (whose one near the player is once it is automatic)
		local Nears = if Plan.Whose == "nobody" then "server" else "player"
		for _, Body in Plan.Bodies do
			table.insert(Starts, `{Body} {Plan.Start[Body]}`)
			if Plan.Rules then
				local Owner = Whose(Bodies[Body].Part)
				local Wanted = if Plan.Start[Body] ~= "automatic" then Plan.Start[Body] elseif Body == "Near" then Nears else "server"
				if Owner ~= Wanted then print(`rule {Seed}: {Body} starts with {Owner}, not {Wanted}`) end
				Models[Body] = Model(Owner, Plan.Start[Body] ~= "automatic", if Body == "Near" then Nears else "server")
			end
		end
		if Plan.Whose ~= "own" then table.insert(Starts, if Plan.Whose == "none" then "an NPC, no character" elseif Plan.Whose == "nobody" then "no character" else "an NPC") end
		print(`plan {Seed}: {table.concat(Starts, ", ")} | {table.concat(Text, " | ")}`)
		local From, Trace, Said, Furthest = Frame, {}, {}, {}
		local Done = Instance.new("BindableEvent")
		OnFrameEnd = function()
			for _, Each in Models do Each.FrameEnds() end
			-- (a client that sees it held as the frame ends hears where it is, but not about its own character, and one that doesn't hears nothing
			-- of what moved it before in that frame)
			for Name, Each in Bodies do
				local Weld = Each.Weld and Each.Weld.Enabled and Each.Weld
				if Each.Part.Anchored or Weld and Weld.Part0.Parent == Box then
					if Name ~= "Own" then Each.Blind = nil end
				elseif Weld and Each.Moved == Turn then
					Astray(Name)
					Each.Blind = true
				end
			end
		end
		workspace:SetAttribute("Schedule", Seed)
		Handlers.Run = function(Slot)
			local Now = Frame - From
			if Now < 1 then return end
			if Touched and Slot == 1 then Bell.Position = V(-3000, if Now % 2 == 0 then 20 else 1, 40) end
			for _, Event in Plan.Events do
				-- (one of a callback that doesn't come every frame waits for the next)
				if Event.On and Event.Slot == Slot and Event.Frame <= Now and not Event.Done then
					Event.Done = true
					local Fine = pcall(Do, Event.Body, Event.Do)
					if Fine and string.sub(Event.Name, 1, 1) == "e" then Unsettled(Event.Body, Event.Do) end
					if Fine and Models[Event.Body] then Models[Event.Body].Do(if Event.Do == "player" and Given ~= Player then "second" else Event.Do, Simulated) end
				end
			end
			if Now == BUSY and Slot == 1 then
				workspace:SetAttribute("Shove", nil)
				for _, Body in Plan.Bodies do
					Do(Body, "release")
					if Body ~= "Own" and Body ~= "Npc" then Do(Body, "in") end
					if Models[Body] then Models[Body].Do("release", Simulated) end
				end
				for Body in BUDDIES do
					if Bodies[Body] then Do(Body, "unlink") end
				end
			end
			-- (the places at the same time in each session, as reading one decides where a joint leaves the part)
			local Places = Slot == 4 and (Now < BUSY + 6 or Now % 3 == 0)
			local Owners = READS and not SKIP.reads and Now < BUSY + 6 or Slot == 4 and Now % 3 == 0
			for _, Body in Plan.Bodies do
				local Part = Bodies[Body].Part
				if Owners then
					local Fine, Owner = pcall(Whose, Part)
					-- (it raises while the part is held)
					Owner = if Fine then Owner else "?"
					table.insert(Trace, `{Body} {Now}.{Slot}={Owner}`)
					local Rules = Models[Body]
					if Rules and Rules.Unknown == 0 and Fine and not Rules.Held and Owner ~= Rules.Owner and not Said[Body] then
						Said[Body] = true
						print(`rule {Seed}: {Body} is the {Owner}'s in {SLOTS[Slot] or "simulation"} of frame {Now}, not the {Rules.Owner}'s`)
					end
				end
				local At = if Places then Spot(Part.Position) else ""
				if Places and not Bodies[Body].Astray then table.insert(Trace, `{Body} {Now} at={At}`) end
				-- (whatever moves a body does so along Z)
				if Places and not Bodies[Body].Apart and not Bodies[Body].Blind and not Bodies[Body].Refused then
					local Z = Part.Position.Z
					if Z < (Furthest[Body] or Z) - 1 and not Said[Body] then
						Said[Body] = true
						print(`back {Seed}: {Body} at {At} in frame {Now}, after {Furthest[Body]}`)
					end
					Furthest[Body] = math.max(Furthest[Body] or Z, Z)
				end
			end
			if (Now == BUSY + 12 or Now == BUSY + REST) and Slot == 4 then
				workspace:SetAttribute("Push", true)
				for _, Body in Plan.Bodies do
					local Each = Bodies[Body]
					if Body == "Own" or Body == "Npc" then continue end
					local Owner, X = Whose(Each.Part), Each.Part.Position.X
					if Now == BUSY + 12 then
						Each.Pushed = { Owner = Owner, X = X }
					elseif Owner ~= "server" and Owner == Each.Pushed.Owner and X < Each.Pushed.X + 0.3 then
						print(`still {Seed}: {Body} at {Spot(Each.Part.Position)}, though the {Owner} it belongs to pushed it`)
					end
				end
			end
			if Now == BUSY + REST and Slot == 4 then Done:Fire() end
		end
		Done.Event:Wait()
		Handlers.Run, OnFrameEnd = nil, nil
		print(`trace {Seed} server: {table.concat(Trace, ";")}`)
		workspace:SetAttribute("Schedule", nil)
		workspace:SetAttribute("Push", nil)
		for Which, Each in List do
			for Body, At in Finish:InvokeClient(Each) do
				local Here = Bodies[Body].Part.Position
				if (Here - At).Magnitude > 0.05 and not Bodies[Body].Apart and not Bodies[Body].Blind then print(`apart {Seed}: {Body} at {Spot(Here)}, client {Which} at {Spot(At)}`) end
			end
		end
		for Name, Body in Bodies do
			if Name ~= "Own" then Destroy(Body.Part) end
			workspace:SetAttribute("Astray" .. Name, nil)
		end
		if Bound then Bound:Disconnect() end
		if Touched then
			Destroy(Clapper)
			Destroy(Bell)
		end
		Destroy(Box)
		Destroy(Hidden)
		Destroy(World)
		if Plan.Whose == "none" or Plan.Whose == "nobody" then
			-- (theirs was destroyed as it was taken from them)
			Spawn()
		elseif Bodies.Own then
			-- (the next schedule has its character where this one had it)
			Root:SetNetworkOwner(nil)
			Root.CFrame, Root.AssemblyLinearVelocity, Root.AssemblyAngularVelocity = Home, Vector3.zero, Vector3.zero
			task.wait(0.1)
			Root:SetNetworkOwnershipAuto()
			task.wait(0.2)
		end
	end
	print("all done")
end

local function Client()
	local Tick, Finish = workspace:WaitForChild("Tick"), workspace:WaitForChild("Finish")
	local Which = if CLIENTS == 1 or Players.LocalPlayer.UserId == 41 then 1 else 2
	local Seed, Frame, Trace = nil, 0, {}
	local function Each(Visit)
		local Box = workspace:FindFirstChild("Bodies")
		if not Box then return end
		for _, Body in { "Near", "Far", "Buddy", "FarBuddy" } do
			local Part = Box:FindFirstChild(Body)
			if Part then Visit(Body, Part) end
		end
		if Box:GetAttribute("Npc") and Box:FindFirstChild("Npc") then Visit("Npc", Box.Npc:FindFirstChild("HumanoidRootPart")) end
		if Box:GetAttribute("Own") then
			for _, Player in Players:GetPlayers() do
				local Model = workspace:FindFirstChild(Player.Name)
				if Model then Visit("Own", Model:FindFirstChild("HumanoidRootPart")) end
			end
		end
	end
	RunService.Heartbeat:Connect(function()
		if Which == 1 then Tick:FireServer() end
		local Now = workspace:GetAttribute("Schedule")
		if Now ~= Seed then
			if Seed then print(`trace {Seed} client {Which}: {table.concat(Trace, ";")}`) end
			Seed, Frame, Trace = Now, 0, {}
		end
		if Seed then
			Frame += 1
			Each(function(Body, Part)
				if not workspace:GetAttribute("Astray" .. Body) then table.insert(Trace, `{Body} {Frame} at={Spot(Part.Position)}`) end
			end)
		end
	end)
	RunService.PreSimulation:Connect(function()
		if not workspace:GetAttribute("Shove") then return end
		Each(function(Body, Part)
			if Body ~= "Own" and Body ~= "Npc" then Part.AssemblyLinearVelocity = V(9, 0, 0) end
		end)
	end)
	-- (once everything is let go of the client pushes the parts, in vain where the server moves them)
	workspace:GetAttributeChangedSignal("Push"):Connect(function()
		if not workspace:GetAttribute("Push") then return end
		RunService.PreSimulation:Wait()
		Each(function(Body, Part)
			if Body ~= "Own" and Body ~= "Npc" then Part.AssemblyLinearVelocity = V(9, 0, 0) end
		end)
	end)
	-- (the client's own idea of its character, until the schedule is over)
	local Given, Written = nil, false
	Tick.OnClientEvent:Connect(function(Name)
		if not Written then
			Given, Written = Players.LocalPlayer.Character, true
		end
		Players.LocalPlayer.Character = if Name == "Npc" then workspace.Bodies:FindFirstChild("Npc") else nil
	end)
	Finish.OnClientInvoke = function()
		if Written then
			Players.LocalPlayer.Character = Given
			Written = false
		end
		local At = {}
		Each(function(Body, Part) At[Body] = Part.Position end)
		return At
	end
end

return { Server = Server, Client = Client }
