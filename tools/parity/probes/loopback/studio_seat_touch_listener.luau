-- parity: loopback physics=on
-- parity-page: physics group="Humanoids"
-- What the first listener of a Seat hears of a part that lies in the seat already: a block and a seat overlap with no listener on either,
-- and only then one is connected, to Touched or to TouchEnded, of the seat or of the block, and the other one later. Then the block goes
-- away, comes back and goes away again. The two are made 20 frames before that, or 90, by when they rest. Without gravity, and nothing
-- sits down: a server and a client with parts of their own, and the server's listeners on what its player moves.
-- members: BasePart.Touched, BasePart.TouchEnded
local Heartbeat = game:GetService("RunService").Heartbeat
local function Frames(Count)
	for _ = 1, Count do
		Heartbeat:Wait()
	end
end
local function Make(Class, At, Anchored)
	local Made = Instance.new(Class)
	Made.Size, Made.CFrame, Made.CanCollide, Made.Anchored = Vector3.new(4, 4, 4), CFrame.new(At), false, Anchored
	Made.Parent = workspace
	return Made
end
-- a seat and a block at `At`, the one named `Loose` handed to an owner by `Hand`: what the listeners hear
local function Case(At, Class, Loose, Hand, On, First, AtOnce, Before)
	local Seat, Block = Make(Class, At, Loose == "block"), Make("Part", At + Vector3.new(2, 0, 0), Loose == "seat")
	local Moved, Listened = if Loose == "seat" then Seat else Block, if On == "seat" then Seat else Block
	Hand(Moved)
	Frames(Before)
	local Log = {}
	local function Listen(Event)
		Listened[Event]:Connect(function(Hit)
			table.insert(Log, if Hit == Seat or Hit == Block then Event else `{Event} by {Hit.Name}`)
		end)
	end
	local function Read()
		Frames(40)
		local Text = table.concat(Log, ", ")
		table.clear(Log)
		return `[{Text}]`
	end
	local Other = if First == "Touched" then "TouchEnded" else "Touched"
	Listen(First)
	local Said
	if AtOnce then
		Listen(Other)
		Said = `both at once: {Read()}`
	else
		Said = `{First}: {Read()}`
		Listen(Other)
		Said ..= `, then {Other}: {Read()}`
	end
	local From = Moved.CFrame
	for _, Step in { "apart", "back", "apart again" } do
		Moved.CFrame = if Step == "back" then From else From + Vector3.new(0, 20, 0)
		Said ..= `, {Step}: {Read()}`
	end
	Seat:Destroy()
	Block:Destroy()
	return `a loose {Loose}, after {Before} frames, on the {On} {Said}`
end
-- all of them at the same time, and what they say in order
local function Run(Whose, Where, Classes, Befores, Hand)
	local Lines, Count, Left = {}, 0, 0
	for _, Class in Classes do
		for _, Loose in { "block", "seat" } do
			for _, Before in Befores do
				for _, On in { "seat", "block" } do
					for _, First in { "TouchEnded", "Touched", "both" } do
						Count += 1
						Left += 1
						local Slot = Count
						task.spawn(function()
							local At = Where + Vector3.new(Slot * 40, 0, 0)
							Lines[Slot] = `{Whose}, {Class}, {Case(At, Class, Loose, Hand, On, if First == "both" then "TouchEnded" else First, First == "both", Before)}`
							Left -= 1
						end)
					end
				end
			end
		end
	end
	repeat
		Heartbeat:Wait()
	until Left == 0
	for _, Line in Lines do
		print(Line)
	end
end
--- server
workspace.Gravity = 0
P.meet("ready")
local Player = game:GetService("Players"):GetPlayers()[1]
Run("its own", Vector3.new(0, 300, 4000), { "Seat", "VehicleSeat" }, { 20, 90 }, function(Part) Part:SetNetworkOwner(nil) end)
Run("its player's", Vector3.new(0, 300, 5000), { "Seat" }, { 90 }, function(Part) Part:SetNetworkOwner(Player) end)
P.meet("over")
--- client
P.meet("ready")
Run("its own", Vector3.new(0, 300, 6000), { "Seat", "VehicleSeat" }, { 20, 90 }, function() end)
P.meet("over")
