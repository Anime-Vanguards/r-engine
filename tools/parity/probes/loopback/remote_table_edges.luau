-- parity: loopback
-- parity-page: networking group="Remote arguments"
-- Tables over remotes, each way, where the copy has something to decide: number keys that are the same text once they are converted (a
-- dictionary's keys arrive as strings, a number cut to a whole one), with datatypes under them and after them; one of two such keys
-- holding something that doesn't arrive; arrays of functions over an UnreliableRemoteEvent's 1,000 bytes; and subnormal numbers.
-- Which of two such keys a table's loop meets first is the table's own: each case is sent with the two values both ways round, and says
-- the order its sender's loop met them in.
local Storage = game:GetService("ReplicatedStorage")
local LogService = game:GetService("LogService")
local Sub = 5e-324
local function C(Number)
	return Color3.new(Number / 10, 0, 0)
end
-- a received value as text; a subnormal by comparisons, which read it as it is (a print of one shows 0)
local function Show(Value)
	local Kind = typeof(Value)
	if Kind == "table" then
		local Parts = {}
		for Key, Item in Value do
			table.insert(Parts, `{if type(Key) == "string" then `"{Key}"` else tostring(Key)}={Show(Item)}`)
		end
		table.sort(Parts)
		return "{" .. table.concat(Parts, " ") .. "}"
	elseif Kind == "Color3" then
		return `C{math.round(Value.R * 10)}`
	elseif Kind == "UDim" then
		return `U{Value.Offset}`
	elseif Kind == "number" and Value ~= 0 and math.abs(Value) < 2.3e-308 then
		return `subnormal {if Value == Sub then "5e-324" elseif Value == -2.2250738585072009e-308 then "-2.2250738585072009e-308" else "another"}`
	end
	return if Kind == "string" then `"{Value}"` else tostring(Value)
end
local function Pair(First, Second)
	return function(A, B)
		return { [First] = A, [Second] = B }
	end
end
local function Order(Table)
	local Keys = {}
	for Key in Table do
		table.insert(Keys, if type(Key) == "string" then `"{Key}"` else tostring(Key))
	end
	return table.concat(Keys, " ")
end
local Cases = {}
local function Add(Name, Value, Met)
	table.insert(Cases, { Name, Value, Met })
end
local Pairs = { { "1.2 and 1.8", Pair(1.2, 1.8) }, { "1.8 and '1'", Pair(1.8, "1") }, { "-0.5 and '0'", Pair(-0.5, "0") } }
for _, Keys in Pairs do
	for Turn = 1, 2 do
		local function Two(A, B)
			return if Turn == 1 then Keys[2](A, B) else Keys[2](B, A)
		end
		local Name = `{Keys[1]}, {if Turn == 1 then "in turn" else "the other way round"}`
		local Met = Order(Two(true, true))
		Add(`{Name}: strings`, Two("a", "b"), Met)
		Add(`{Name}: Color3s`, Two(C(1), C(2)), Met)
		Add(`{Name}: Color3s, a Color3 and a UDim after`, { Two(C(1), C(2)), C(3), UDim.new(0, 4) }, Met)
		Add(`{Name}: a Color3 and a string, a Color3 and a UDim after`, { Two(C(1), "b"), C(3), UDim.new(0, 4) }, Met)
		Add(`{Name}: a function and a string`, Two(print, "b"), Met)
		Add(`{Name}: a function and a Color3, a Color3 after`, { Two(print, C(2)), C(3) }, Met)
		Add(`{Name}: a SharedTable and a string`, Two(SharedTable.new({ x = 1 }), "b"), Met)
		Add(`{Name}: a SharedTable and a Color3, a Color3 after`, { Two(SharedTable.new({ x = 1 }), C(2)), C(3) }, Met)
		Add(`{Name}: a RaycastParams and a string`, Two(RaycastParams.new(), "b"), Met)
		Add(`{Name}: a RaycastParams and a Color3, a Color3 after`, { Two(RaycastParams.new(), C(2)), C(3) }, Met)
	end
end
for Turn = 1, 3 do
	-- (three keys of one text, the value that doesn't arrive under each of them in turn)
	local Three = { "a", C(2), "c" }
	Three[Turn] = SharedTable.new({ x = 1 })
	Add(`1.2, 1.5 and 1.8, a SharedTable under {({ 1.2, 1.5, 1.8 })[Turn]}, a Color3 after`, { { [1.2] = Three[1], [1.5] = Three[2], [1.8] = Three[3] }, C(3) }, Order({ [1.2] = true, [1.5] = true, [1.8] = true }))
end
Add("two colliding tables, a Color3 after each", { { [1.2] = C(1), [1.8] = C(2) }, C(3), { [2.2] = C(4), [2.8] = C(5) }, C(6) }, Order({ [1.2] = true, [1.8] = true }) .. ", " .. Order({ [2.2] = true, [2.8] = true }))
Add("subnormals in an array", { Sub, -2.2250738585072009e-308, 1 })
Add("subnormals in a dictionary", { a = Sub, b = -2.2250738585072009e-308, c = 1 })
Add("a subnormal in a table in a table", { { x = { Sub } } })
Add("a subnormal alone", Sub)
-- (how many functions; the event carries the array alone, so that its size is all that counts)
local Sizes = { 10, 900, 996, 997, 998, 999, 1000 }
local function Functions(Count, Last)
	local Many = table.create(Count, print)
	if Last ~= nil then
		Many[Count] = Last
	end
	return Many
end
local Dropped = {}
LogService.MessageOut:Connect(function(Message)
	local Over = string.match(Message, "Payload went over by: (%d+) bytes")
	if Over then
		table.insert(Dropped, Over)
	end
end)
local function Frames(Count)
	for _ = 1, Count do
		task.wait()
	end
end
local function SendAll(Fire, FireLoose)
	for Index, Case in Cases do
		local Ok, Problem = pcall(Fire, Index, Case[2])
		if not Ok then
			print(`{Case[1]}: send raises {P.err(Problem)}`)
		end
	end
	for _, Last in { false, true } do
		for _, Count in Sizes do
			table.clear(Dropped)
			FireLoose(Functions(Count, if Last then 5 else nil))
			Frames(3)
			print(`sent {Count} functions{if Last then ", the last a number" else ""}: {if #Dropped == 0 then "no warning" else "over by " .. table.concat(Dropped, " ")}`)
		end
	end
	-- (other values that don't arrive)
	for _, Kind in { { "SharedTables", SharedTable.new({ x = 1 }) }, { "RaycastParams", RaycastParams.new() } } do
		for _, Count in { 997, 998, 1000 } do
			table.clear(Dropped)
			FireLoose(table.create(Count, Kind[2]))
			Frames(3)
			print(`sent {Count} {Kind[1]}: {if #Dropped == 0 then "no warning" else "over by " .. table.concat(Dropped, " ")}`)
		end
	end
end
local Got, Loose = {}, {}
local function Take(Index, Value)
	Got[Index] = Show(Value)
end
local function TakeLoose(Value)
	local Held = 0
	for _ in Value do
		Held += 1
	end
	table.insert(Loose, `length {#Value}, {Held} there`)
end
local function Tell()
	for Index, Case in Cases do
		print(`{Case[1]}{if Case[3] then ` (loop: {Case[3]})` else ""} -> {Got[Index] or "nothing"}`)
	end
	print("arrays of functions got: " .. table.concat(Loose, "; "))
end
--- server
local Player = P.player()
local Event, Unreliable = Instance.new("RemoteEvent"), Instance.new("UnreliableRemoteEvent")
Event.Name, Unreliable.Name = "Edges", "LooseEdges"
Event.OnServerEvent:Connect(function(_, Index, Value) Take(Index, Value) end)
Unreliable.OnServerEvent:Connect(function(_, Value) TakeLoose(Value) end)
Event.Parent, Unreliable.Parent = Storage, Storage
P.meet("ready")
SendAll(function(Index, Value)
	Event:FireClient(Player, Index, Value)
end, function(Value)
	Unreliable:FireClient(Player, Value)
end)
P.meet("server sent")
P.meet("client sent")
Frames(20)
Tell()
P.meet("over")
--- client
local Event, Unreliable = Storage:WaitForChild("Edges", 30), Storage:WaitForChild("LooseEdges", 30)
Event.OnClientEvent:Connect(Take)
Unreliable.OnClientEvent:Connect(TakeLoose)
P.meet("ready")
P.meet("server sent")
SendAll(function(Index, Value)
	Event:FireServer(Index, Value)
end, function(Value)
	Unreliable:FireServer(Value)
end)
P.meet("client sent")
Frames(20)
Tell()
P.meet("over")
