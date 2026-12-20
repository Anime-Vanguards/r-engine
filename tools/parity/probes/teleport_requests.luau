-- TeleportService's requests on a play test's server: what a failed request raises and fires, by where its options send the player, how
-- many requests a player may be asked for, that a request under way refuses another, and what ReserveServer gives. In r-engine the
-- harness answers TeleportAsync as Studio answers a play test of an unpublished place (Context.OnRequest).
P.sync()
local RunService = game:GetService("RunService")
if not RunService:IsServer() then
	print("a server's calls")
	return
end
local TS = game:GetService("TeleportService")
local Player = game:GetService("Players"):GetPlayers()[1] or Context.Join()
if Context then
	Context.OnRequest(function(Request)
		task.wait(0.02)
		if Request.Method ~= "TeleportAsync" then
			return nil
		end
		local Options = Request.Options
		local Vip = typeof(Options) == "Instance" and Options:IsA("TeleportOptions") and Options.VipServerId ~= ""
		return if Vip then "Teleports to VIP servers are not supported during play testing." else "Unable to look up the experience of the teleport destination."
	end)
end

local Lines = {}
local Seen
TS.TeleportInitFailed:Connect(function(Who, Result, Message, PlaceId, Options)
	Seen = Options
	table.insert(Lines, `TeleportInitFailed({if Who == Player then "the player" else typeof(Who)}, {Result}, {Message}, {PlaceId}, {typeof(Options)})`)
end)
Player.OnTeleport:Connect(function(State, PlaceId, SpawnName)
	table.insert(Lines, `OnTeleport({State}, {PlaceId}, "{SpawnName}")`)
end)
local function Options(Fields, Data)
	local Made = Instance.new("TeleportOptions")
	for Name, Value in Fields do
		(Made :: any)[Name] = Value
	end
	if Data ~= nil then
		Made:SetTeleportData(Data)
	end
	return Made
end
local function Ask(List, Given)
	local Ok, Message = pcall(function()
		return TS:TeleportAsync(123, List, Given)
	end)
	return `{Ok} {P.err(Message)}`
end
local function Run(Label, List, Given)
	table.clear(Lines)
	Seen = nil
	local Back = Ask(List, Given)
	for _ = 1, 5 do
		task.wait()
	end
	local Kept = ""
	if Seen then
		local Data = Seen:GetTeleportData()
		Kept = ` | the options themselves {Seen == Given}, data {if type(Data) == "table" then Data.x else Data}`
	end
	print(`{Label} | {Back} | {table.concat(Lines, " ; ")}{Kept}`)
end

-- (another probe's requests of this player answered, its count over)
task.wait(6)

-- where the options send the player: only a request for a reserved server fires the events
Run("access code", { Player }, Options({ ReservedServerAccessCode = "abc" }, { x = 5 }))
Run("reserved server id", { Player }, Options({ ReservedServerId = "abc" }, { x = 6 }))
Run("new reserved server", { Player }, Options({ ShouldReserveServer = true }, { x = 7 }))
task.wait(5.5)
Run("vip server", { Player }, Options({ VipServerId = "abc" }, { x = 8 }))
Run("server instance", { Player }, Options({ ServerInstanceId = "abc" }, { x = 9 }))
Run("no server", { Player }, Options({}))
Run("no options", { Player }, nil)
Run("another instance as options", { Player }, Instance.new("Folder"))

-- five requests, then refused until five seconds after the last answer
for Index = 1, 2 do
	Run("sixth and on " .. Index, { Player }, Options({ ReservedServerAccessCode = "abc" }))
end
task.wait(4)
Run("four seconds on", { Player }, nil)
task.wait(1.5)
for Index = 1, 5 do
	print("again " .. Index .. " | " .. Ask({ Player }, nil))
	task.wait(0.5)
end
print("again 6 | " .. Ask({ Player }, nil))
task.wait(5.5)
-- a refused call counts for nothing, and a player twice in a list counts twice
for _ = 1, 8 do
	Ask({}, nil)
	pcall(function()
		return TS:TeleportAsync(0, { Player })
	end)
end
Run("twice in the list", { Player, Player }, Options({ ReservedServerAccessCode = "abc" }))
for Index = 2, 4 do
	print("twice " .. Index .. " | " .. Ask({ Player, Player }, Options({ ReservedServerAccessCode = "abc" })))
end
task.wait(5.5)

-- a request under way
table.clear(Lines)
local Backs = {}
for Index = 1, 3 do
	task.spawn(function()
		Backs[Index] = Ask({ Player }, Options({ ReservedServerAccessCode = "abc" }))
	end)
end
while Backs[1] == nil do
	task.wait()
end
print(`three at once | {table.concat(Backs, " ; ")} | {#Lines} events`)

-- a thread that cannot yield raises, and its request is made
task.wait(5.5)
table.clear(Lines)
local Thread = coroutine.create(function()
	return setmetatable({}, { __index = function()
		return TS:TeleportAsync(123, { Player }, Options({ ReservedServerAccessCode = "abc" }))
	end}).Value
end)
local _, Message = coroutine.resume(Thread)
print(`cannot yield | {P.err(Message)} | then {Ask({ Player }, nil)}`)
task.wait(1)
print(`after it | {table.concat(Lines, " ; ")} | {Ask({ Player }, nil)}`)

-- ReserveServer is not held to a count: the forms of the access code and the id it gives (the code is random)
local Hex = "[%dA-F]"
local Form = `^{Hex:rep(8)}%-{Hex:rep(4)}%-{Hex:rep(4)}%-{Hex:rep(4)}%-{Hex:rep(12)}$`
local function Shape(Value)
	if type(Value) ~= "string" then
		return typeof(Value)
	elseif Value:match(Form) then
		return "a GUID in capitals"
	end
	return if Value:upper():match(Form) then "a GUID" else `a string of {#Value}`
end
for _, Name in { "ReserveServer", "ReserveServerAsync" } do
	for Index = 1, 6 do
		local Ok, Code, Id = pcall(function()
			return (TS :: any)[Name](TS, if Index == 1 then 0 else 123)
		end)
		print(`{Name} {Index} | {Ok} {if Ok then Shape(Code) else P.err(Code)}, {Shape(Id)}`)
	end
end
